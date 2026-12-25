//! The per-move judgment helpers the machine checks share (#669 split
//! them out of `mod.rs` when the plasma check became their second
//! reader): a move's extreme points, the axis a feed ceiling belongs
//! to, the C-letter gate, the rigid-tap gate (#786), the tool-pose gate
//! (#797), and the capped reporter.
//!
//! Provenance: general machine-tool practice (an arc bulges to its
//! quarter points; a coordinated feed is capped by its slowest driven
//! axis; a rigid tap needs a spindle the control can synchronise the
//! feed to - RS-274 G84), our own code moved from `machine/mod.rs` plus
//! the tap gate; the 4th-axis pose reading from RS-274's A as a rotation
//! about X and our `cl::pose` law.

use super::{AxisLimits, Machine, MachineCheck, REPORT_CAP, RotarySignConvention};
use crate::geometry::Point3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// A straight move's two endpoints; an arc's two endpoints plus each
/// quarter point of its circle that the sweep passes (#2710). The
/// sweep runs from `from` to `to` in `arc.ccw`'s direction, in the
/// arc's own plane - the reading `cl::plane` gives the post and the
/// chords - so a quarter point is judged exactly when the tool reaches
/// it. All four are kept when the reading cannot name a side: the
/// in-plane endpoints stand within [`SAME_WORD`] (their NC words can
/// be equal, and a control turns equal endpoints a whole circle), or
/// the arc is degenerate. The radius is the larger endpoint radius, so
/// a ramping arc is never under-read.
pub fn move_extremes(mv: &crate::cl::Move) -> Vec<Point3> {
    let mut v = vec![mv.from, mv.to];
    let Some(arc) = &mv.arc else { return v };
    let pl = arc.plane;
    let (cu, cv) = pl.center_uv(arc.center);
    let (u0, v0, _) = pl.uvw(mv.from);
    let (u1, v1, w1) = pl.uvw(mv.to);
    let ra = ((u0 - cu).powi(2) + (v0 - cv).powi(2)).sqrt();
    let rb = ((u1 - cu).powi(2) + (v1 - cv).powi(2)).sqrt();
    let r = ra.max(rb);
    let a0 = (v0 - cv).atan2(u0 - cu);
    let a1 = (v1 - cv).atan2(u1 - cu);
    let d = (if arc.ccw { a1 - a0 } else { a0 - a1 }).rem_euclid(TAU);
    let whole = (u1 - u0).hypot(v1 - v0) <= SAME_WORD || !d.is_finite() || d <= 0.0;
    for (q, du, dv) in [(0.0, r, 0.0), (FRAC_PI_2, 0.0, r), (PI, -r, 0.0), (-FRAC_PI_2, 0.0, -r)] {
        // The quarter's angle past the start, in the travel direction.
        let t = (if arc.ccw { q - a0 } else { a0 - q }).rem_euclid(TAU);
        if whole || t <= d + ANGLE_SLACK || t >= TAU - ANGLE_SLACK {
            v.push(pl.point(cu + du, cv + dv, w1));
        }
    }
    v
}

/// In-plane endpoints this close (mm) can post as one point. The
/// coarsest words are four-decimal inch (0.00254 mm per axis), so
/// chords below 0.0036 mm can round to one point. Use 0.01 mm for
/// margin, as `ring_zig::MIN_ARC_CHORD` does.
const SAME_WORD: f64 = 0.01;
/// A quarter point within this angle (rad) of an endpoint counts as
/// swept: float dust must never drop a point that the arc touches.
const ANGLE_SLACK: f64 = 1e-9;

pub fn slowest_axis(axes: &[AxisLimits], ceil: f64) -> String {
    axes.iter()
        .find(|a| a.feed == Some(ceil))
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "an axis".into())
}

pub fn say(out: &mut MachineCheck, s: String) {
    if out.problems.len() < REPORT_CAP {
        out.problems.push(s);
    } else {
        out.more += 1;
    }
}

/// The tool-pose gate (M5.1 stage A; #797): what a move leaning its tool
/// to the unit `axis` asks of the machine's rotaries, one sentence per
/// thing it cannot give. Empty when the machine holds the pose.
///
/// A machine whose ONLY rotary is about X (a 4th-axis table) is judged
/// through the tool axis: [`x_rotary_problem`]. Every other machine is
/// judged on the joint angles of its nest (#4417, `tilt_chain`): the
/// canonical letters, except on an A-and-B chain whose outer rotary is
/// A, each by its own name - a machine whose tilt lives under another
/// letter (an A trunnion asked for a B turn) is refused by name too.
pub(super) fn pose_problems(
    machine: &Machine,
    i: usize,
    axis: [f64; 3],
    track: &mut super::tilt_chain::JointTrack,
    mv: &crate::cl::Move,
) -> Vec<String> {
    let mut out = Vec::new();
    if !super::can_tilt(machine) {
        out.push(format!("move {i} tilts the tool; {} states no tilting rotary", machine.model));
    }
    let [da, db, dc] = crate::cl::axis_to_angles(axis);
    if let Some(ax) = only_x_rotary(machine) {
        out.extend(x_rotary_problem(machine, ax, i, [da, db, dc]));
        return out;
    }
    // #4417: the angles the rotaries hold for the machine's own nest,
    // chosen from the held angles - the words a G43.4 post writes
    // (`post::tilt_chain`), not the letters.
    let tilt_pair = track.has_pair();
    let [da, db, dc] = match track.step(mv) {
        None => [da, db, dc],
        Some(Ok(step)) => {
            if let Some(why) = step.broken {
                out.push(format!("move {i}: {why}"));
            }
            step.joints
        }
        Some(Err(why)) => {
            out.push(format!("move {i}: {why}"));
            return out;
        }
    };
    for (letter, ang) in [('A', da), ('B', db), ('C', dc)] {
        let pair_word = tilt_pair && matches!(letter, 'A' | 'B');
        if ang.abs() <= 1e-9 && !pair_word {
            continue; // that letter holds nothing to check
        }
        match machine
            .axes
            .iter()
            .find(|x| x.rotary && x.name.eq_ignore_ascii_case(&letter.to_string()))
        {
            None => out.push(format!(
                "move {i} commands {letter} {ang:.3} deg; {} states no {letter} axis",
                machine.model
            )),
            Some(ax) => {
                let word = if machine.effective_sign_convention(Some(ax))
                    == RotarySignConvention::TableRh
                {
                    -ang
                } else {
                    ang
                };
                let (word, slack) = if pair_word {
                    (crate::post::cnc::lattice_angle(word), 0.0)
                } else {
                    (word, 1e-9)
                };
                if let Some((lo, hi)) = ax.travel
                    && (word < lo - slack || word > hi + slack)
                {
                    out.push(format!("move {i} commands {letter} {word:.3} deg, the travel is {lo:.3}..{hi:.3}"));
                }
            }
        }
    }
    out
}

/// The machine's one rotary, when it has exactly one and it states a
/// direction along X (within the post's own 0.998 of its length squared,
/// `tormach.cps` `aRotary`). A second rotary of any kind, or an unstated
/// direction, keeps the letter law: capability is stated, never assumed.
fn only_x_rotary(machine: &Machine) -> Option<&AxisLimits> {
    let mut rotaries = machine.axes.iter().filter(|a| a.rotary);
    let ax = rotaries.next()?;
    if rotaries.next().is_some() {
        return None;
    }
    let d = ax.axis?;
    let n2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    (d.iter().all(|v| v.is_finite()) && n2 > 0.0 && d[0] * d[0] >= 0.998 * n2).then_some(ax)
}

/// The tool angle about X the canonical letters `[a, b, c]` stand for,
/// or None when no rotation about X reaches the pose. The pose law
/// (`cl::pose`): axis = Rz(C)·Ry(B)·Rx(A)·Z; a turn `t` about X reaches
/// exactly (0, -sin t, cos t), the axes with no X component - so the face
/// underneath, canonical A0 B180, is t = 180. Read from the letters, the
/// way the PathPilot post reads its stream (`tormach.cps` `toolAngle`),
/// with the same tolerances, so the check and that post agree on every
/// pose. The G43.4 dialects (`fanuc.cps`, `doosan-dnm.cps`) write the
/// letters with their sign conventions but do not re-express the pose
/// about a reversed X axis: each refuses by name the B of A0 B180 and
/// a non-zero A on a lone rotary stated along -X.
fn x_tool_angle([a, b, c]: [f64; 3]) -> Option<f64> {
    if !(a.is_finite() && b.is_finite() && c.is_finite()) || c.abs() > 1e-6 {
        return None;
    }
    let (sa, ca) = a.to_radians().sin_cos();
    let (sb, cb) = b.to_radians().sin_cos();
    let (ax, ay, az) = (ca * sb, -sa, ca * cb);
    if ax.abs() > 1e-9 {
        return None;
    }
    let mut t = (-ay).atan2(az).to_degrees();
    if t <= -180.0 + 1e-6 {
        t = 180.0; // one name for the face underneath
    }
    Some(if t.abs() < 1e-9 { 0.0 } else { t })
}

/// [`pose_problems`] on a machine whose one rotary `ax` turns about X:
/// the pose is judged as the angle that rotary must hold, signed by the
/// stated direction and its resolved sign convention, then checked
/// against its travel. A pose leaning along X - any B or C a turn about
/// X cannot make - is refused by name.
fn x_rotary_problem(machine: &Machine, ax: &AxisLimits, i: usize, letters: [f64; 3]) -> Option<String> {
    // Dust-free for the sentence (an asin of -0.0 reads "-0.000").
    let [da, db, dc] = letters.map(|v| if v.abs() < 1e-9 { 0.0 } else { v });
    let Some(t) = x_tool_angle(letters) else {
        return Some(format!(
            "move {i} commands A {da:.3} B {db:.3} C {dc:.3} deg; {}'s only rotary, {} about X, cannot reach that pose",
            machine.model, ax.name
        ));
    };
    let sign = ax.axis.map_or(1.0, |d| if d[0] < 0.0 { -1.0 } else { 1.0 });
    let word = sign * t;
    let word = if machine.effective_sign_convention(Some(ax)) == RotarySignConvention::TableRh {
        -word
    } else {
        word
    };
    let (lo, hi) = ax.travel?;
    (word < lo - 1e-6 || word > hi + 1e-6).then(|| {
        format!(
            "move {i} commands {} {word:.3} deg (the pose A {da:.3} B {db:.3}), the travel is {lo:.3}..{hi:.3}",
            ax.name
        )
    })
}

/// The C letter gate (issue #33): a move stating spindle C angle `c`
/// needs a rotary named C on the machine with a Z-aligned axis vector,
/// and a stated C travel must hold the machine-sense C word (`+c` for
/// `+Z` / unstated, `-c` for `-Z`). None when it is fine.
pub(super) fn c_letter_problem(machine: &Machine, i: usize, c: f64) -> Option<String> {
    let Some(ax) = machine.c_axis() else {
        return Some(format!("move {i} turns the spindle as C {c:.3} deg; {} states no C axis", machine.model));
    };
    let sign = match ax.c_z_sense() {
        Ok(s) => s,
        Err(why) => return Some(format!("move {i} turns the spindle as C {c:.3} deg; {}'s {why}", machine.model)),
    };
    let w = sign * c;
    let word = if w.abs() < 1e-12 { 0.0 } else { w };
    let (lo, hi) = ax.travel?;
    (word < lo - 1e-9 || word > hi + 1e-9)
        .then(|| format!("move {i} commands C {word:.3} deg, the travel is {lo:.3}..{hi:.3}"))
}

/// `spindle.orientation` of a machine file (#1445): true, false or
/// unstated. A stated capability gates the fine-bore cycle, so a word
/// that is not a boolean refuses the file - never a silent "not limited".
pub(super) fn stated_orientation(spindle: Option<&serde_json::Value>) -> Result<Option<bool>, String> {
    match spindle.and_then(|s| s.get("orientation")) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Bool(b)) => Ok(Some(*b)),
        Some(x) => Err(format!("machine file: spindle.orientation must be true or false, not {x}")),
    }
}

/// `spindle.direction_output` of a machine file (#4292): true, false or
/// unstated. A stated `true` lets the Grbl 1.1 post reverse the spindle
/// (M4), so a word that is not a boolean refuses the file by name.
pub(super) fn stated_direction_output(spindle: Option<&serde_json::Value>) -> Result<Option<bool>, String> {
    match spindle.and_then(|s| s.get("direction_output")) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Bool(b)) => Ok(Some(*b)),
        Some(x) => Err(format!("machine file: spindle.direction_output must be true or false, not {x}")),
    }
}

/// `spindle.fine_bore_shift` of a machine file (#2886): the direction a
/// control that sets the fine-bore shift itself (Fanuc's G76, by its
/// parameter No. 5101) moves the tip off the wall after the oriented stop:
/// `+X`, `-X`, `+Y` or `-Y`, or unstated. A post writes such a G76 only
/// when the operation's shift agrees with it, so another word refuses the
/// file by name.
pub(super) fn stated_fine_bore_shift(spindle: Option<&serde_json::Value>) -> Result<Option<String>, String> {
    match spindle.and_then(|s| s.get("fine_bore_shift")) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(d)) if matches!(d.as_str(), "+X" | "-X" | "+Y" | "-Y") => Ok(Some(d.clone())),
        Some(x) => Err(format!("machine file: spindle.fine_bore_shift must be \"+X\", \"-X\", \"+Y\" or \"-Y\", not {x}")),
    }
}

/// The fine-bore gate (#1445): a path that carries a fine-bore cycle, on
/// a machine whose file says its spindle cannot stop oriented
/// (`spindle.orientation: false`), is refused by name - whatever post is
/// chosen, and never posted as a plain bore: without the oriented stop the
/// shift is in an unknown direction and can push the tip into the wall
/// (the published G76 fine boring cycle stops the spindle oriented before
/// its shift). Unstated reads as "not limited" (the unstated-limit law).
pub fn fine_bore_gate(out: &mut MachineCheck, machine: &Machine, name: &str, path: &crate::cl::Toolpath) {
    if machine.spindle_orientation != Some(false) {
        return;
    }
    let n = path.cycles.iter().filter(|c| c.kind == crate::cl::CycleKind::FineBore).count();
    if n > 0 {
        let m = &machine.model;
        say(out, format!("{name}: {n} fine bore cycle(s) need an oriented spindle stop, which {m} cannot do - use a bore or a ream cycle"));
    }
}

/// The rigid-tap gate (#786): a path that carries a tap cycle, on a
/// machine whose file says its spindle cannot rigid-tap
/// (`spindle.rigid_tapping: false`), is refused by name - whatever post
/// is chosen, and never converted to another cycle. Unstated reads as
/// "not limited" (the unstated-limit law): nothing is said then.
pub fn tap_gate(out: &mut MachineCheck, machine: &Machine, name: &str, path: &crate::cl::Toolpath) {
    if machine.rigid_tapping != Some(false) {
        return;
    }
    let taps = path.cycles.iter().filter(|c| c.kind == crate::cl::CycleKind::Tap).count();
    if taps > 0 {
        let m = &machine.model;
        say(out, format!("{name}: {taps} tap cycle(s) need rigid tapping, which {m} cannot do - use a tapping head or thread milling"));
    }
}
