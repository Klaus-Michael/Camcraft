//! The exact ride (#6594 S3a part 2): the one verify rule that holds a 2D
//! Chamfer or a Trace on a reduced-fidelity model to the true edge, so that
//! the program gate may take it. No law could before: the ride was the
//! mesh's own edge, off the true one by the mesh's chord error.
//!
//! The rule reads the moves that the post will write, not how they were made.
//! It is asked live at the gate and nothing of its answer is stored. Every
//! feed must be one of two things: a plunge or lift straight down or up over
//! the edge, or a level move in plan view, and then EVERY point of it must
//! stand on the exact edge (`level_edge::prove`). No lead, link or ramp is
//! excused: a feed away from the edge refuses the operation. Rapids are not
//! judged here; the rapid laws judge them as on any model.
//!
//! The moves must also be the ones that the operation asks for: each feed
//! starts where the last move ended, no feed goes under the last level, each
//! ride closes on its own start, and at each level the rides cover every
//! picked edge from end to end (`level_cover`). An edge that two picked loops
//! share goes away when the loops are merged: it is open, and refused. Which
//! picked edge a feed stands on is not asked: each of them is to be cut at
//! that level, so a feed on any of them cuts what was picked.
//!
//! The budget is [`BUDGET_MM`] for everything together at each edge: the gap
//! that the import measured between the edge and its faces, the edge's own
//! level error, the rounding of the posted numbers (`exact_words`), and the
//! ride's error.
//! An edge that uses the budget up carries no ride. Whatever the rule does
//! not know how to judge keeps today's refusal.
//! Provenance: our own design (#6594). No HSMWorks material consulted.

use camcraft_geometry::level_cover::Cover;
use camcraft_geometry::level_edge::{prove, Allowed, LevelEdge, Piece};
use flecs_ecs::prelude::World;
use serde_json::Value;

use super::exact_words::{Words, JUDGED_POSTS};
use super::{status_of, OpParams, OpStatus, SrcRef};
use crate::cl::{ArcPlane, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::model;
use crate::schema::Operation;
use crate::units::Unit;

/// The whole budget of a ride against the true edge, mm (owner decision O4):
/// the gouge tolerance, never more.
const BUDGET_MM: f64 = super::material::GOUGE_TOL;
/// The most edge tests for one operation: past it nothing is proved.
const WORK_MAX: usize = 4_000_000;
/// Two numbers of one level, mm: above the lattice of the moves (1e-6).
const SAME_MM: f64 = 2e-6;

/// The heights that an operation asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Depths {
    /// A cone: one level, its tip this far under the edge.
    Cone { drop: f64 },
    /// A Trace: levels from the top down to `bottom`, at most `step` apart.
    Levels { bottom: f64, step: f64 },
}

/// What a proved operation rides.
#[derive(Debug, Clone, PartialEq)]
pub struct Ridden {
    /// The models whose edges it rides.
    pub models: Vec<String>,
    pub edges: usize,
    /// The largest distance to the true edge, every share of the budget
    /// counted, mm. Never over [`BUDGET_MM`].
    pub within_mm: f64,
}

/// The proof of `op` (the live operation `name`), or the first reason why the
/// refusal stays.
pub fn judge(world: &World, name: &str, op: &Operation) -> Result<Ridden, &'static str> {
    let SrcRef::Selection(items) = &op.src else { return Err("only picked edge chains are judged") };
    if !super::exact_loop::kind_can(&op.params) {
        return Err("only a 2D Chamfer from its tip and a plain Trace are judged");
    }
    if super::exact_loop::tables(world, items, &op.params).is_none() {
        return Err("a pick is no edge chain of a model whose STEP file was read in this session");
    }
    if op.area != super::AreaControls::default() {
        return Err("the area controls move the loop off its edge");
    }
    let setup = op.setup.as_deref();
    frame_problem(world, setup)?;
    if crate::setup_post_options::of(world, setup).smoothing {
        return Err("smoothing lets the control leave the ride");
    }
    if crate::pattern_folder::folders(world).iter().any(|(_, d)| d.members.iter().any(|m| m == name)) {
        return Err("a pattern folder moves the ride");
    }
    let entity = model::find_by_name(world, name).ok_or("the operation is gone")?;
    if model::operation_of(world, &entity).as_ref() != Some(op) {
        return Err("the operation is not the one that was generated");
    }
    if status_of(world, &entity) != OpStatus::Ok {
        return Err("the toolpath is not up to date");
    }
    let chains = super::exact_loop::chains(world, setup, items, &op.params)?;
    let heights = super::resolve_params(world, setup, Some(&op.src), &op.params).map_err(|_| "the heights do not resolve")?;
    let top = heights.top.filter(|z| z.is_finite()).ok_or("the operation has no top height")?;
    let depths = match &op.params {
        // A cone rides with its tip below the edge by the depth of the face.
        OpParams::Chamfer2D { width, angle_deg, .. } => Depths::Cone { drop: width * angle_deg.to_radians().tan() },
        OpParams::Trace { stepdown, .. } => Depths::Levels { bottom: heights.bottom.ok_or("the operation has no bottom height")?, step: *stepdown },
        _ => return Err("only a 2D Chamfer from its tip and a plain Trace are judged"),
    };
    let words = Words::new(crate::posting::wcs_context(world, setup).1, crate::units::of(world) == Unit::Inches);
    let edges: Vec<LevelEdge> = chains.edges().copied().collect();
    let toolpath = model::toolpath_of(world, &entity).ok_or("there is no toolpath")?;
    let left = ride(&toolpath.path, &edges, top, depths, &words)?;
    let mut models: Vec<String> = items.iter().map(|g| g.entity.clone()).collect();
    models.sort();
    models.dedup();
    Ok(Ridden { models, edges: edges.len(), within_mm: (BUDGET_MM - left).max(0.0) })
}

/// The frames that the rule can follow: the first setup, upright and square,
/// on a mill. A later setup stands on a part that was turned over or clamped
/// again, and a turned work offset posts other numbers than the moves hold.
fn frame_problem(world: &World, setup: Option<&str>) -> Result<(), &'static str> {
    if crate::setup::effective(world, setup) != crate::setup::first(world) {
        return Err("only the first setup is judged");
    }
    if crate::part_in_spindle::of(world, setup).is_some() {
        return Err("the part stands in a spindle");
    }
    if crate::machine::kind_of_setup(world, setup) != crate::machine::Kind::Mill {
        // A turning post writes X as a diameter.
        return Err("the machine is not a mill");
    }
    // A post can turn the table to such a setup, and the rounding of its A, B
    // and C words is no share of the budget.
    let rotary = |a: &crate::machine::AxisLimits| a.rotary || ["A", "B", "C"].iter().any(|n| a.name.eq_ignore_ascii_case(n));
    let indexes = crate::setup_mount::machine_of(world, setup).1.is_some_and(|m| m.axes.iter().any(rotary));
    if indexes && crate::setup_align::alignment(world, setup).is_some_and(|t| t.rot[..3].iter().any(|v| *v != 0.0)) {
        return Err("the setup turns the part on a machine with a rotary axis");
    }
    let turned = crate::posting::wcs_yaw(world, setup).is_some_and(|y| y != 0.0)
        || crate::setup_wcs_flip::of_setup(world, setup) != [false; 3]
        || crate::setup_wcs_tilt::setup_problem(world, setup).is_some();
    if turned { Err("the work offset is turned, flipped or tilted") } else { Ok(()) }
}

/// Every feed of `path` on `edges`, and the least budget that is left, mm.
/// `top` is the height the operation starts from, `depths` the levels that it
/// asks for, `words` the numbers that the post writes.
pub(super) fn ride(path: &Toolpath, edges: &[LevelEdge], top: f64, depths: Depths, words: &Words) -> Result<f64, &'static str> {
    let records = path.cycles.is_empty() && path.comps.is_empty() && path.threads.is_empty() && path.probes.is_empty() && path.plasma.is_none();
    if !records || path.skipped > 0 {
        return Err("the toolpath carries more than its moves, or is incomplete");
    }
    let allowed = |round: f64| -> Vec<Allowed> {
        edges.iter().map(|e| Allowed { edge: *e, mm: BUDGET_MM - e.gap - e.off_level - (e.z - top).abs() - round }).collect()
    };
    // A straight word is off in X, Y and Z. An arc is judged as it is
    // written, so only its height is still to count.
    let (straight, round) = (allowed(3.0 * words.half()), allowed(words.half()));
    if straight.iter().any(|a| a.mm <= 0.0) {
        return Err("the measured gap of an edge uses the budget up");
    }
    let floor = match depths {
        Depths::Cone { drop } => top - drop,
        Depths::Levels { bottom, .. } => bottom,
    };
    let mut work = WORK_MAX;
    let mut left = f64::INFINITY;
    let mut levels: Vec<(f64, Cover)> = Vec::new();
    // Where the tool stands: the post writes no start, so the last end is it.
    let mut at: Option<Point3> = None;
    // The start of the ride that is open now.
    let mut open: Option<Point3> = None;
    for m in &path.moves {
        let ends = [m.from, m.to];
        if !ends.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return Err("a move is not finite");
        }
        if m.axis.is_some() || m.rotary.is_some() {
            return Err("a move tilts the tool or turns the part");
        }
        let stands = at.replace(m.to);
        if m.kind == MoveKind::Rapid {
            // The post writes an arc by its centre, whatever the move is.
            if m.arc.is_some() {
                return Err("a rapid carries an arc");
            }
            closes(open.take(), stands.unwrap_or(m.from))?;
            continue;
        }
        if !stands.is_some_and(|p| same(p, m.from)) {
            return Err("a feed does not start where the last move ended");
        }
        if m.from.z.min(m.to.z) < floor - SAME_MM {
            return Err("a feed goes under the last level");
        }
        let (a, b) = ([m.from.x, m.from.y], [m.to.x, m.to.y]);
        let level = (m.from.z - m.to.z).abs() <= SAME_MM;
        if m.arc.is_none() && a == b {
            if !level {
                closes(open.take(), m.from)?;
            }
            left = left.min(prove(&Piece::Line { a, b }, &straight, &mut work, &mut |_, _| ()).ok_or(OFF)?);
            continue;
        }
        let (pieces, on) = match m.arc {
            Some(arc) if arc.plane != ArcPlane::Xy || !level => return Err("an arc is not level"),
            Some(arc) => (words.arc(a, b, [arc.center.x, arc.center.y], arc.ccw, m.to.z)?, &round),
            None => (vec![Piece::Line { a, b }], &straight),
        };
        if !level {
            return Err("a feed moves sideways and down at once");
        }
        let z = (m.from.z + m.to.z) * 0.5;
        let height = match depths {
            Depths::Cone { drop } => (z + drop - top).abs() <= SAME_MM,
            Depths::Levels { .. } => z <= top + SAME_MM,
        };
        if !height {
            return Err("a ride is not at its height");
        }
        open = open.or(Some(m.from));
        let k = levels.iter().rposition(|(l, _)| (l - z).abs() <= SAME_MM).unwrap_or_else(|| {
            levels.push((z, Cover::new(edges.len())));
            levels.len() - 1
        });
        for (i, piece) in pieces.iter().enumerate() {
            // Each way to write the arc is proved; the first one covers.
            let mut seen = |e: usize, p: &Piece| {
                if let (0, Some((_, cover)), Some(edge)) = (i, levels.get_mut(k), edges.get(e)) {
                    cover.add(e, edge, p);
                }
            };
            left = left.min(prove(piece, on, &mut work, &mut seen).ok_or(OFF)?);
        }
    }
    if let Some(p) = at {
        closes(open, p)?;
    }
    if levels.is_empty() || !left.is_finite() {
        return Err("the toolpath rides no edge");
    }
    asked(&mut levels, top, depths)?;
    if !levels.into_iter().all(|(_, cover)| cover.whole(edges)) {
        return Err("a part of a picked edge has no feed");
    }
    Ok(left)
}

const OFF: &str = "a feed is not proved on the exact edge";

fn same(p: Point3, q: Point3) -> bool {
    (p.x - q.x).hypot(p.y - q.y).hypot(p.z - q.z) <= SAME_MM
}

/// A ride that started at `open` ends at `p`. Only a closed one is judged: an
/// open run enters and leaves in the air beside its edge, and how far beside
/// depends on the width, not on the edge.
fn closes(open: Option<Point3>, p: Point3) -> Result<(), &'static str> {
    if open.is_none_or(|o| same(o, p)) { Ok(()) } else { Err("a ride does not close on its own start") }
}

/// Every level that the operation asks for is there.
fn asked(levels: &mut [(f64, Cover)], top: f64, depths: Depths) -> Result<(), &'static str> {
    let Depths::Levels { bottom, step } = depths else { return Ok(()) };
    levels.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut above = top;
    for (z, _) in levels.iter() {
        if above - z > step + SAME_MM {
            return Err("a level of the operation has no ride");
        }
        above = *z;
    }
    if (above - bottom).abs() <= SAME_MM { Ok(()) } else { Err("the last level of the operation has no ride") }
}

/// The setup that `declared` means. A document without setups names its one
/// context with an empty text, which is the first setup as `None` is.
fn setup_of(world: &World, declared: Option<&str>) -> Option<String> {
    crate::setup::effective(world, declared.filter(|s| !s.is_empty()))
}

/// The operations of one output that only [`judge`] lets through, each with
/// its proof: `only` when the output holds one operation, else those of
/// `setups` (none: the whole program; an empty name is the first setup).
fn in_output(world: &World, setups: &[String], only: Option<&str>) -> Vec<(String, Ridden)> {
    let Ok(ops) = crate::posting::program_ops(world) else { return Vec::new() };
    ops.into_iter()
        .filter(|(name, _)| only.is_none_or(|o| o == name))
        .filter_map(|(name, e)| {
            let op = model::operation_of(world, &e)?;
            let own = setup_of(world, op.setup.as_deref());
            if only.is_none() && !setups.is_empty() && !setups.iter().any(|s| setup_of(world, Some(s)) == own) {
                return None;
            }
            let proof = judge(world, &name, &op).ok()?;
            Some((name, proof))
        })
        .collect()
}

/// Why the arcs of the post `name` (`None`: no shipped one) are not known.
pub fn unjudged(name: Option<&str>) -> Option<&'static str> {
    match name {
        None => Some("a post script of your own"),
        Some(n) if JUDGED_POSTS.contains(&n) => None,
        Some(_) => Some("a post that is not on the list of checked posts"),
    }
}

/// The options that a program posts with, or the refusal of a script whose
/// output the rule does not know: it knows the arcs of [`JUDGED_POSTS`], by
/// their centre, and not a script of the user's own or an arc by its radius. `setup` is the first
/// one of the output: [`judge`] takes the first setup of the program only, so
/// an output that starts with a later one holds no such ride.
pub(crate) fn posted(world: &World, cps: &str, options: Value, setup: Option<&str>) -> Result<Value, String> {
    if setup_of(world, setup) != crate::setup::first(world) {
        return Ok(options);
    }
    let on = |key: &str| options.get(key).is_some_and(|v| v != &Value::Bool(false));
    let why = if let Some(unread) = unjudged(crate::posting::shipped_post(cps)) {
        unread
    } else if on("useRadiusArcs") {
        "the post option 'Use radius (R) arcs'"
    } else if on("smoothing") {
        "the smoothing option"
    } else {
        return Ok(options);
    };
    match in_output(world, &[], None).first() {
        None => Ok(options),
        Some((name, _)) => Err(format!(
            "{name}: this operation rides exact edges of a model imported at reduced fidelity, and {why} writes it in a way that is not checked; use a shipped post without that option, or import the model again with a tighter tolerance"
        )),
    }
}

/// One header line for each operation of the output (`in_output`) that the
/// exact ride lets through.
pub(crate) fn program_notes(world: &World, setups: &[String], only: Option<&str>) -> Vec<String> {
    in_output(world, setups, only)
        .into_iter()
        .map(|(name, p)| {
            let (edges, s) = (p.edges, if p.edges == 1 { "" } else { "s" });
            format!("Exact edges: {name} rides {edges} edge{s} of model {} within {}", p.models.join(", "), crate::fidelity_note::len_bound(world, p.within_mm))
        })
        .collect()
}

#[cfg(test)]
#[path = "exact_ride_tests.rs"]
mod tests;
