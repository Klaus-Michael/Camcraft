//! Post a simultaneous 5-axis section on a non-RTCP AC table-table
//! machine (#3590): the shared IK solver turns each tool tip and tool axis
//! into pre-compensated machine `X Y Z A C`, and the shared `G93` solver
//! gives each feed block its inverse-time `F`.
//! Provenance: the clean-room XYZAC trunnion model of `crate::kinematics`
//! and the RS-274 inverse-time feed of `post::g93`; no vendor material
//! consulted.
//!
//! The pass runs only when all three hold: the machine states
//! `controller.rtcp: false`, the section states `PARAM SectionMode
//! "simultaneous 5-axis"`, and the script declares
//! `trunnionInverseKinematics = true`. Every other stream comes back
//! untouched. Inside the pass, the stream's A/B/C angles are read as the
//! part-frame tool axis (`cl::angles_to_axis`). Where that axis lies along
//! the platter's (the pole) it leaves the platter free: a section whose
//! letters state a C other than zero states its platter there, as the
//! turn the letters give the part (`stated_platter`), and a move that only
//! turns it is a turn; otherwise the solver keeps its winding. A
//! zero-motion duplicate is dropped; a solved pose outside the stated linear travel, an arc, a canned cycle, cutter compensation or a probing,
//! threading, torch or jet record is refused by name, never guessed.
//!
//! The pass solves in the part's own frame about the section's work
//! offset origin (#5223): a tip comes back as `R^T (tip - origin)` and a
//! tool axis as `R^T axis`, `R` the setup's part turn (`PARAM PartTurn`,
//! document frame to setup frame; a section that states none is
//! unturned). So a setup may turn the part and put its work offset
//! anywhere, and the origin it states is taken as the point the trunnion
//! turns the part about: the work datum's point (the platter centre at A0
//! and C0, unless the stream states `TrunnionWcsOffset`), where a 3+2 index
//! stands it too. The part itself may sit anywhere on the platter. A
//! turned setup's letters state its own frame, not the platter, so a
//! stated platter at the pole is refused there.
//!
//! Each move is chord-subdivided, rapids included, so the tip stays on the
//! stated straight line while A or C turns. A section starts where the
//! machine is: after a section that the pass solved, the solver keeps that
//! pose and its C winding; after a 3-axis pose, the move into the section is
//! subdivided from there. After a tilted pose that the pass did not solve,
//! the machine pose is not known, and the section is refused.
//!
//! A script that declares `trunnionTimedTurns = true` has each rapid that turns A or C timed by the
//! stated axis limits and carrying its `F` (#5313: a control whose G0 moves each axis at its own speed
//! would leave the line); a rotary with no stated limit leaves it an untimed rapid. A rapid that holds
//! A and C is a G0 only where its dogleg stays in the part-frame box of its ends (#6273, `trunnion_dogleg`).
//!
//! A script that declares `trunnionIndexAtSectionStart = true` indexes to
//! every section's first move itself (lift, turn, approach). The pass then
//! starts each section at that move, linked from nowhere, and only a pose
//! the pass solved seeds the solver's winding: a section may follow one
//! whose part turn the post indexed, which ends in its own turned frame.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::cnc::{MoveRec, Record};
use super::js::Script;
use super::js_host::is_true;
use super::section_mode::read_section_mode;
use super::trunnion_frame::{frame_of, Frame};
use super::trunnion_config::{ac_trunnion, machine_of, TrunnionOverrides};
use super::wcs_rotate::chunk_bounds;
use super::PostError;
use crate::cl::angles_to_axis;
use crate::kinematics::{
    forward_part, solve_path_platter, solve_path_wound, AcTrunnionConfig, G93Decision, G93Options,
    MachinePose, PathMove, PathOptions, SolvedMove,
};
use crate::machine::Machine;

/// The script property of a block's inverse-time feed (min^-1); `null`
/// on a rapid and on the first positioning block of a section.
pub const INVERSE_TIME_FEED: &str = "InverseTimeFeed";

/// The script manifest flag that opts in.
pub const MANIFEST: &str = "trunnionInverseKinematics";

/// The script flag that says it indexes to each section's first move.
pub const INDEX_AT_START: &str = "trunnionIndexAtSectionStart";

/// The script flag that times a rapid that turns a rotary (#5313).
pub const TIMED_TURNS: &str = "trunnionTimedTurns";

/// Extra script properties for each returned record (same index).
pub type Extra = Vec<Option<BTreeMap<String, Value>>>;

/// Whether `script` declares the pass (`trunnionInverseKinematics =
/// true`): the script's condition of [`apply`], the one the checks read
/// too (`dialect::runs_trunnion_pass`), so they never disagree with it.
///
/// # Errors
/// A script that cannot evaluate its manifest.
pub(crate) fn declared(script: &mut Script) -> Result<bool, PostError> {
    let src = format!("typeof {MANIFEST} !== 'undefined' && {MANIFEST} === true");
    Ok(is_true(&script.eval_src(&src)?))
}

/// Run the pass. Returns the records, their extra properties and, for each, the index of the record of `records` it
/// came from; the last two are empty when the pass does not run.
pub fn apply(records: Vec<Record>, mch: &Value, script: &mut Script) -> Result<(Vec<Record>, Extra, Vec<usize>), PostError> {
    if mch.pointer("/controller/rtcp") != Some(&Value::Bool(false)) {
        return Ok((records, Vec::new(), Vec::new()));
    }
    let spans = chunk_bounds(&records);
    let mut simultaneous = Vec::with_capacity(spans.len());
    for &(a, b) in &spans {
        let mode = read_section_mode(records.get(a..b).unwrap_or(&[])).map_err(|e| PostError::Refused(e.to_string()))?;
        simultaneous.push(mode.is_some_and(|m| m.is_simultaneous()));
    }
    if !simultaneous.iter().any(|s| *s) {
        return Ok((records, Vec::new(), Vec::new()));
    }
    if !declared(script)? {
        return Ok((records, Vec::new(), Vec::new()));
    }
    let machine = machine_of(mch).map_err(PostError::Refused)?;
    let src = format!("typeof {INDEX_AT_START} !== 'undefined' && {INDEX_AT_START} === true");
    let index_at_start = is_true(&script.eval_src(&src)?);
    let src = format!("typeof {TIMED_TURNS} !== 'undefined' && {TIMED_TURNS} === true");
    let g93 = G93Options { time_turning_rapids: is_true(&script.eval_src(&src)?), ..G93Options::default() };
    let mut out = Vec::with_capacity(records.len());
    let mut extra = Vec::with_capacity(records.len());
    let mut came = Vec::with_capacity(records.len());
    let mut start = None;
    let mut origin = [0.0_f64; 3];
    for (&(a, b), sim) in spans.iter().zip(simultaneous) {
        let chunk = records.get(a..b).unwrap_or(&[]);
        let frame = frame_of(chunk, &mut origin)?;
        let end = if sim {
            section(chunk, &frame, &machine, start, index_at_start, &g93, &mut out, &mut extra, (a, &mut came))?
        } else {
            out.extend(chunk.iter().cloned());
            extra.resize(out.len(), None);
            came.extend(a..b);
            stream_end(chunk, &frame)
        };
        start = end.or(start);
    }
    Ok((out, extra, came))
}

/// The solver options of the pass. A rapid that turns A or C is
/// subdivided as a feed is: else the tip leaves the stated line during
/// the block. The fixture track solves with them too (`kinematics::turning_chain`).
pub(crate) fn pass_options() -> PathOptions {
    PathOptions { subdivide_rapids: true, ..PathOptions::default() }
}

/// Where the machine is when a section starts.
#[derive(Clone, Copy, Debug)]
enum Start {
    /// The last pose that the pass solved: machine X Y Z with the work
    /// datum added (a datum change between sections keeps the pose), and
    /// the machine A and C.
    Solved { abs: [f64; 3], a: f64, c: f64 },
    /// The last move of a section that the pass left alone: the tool tip
    /// in the part's own frame (see [`Frame`]), the stated rotary angles
    /// (absent angles mean zero) and whether its setup turns the part.
    Stream { tip: [f64; 3], abc: [f64; 3], turned: bool },
}

/// The last move of a section that the pass posts unchanged.
fn stream_end(chunk: &[Record], frame: &Frame) -> Option<Start> {
    chunk.iter().rev().find_map(|r| match r {
        Record::Move(m) => Some(Start::Stream {
            tip: frame.tip([m.x, m.y, m.z]),
            abc: m.abc.unwrap_or([0.0; 3]),
            turned: frame.turned(),
        }),
        _ => None,
    })
}

type Pose = ([f64; 3], [f64; 3]);

/// The solver seed and the part pose of `start` for this section's `cfg`.
fn entry(start: Option<Start>, cfg: &AcTrunnionConfig) -> Result<(Option<MachinePose>, Option<Pose>), String> {
    match start {
        None => Ok((None, None)),
        Some(Start::Solved { abs, a, c }) => {
            let m = MachinePose { xyz: [0, 1, 2].map(|k| abs[k] - cfg.work_datum[k]), a_deg: a, c_deg: c };
            let p = forward_part(cfg, m).map_err(|e| e.to_string())?;
            Ok((Some(m), Some((p.tip, p.axis))))
        }
        // A vertical tool axis alone does not establish the table's C, and
        // a setup that turns the part stands the table where the post put it.
        Some(Start::Stream { tip, abc, turned: false }) if abc == [0.0; 3] => {
            Ok((None, Some((tip, [0.0, 0.0, 1.0]))))
        }
        Some(Start::Stream { tip, abc, turned }) => Err(format!(
            "the section starts after a rotated move (tip {tip:?}, rotary angles {abc:?}{}) of a section that the non-RTCP AC trunnion pass did not solve; the machine pose there is not known - end that section unturned with A, B and C all zero, or post with RTCP",
            if turned { ", in a setup that turns the part" } else { "" }
        )),
    }
}

/// Add record `i`'s extra properties, if the pass gave it any.
pub fn extend(p: &mut BTreeMap<String, Value>, extra: &Extra, i: usize) {
    if let Some(Some(e)) = extra.get(i) {
        p.extend(e.clone());
    }
}

/// Each solved pose must be inside the stated linear travel. A linear
/// `travel` is a stroke in program coordinates (`assets/machines/AGENTS.md`,
/// #457), so the check reads the posted XYZ. A straight machine move between
/// two poses in the travel box stays in that box, so the end points are
/// sufficient. An axis that states no travel is not checked.
fn within_travel(machine: &Machine, solved: &[SolvedMove], platter: &str) -> Result<(), String> {
    const TOL: f64 = 1e-6;
    let travel = ["X", "Y", "Z"].map(|n| machine.axes.iter().find(|a| !a.rotary && a.name == n).and_then(|a| a.travel));
    let poses = solved.first().map(|s| &s.from).into_iter().chain(solved.iter().map(|s| &s.to));
    for (n, pose) in poses.enumerate() {
        for (k, name) in ["X", "Y", "Z"].iter().enumerate() {
            let Some((lo, hi)) = travel[k] else { continue };
            let at = pose.xyz[k];
            if !(at >= lo - TOL && at <= hi + TOL) {
                return Err(format!(
                    "solved pose {n} (X {:.4} Y {:.4} Z {:.4} A {:.4} {platter} {:.4}) puts {name} at {at:.4} mm in program coordinates, outside the {name} travel [{lo}, {hi}] - the part does not fit this trunnion at this datum",
                    pose.xyz[0], pose.xyz[1], pose.xyz[2], pose.a_deg, pose.c_deg
                ));
            }
        }
    }
    Ok(())
}

/// The platter word that gives the part the turn the stream's letters state
/// (`Rz(C)·Ry(B)·Rx(A)`, `cl::pose`) where the tool `axis` lies along the
/// platter's, which leaves the word free: the A axis turned by the letters
/// against the A axis turned by the platter alone (A at its zero, where the
/// platter lies along the spindle). None off the pole, or where the platter
/// does not lie along the spindle at A's zero.
fn stated_platter(cfg: &AcTrunnionConfig, axis: [f64; 3], abc: [f64; 3]) -> Option<f64> {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let unit = |v: [f64; 3]| v.map(|x| x / dot(v, v).sqrt());
    let k = unit(cfg.c.axis);
    let off = |v: [f64; 3]| dot(cross(k, v), cross(k, v)).sqrt();
    if off(axis) > cfg.pole_sin_tol || off(unit(cfg.spindle_axis)) > 1e-9 {
        return None;
    }
    // About X, Y or Z (i = 0, 1, 2) by `deg`.
    let turn = |v: [f64; 3], i: usize, deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        let (j, l) = ((i + 1) % 3, (i + 2) % 3);
        let mut o = v;
        o[j] = v[j] * c - v[l] * s;
        o[l] = v[j] * s + v[l] * c;
        o
    };
    let flat = |v: [f64; 3]| {
        let d = dot(v, k);
        [v[0] - d * k[0], v[1] - d * k[1], v[2] - d * k[2]]
    };
    let a = unit(cfg.a.axis);
    let u = flat(turn(turn(turn(a, 0, abc[0]), 1, abc[1]), 2, abc[2]));
    let a = flat(a);
    // The platter turns the part by -phi about its axis: phi carries u back onto A.
    let phi = dot(cross(k, u), a).atan2(dot(u, a)).to_degrees();
    Some(cfg.c.zero_offset_deg + cfg.c.sign.unwrap_or(cfg.sign).factor() * phi)
}

/// Whether two part poses (tip, unit axis) are one for the pass: a move
/// from one to the other is not posted. The fixture track reads it too
/// (`kinematics::turning_chain`).
pub(crate) fn same_pose(a: ([f64; 3], [f64; 3]), b: ([f64; 3], [f64; 3])) -> bool {
    let near = |p: [f64; 3], q: [f64; 3], tol: f64| p.iter().zip(q).all(|(x, y)| (x - y).abs() <= tol);
    near(a.0, b.0, 1e-9) && near(a.1, b.1, 1e-12)
}

/// What a record that the pass cannot post is, by name.
fn foreign(r: &Record) -> Option<&'static str> {
    Some(match r {
        Record::Cycle(_) => "a canned cycle",
        Record::Comp { side: Some(_), .. } => "cutter compensation",
        Record::Touch(_) | Record::Found(_) | Record::Retreat(_) | Record::Guard(_) | Record::Probe { .. } => {
            "a probing record"
        }
        Record::Thread(_) => "a threading record",
        Record::Plasma(_) | Record::Torch(_) => "a torch record",
        Record::Waterjet(_) | Record::Jet(_) => "a jet record",
        _ => return None,
    })
}

/// Post one simultaneous section from `start`; returns where it ends.
#[allow(clippy::too_many_arguments)]
fn section(
    chunk: &[Record],
    frame: &Frame,
    machine: &Machine,
    start: Option<Start>,
    index_at_start: bool,
    g93: &G93Options,
    out: &mut Vec<Record>,
    extra: &mut Extra,
    (base, came): (usize, &mut Vec<usize>),
) -> Result<Option<Start>, PostError> {
    let op = chunk.iter().find_map(|r| match r {
        Record::Param { name, value } if name == "OperationName" => value.as_str(),
        _ => None,
    });
    let who = format!("operation {}", op.unwrap_or("(unnamed)"));
    let refuse = |why: String| PostError::Refused(format!("{who}: {why}"));
    // Opened by a cut, positioned where its path starts; `place`: each record's index in the stream.
    let (opened, place) = super::trunnion_opening::opening(chunk, index_at_start, base);
    let chunk = opened.as_deref().unwrap_or(chunk);
    let mut ov = TrunnionOverrides::default();
    for r in chunk {
        if let Record::Param { name, value } = r {
            ov.read(name, value).map_err(refuse)?;
        }
        if let Some(what) = foreign(r) {
            return Err(refuse(format!(
                "{what} in a simultaneous 5-axis section is not posted by the non-RTCP AC trunnion pass"
            )));
        }
    }
    let (mut cfg, limits) = ac_trunnion(machine, &ov).map_err(refuse)?;
    cfg.pole_sin_tol = cfg.pole_sin_tol.max(frame.pole_tol());
    let (seed, mut prev) = match (index_at_start, start) {
        // The post lifts, turns and approaches the first move itself.
        (true, Some(Start::Solved { .. })) => (entry(start, &cfg).map_err(refuse)?.0, None),
        (true, _) => (None, None),
        (false, _) => entry(start, &cfg).map_err(refuse)?,
    };
    let mut path = Vec::new();
    // A section whose letters state a C other than zero states its platter in C.
    let by_c = chunk.iter().any(|r| matches!(r, Record::Move(m) if m.abc.is_some_and(|abc| abc[2] != 0.0)));
    let (mut platter, mut prev_turn) = (Vec::new(), None);
    // For each record of the chunk: the index of its path move, if any.
    let mut slot = vec![None; chunk.len()];
    let mut ordinal = 0usize;
    for (k, r) in chunk.iter().enumerate() {
        let Record::Move(m) = r else { continue };
        ordinal += 1;
        if m.center.is_some() {
            return Err(refuse(format!(
                "move {ordinal} of the simultaneous 5-axis section is an arc; the non-RTCP AC trunnion pass takes straight moves only - linearize the arc or post with RTCP"
            )));
        }
        let axis = angles_to_axis(m.abc.unwrap_or([0.0; 3]))
            .ok_or_else(|| refuse(format!("move {ordinal} states a non-finite tool axis")))?;
        let now = (frame.tip([m.x, m.y, m.z]), frame.axis(axis));
        let turn = m.abc.filter(|_| by_c).and_then(|abc| stated_platter(&cfg, now.1, abc));
        if turn.is_some() && frame.turned() {
            return Err(refuse(format!(
                "move {ordinal} states C at the platter's pole in a setup that turns the part; the pass reads a stated platter only in an unturned setup"
            )));
        }
        let from = match prev {
            // The first move is kept: it positions the machine for the section.
            Some(p) if same_pose(p, now) && turn == prev_turn && !path.is_empty() => continue,
            Some(p) => p,
            None => now,
        };
        if let Some(s) = slot.get_mut(k) {
            *s = Some(path.len());
        }
        path.push(PathMove {
            kind: m.kind,
            from_tip: from.0,
            to_tip: now.0,
            from_axis: from.1,
            to_axis: now.1,
            feed: m.feed,
            safe_retract: false,
        });
        platter.push(turn);
        prev = Some(now);
        prev_turn = turn;
    }
    // A rapid that turns A or C is subdivided as a feed is: else the tip
    // leaves the stated line during the block (`pass_options`, which the
    // fixture track solves with too).
    // Indexed by the post, a section after a solved one keeps only its winding.
    let opts = pass_options();
    let solved = match seed {
        Some(w) if index_at_start => solve_path_wound(&cfg, w, &path, &platter, &opts),
        _ => solve_path_platter(&cfg, seed, &path, &platter, &opts),
    }
    .map_err(|e| refuse(e.to_string()))?;
    within_travel(machine, &solved, &cfg.c.name).map_err(refuse)?;
    let feeds = super::trunnion_dogleg::g93_feeds(&cfg, &solved, &limits, g93).map_err(refuse)?;
    let mut segs = solved.iter().zip(feeds).peekable();
    for (k, r) in chunk.iter().enumerate() {
        let Record::Move(m) = r else {
            out.push(r.clone());
            extra.push(None);
            came.push(place(k));
            continue;
        };
        // A zero-motion duplicate has no path move: it is not posted.
        let Some(j) = slot.get(k).copied().flatten() else { continue };
        while let Some((seg, (_, decision))) = segs.next_if(|(s, _)| s.source_index == j) {
            let f = match decision {
                G93Decision::Feed(t) => json!(t.f_inv_min),
                G93Decision::Rapid => Value::Null,
                // Zero motion: kept only as the section's first positioning block.
                G93Decision::Skip if j == 0 => Value::Null,
                G93Decision::Skip => continue,
            };
            out.push(Record::Move(MoveRec {
                x: seg.to.xyz[0],
                y: seg.to.xyz[1],
                z: seg.to.xyz[2],
                // The platter's word in its own letter: C, or B on a Haas TR.
                abc: Some(if cfg.c.name == "B" {
                    [seg.to.a_deg, seg.to.c_deg, 0.0]
                } else {
                    [seg.to.a_deg, 0.0, seg.to.c_deg]
                }),
                ..m.clone()
            }));
            extra.push(Some(BTreeMap::from([(INVERSE_TIME_FEED.to_owned(), f)])));
            came.push(place(k));
        }
    }
    Ok(solved.last().map(|s| Start::Solved {
        abs: [0, 1, 2].map(|k| s.to.xyz[k] + cfg.work_datum[k]),
        a: s.to.a_deg,
        c: s.to.c_deg,
    }))
}
