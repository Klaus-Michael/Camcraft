//! Rotary Offset's level entries and lead-outs, proved in the posed
//! program (#7479 slice B). The wrap ladder proves each entry and each
//! lead-out on the developed sheet by the pocket's own laws; this is the
//! world's own check on top. Every cut move whose ball centre leaves its
//! level radius (a descent onto a level, a lead-out off it, a stand-in
//! dive, a restart) is read:
//! - it must stay at or under the clearance radius the rapids ride on;
//! - the ball, swept by the Rotary Flow guard's exact segment distance,
//!   must keep its radius off the model;
//! - the tool column above it, along the pose the tool holds, as far as
//!   it could reach the part, must keep off the model too: the REAL tool, the
//!   ball's radius to the flute length, the shank (or its drawn neck)
//!   above, the holder (or the modelled body) above that - the assembly
//!   the application's verify sweeps ([`ToolColumn`],
//!   `rotary_offset_column`).
//!
//! Each read move is allowed its own chord's sagitta about the axis (at
//! most `ARC_FIT_TOL`): the wrap exit lays every wrap line as such chords,
//! and every cut of the ladder carries the same. The allowance is flat
//! along the move, so a move is proved to within the chord tolerance.
//!
//! A move is left unread only when it and every move since the last read
//! one stay within [`ON_LEVEL`] of one radius - on its level, the
//! ladder's own cut. Rapids are not read: a rapid lifts radially from
//! where the last cut left the ball (any touch there is that cut's), rides
//! the clearance cylinder, or drops to the plunge height above the next
//! descent's start, on a plane the level above cleared - the ladder's own
//! law, which an entry does not change. The rapids are read after
//! generation, as for every rotary kind: `operation::rotary_law::rotary_into`
//! (app) calls `verify::rotary_hits`, which sweeps each rapid with the full
//! assembly against stock and part and warns `RapidInStock` - a warning,
//! not a refusal. The proof is against the model:
//! the stock an entry cuts is the entry's job, judged by `audit_bar` (a
//! plunge into solid, for a tool that does not cut at its centre).
//!
//! A program that fails is not posted with its entries: the ladder runs
//! again with today's plunge and straight lift, that program is proved
//! by the same read, and it is posted with a note naming where and why;
//! if it fails too, the op is refused naming both. With the plunge
//! and the straight lift asked, nothing here runs - the program is
//! today's, bit for bit.
//!
//! Provenance: the swept-ball clearance of `rotary_flow_guard` (Ericson,
//! "Real-Time Collision Detection" 5.1, segment and triangle distances);
//! our own composition. No vendor material.

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};
use crate::machining3d::{Entry3D, Pocket3DParams};

use super::axis::Axis;
use super::rotary_offset_column::{flat, len, Reach, ToolColumn};
use super::rotary_flow_guard::seg_clearance;
use super::rotary_flow_guard_sweep::{axis_drift, center, pose_at};
use super::rotary_flow_pass::TOUCH;
use super::rotary_flow_probe::boxes_of;

/// A pose-less move's pose: world up (`retip::tip_of`'s own fallback).
const UP: [f64; 3] = [0.0, 0.0, 1.0];
/// A run of moves whose centres all stay within this of one radius - the
/// radius the run started on - is on its level (float noise on a constant
/// radius is ~1e-15). The run, not each move: a long flat leg split into
/// thousands of pieces leaves it however small each piece is.
const ON_LEVEL: f64 = 1e-6;
/// The most axis drift one proved sub-chord may carry (mm).
const DRIFT: f64 = 1e-8;
/// The sub-chords one move is read on, at most.
const MAX_PIECES: f64 = 4096.0;

/// Is an entry or a lead-out asked - anything but today's plunge and
/// straight lift?
pub(super) fn asked(p: &Pocket3DParams) -> bool {
    p.entry != Entry3D::Plunge
        || p.links.transition.is_some_and(|e| e != Entry3D::Plunge)
        || p.links.approach.level_exit_arc
}

/// Today's params: the plunge at every level, the straight lift.
fn plain(p: &Pocket3DParams) -> Pocket3DParams {
    let mut q = *p;
    q.entry = Entry3D::Plunge;
    if q.links.transition.is_some_and(|e| e != Entry3D::Plunge) {
        q.links.transition = None;
    }
    q.links.approach.level_exit_arc = false;
    q
}

/// Run the ladder `run` (the posed program and the axis it wraps about)
/// under `p`, proving its entries and lead-outs in the world (see the
/// module); on a failure, run it again plain, prove that too and say why
/// - or refuse, naming both, when the plain program fails as well.
pub(super) fn guarded(
    facets: &[Triangle],
    p: &Pocket3DParams,
    tool: &ToolColumn,
    run: impl Fn(&Pocket3DParams) -> Result<(Toolpath, Axis), GenError>,
) -> Result<Toolpath, GenError> {
    if !asked(p) {
        return run(p).map(|(path, _)| path);
    }
    let r = 0.5 * p.tool_diameter;
    let (path, ax) = run(p)?;
    let Err(why) = prove(&path, &ax, facets, r, tool) else {
        return Ok(path);
    };
    let (mut plain_path, plain_ax) = run(&plain(p))?;
    if let Err(also) = prove(&plain_path, &plain_ax, facets, r, tool) {
        return Err(GenError::Invalid(format!(
            "Rotary Offset: the entries were refused ({why}), and the plunge and straight lift too ({also})"
        )));
    }
    plain_path.notes.push(format!(
        "Rotary Offset: {why} - every level plunges and lifts straight instead"
    ));
    Ok(plain_path)
}

/// The radius of `q` about the axis.
fn radius(q: Point3, ax: &Axis) -> f64 {
    len(flat(q, ax))
}

/// Prove every move of `path` that leaves its level (see the module).
/// `Err` names the level radius, the move and the reason.
pub(super) fn prove(path: &Toolpath, ax: &Axis, facets: &[Triangle], r: f64, tool: &ToolColumn) -> Result<(), String> {
    let boxes = boxes_of(facets);
    let part = sphere_of(&boxes);
    // The rapids' cylinder: the clearance radius every lift rides to.
    let mut clear = f64::NEG_INFINITY;
    let mut prev: Option<[f64; 3]> = None;
    for m in &path.moves {
        let pose = m.axis.or(prev).unwrap_or(UP);
        if m.kind == MoveKind::Rapid {
            clear = clear.max(radius(center(m.to, pose, r), ax));
        }
        prev = Some(pose);
    }
    let mut prev: Option<[f64; 3]> = None;
    // The radius the last read move (or the first unread one) left.
    let mut anchor: Option<f64> = None;
    for (i, m) in path.moves.iter().enumerate() {
        let p1 = m.axis.or(prev).unwrap_or(UP);
        let p0 = prev.unwrap_or(p1);
        prev = Some(p1);
        let (c0, c1) = (center(m.from, p0, r), center(m.to, p1, r));
        let (r0, r1) = (radius(c0, ax), radius(c1, ax));
        // Rapids are not read (see the module); the run goes on from where
        // one ends.
        if m.kind == MoveKind::Rapid {
            anchor = Some(r1);
            continue;
        }
        // A move that starts off the run's radius (a jump) starts a run.
        let base = match anchor {
            Some(a) if (r0 - a).abs() <= ON_LEVEL => a,
            _ => r0,
        };
        anchor = Some(base);
        if (r1 - base).abs() <= ON_LEVEL {
            continue;
        }
        anchor = Some(r1);
        let level = r0.min(r1) - r;
        let n = i + 1;
        if r0.max(r1) > clear + ON_LEVEL {
            return Err(format!(
                "the move {n} at level radius {level:.3} mm rises past the {:.3} mm clearance radius",
                clear - r
            ));
        }
        if m.arc.is_some() {
            return Err(format!("the move {n} at level radius {level:.3} mm is an arc the posed program never holds"));
        }
        let read = Read { from: m.from, to: m.to, poses: (p0, p1), part, sag: sag(c0, c1, ax) };
        let (ball, (shank, band)) = sweep(read, tool, facets, &boxes, r);
        if ball.is_nan() || ball < 0.0 {
            return Err(format!(
                "the entry or lead-out at level radius {level:.3} mm (move {n}) sweeps the ball {:.4} mm inside its {r:.3} mm radius of the part",
                -ball.min(0.0)
            ));
        }
        if shank.is_nan() || shank < 0.0 {
            return Err(format!(
                "the entry or lead-out at level radius {level:.3} mm (move {n}) sweeps {band} {:.4} mm inside its radius of the part",
                -shank.min(0.0)
            ));
        }
    }
    Ok(())
}

/// One move to read: its tips, the poses it blends, the part's bounding
/// sphere its tool column is read out to, its chord allowance.
struct Read {
    from: Point3,
    to: Point3,
    poses: ([f64; 3], [f64; 3]),
    part: (Point3, f64),
    sag: f64,
}

impl Read {
    /// The tip at fraction `t` of the move.
    fn tip(&self, t: f64) -> Point3 {
        let (a, b) = (self.from, self.to);
        Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
    }
}

/// A sphere holding every facet box: its centre and radius.
fn sphere_of(boxes: &[[f64; 6]]) -> (Point3, f64) {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for x in boxes {
        for k in 0..3 {
            b[k] = b[k].min(x[k]);
            b[k + 3] = b[k + 3].max(x[k + 3]);
        }
    }
    if !b.iter().all(|v| v.is_finite()) {
        return (Point3::new(0.0, 0.0, 0.0), 0.0);
    }
    let c = Point3::new(0.5 * (b[0] + b[3]), 0.5 * (b[1] + b[4]), 0.5 * (b[2] + b[5]));
    (c, 0.5 * len(Point3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2])))
}

/// The chord allowance of a move: the posted program lays every wrap
/// line as chords of the circle about the axis, each within
/// [`ARC_FIT_TOL`] of sagitta (`wrap_exit`'s law, the one every cut of
/// the ladder carries), so a chord from `c0` to `c1` may dip toward the
/// axis by its own sagitta `rc (1 - cos(dtheta / 2))` - and by no more
/// than that law's tolerance. A move that keeps its azimuth carries none.
fn sag(c0: Point3, c1: Point3, ax: &Axis) -> f64 {
    let (w0, w1) = (flat(c0, ax), flat(c1, ax));
    let (l0, l1) = (len(w0), len(w1));
    if !(l0 > 0.0 && l1 > 0.0) {
        return 0.0;
    }
    let turn = (w0.dot(w1) / (l0 * l1)).clamp(-1.0, 1.0).acos();
    let got = l0.max(l1) * (1.0 - (0.5 * turn).cos());
    if got.is_finite() { got.min(ARC_FIT_TOL) } else { 0.0 }
}

/// The swept-ball and swept-shank margins of one straight move whose pose
/// blends `p0` into `p1`: the guard's own law, read on sub-chords exact at
/// their joints (the tip on the line, the pose the controller's blend
/// there), so each piece's axis drift stays under [`DRIFT`] - a whole
/// chord's bound is direction-blind and would refuse a ball tangent to an
/// end face the pose never turns toward. Negative inside the ball radius.
fn sweep(m: Read, tool: &ToolColumn, facets: &[Triangle], boxes: &[[f64; 6]], r: f64) -> (f64, (f64, &'static str)) {
    let (p0, p1) = m.poses;
    // Drift grows with the square of the turn: n pieces cut it n^2-fold.
    let whole = axis_drift(p0, p1, r);
    let n = if whole <= DRIFT { 1.0 } else { (whole / DRIFT).sqrt().ceil().min(MAX_PIECES) };
    let mut ball = f64::INFINITY;
    let mut shank = (f64::INFINITY, "");
    let at = |t: f64| pose_at(p0, p1, t).map(|p| center(m.tip(t), p, r));
    let reach = Reach { at: &at, poses: m.poses, part: m.part, r, slack: m.sag };
    for j in 0..n as usize {
        let (ta, tb) = (j as f64 / n, (j as f64 + 1.0) / n);
        // A half-turn blend pivots the centre through the tip: unproved.
        let (Some(pa), Some(pb)) = (pose_at(p0, p1, ta), pose_at(p0, p1, tb)) else { return (f64::NAN, (f64::NAN, "the tool")) };
        let (ca, cb) = (center(m.tip(ta), pa, r), center(m.tip(tb), pb, r));
        let need = r - TOUCH - m.sag + axis_drift(pa, pb, r);
        ball = ball.min(seg_clearance(ca, cb, facets, boxes, need + 1e-6) - need);
        let got = tool.worst(&reach, (ta, tb), facets, boxes);
        if !shank.0.is_nan() && (got.0.is_nan() || got.0 < shank.0) {
            shank = got;
        }
    }
    (ball, shank)
}

#[cfg(test)]
#[path = "rotary_offset_entry_tests.rs"]
mod tests;
