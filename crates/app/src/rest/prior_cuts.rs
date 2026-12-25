//! #7511: the cuts of the setup's earlier operations that Rotary Flow's
//! stepdown may read as air, and the digest of everything that reading
//! depends on. #8152: a staged Face reads the same cuts for the floor they
//! cleared, when the stock grid refuses it.
//!
//! One list serves both: [`prior_cuts`] hands the kernel the moves,
//! [`stepdown_digest`] puts each of those operations into the reader's
//! stamp. So an earlier operation that is edited and generated again, put
//! in another place, suppressed, or given a tool of another cutting
//! length makes the reader Stale, and the post refuses a Stale operation.
//! An earlier operation that is edited and NOT generated again is Stale
//! itself, and the post refuses it. One that was never generated has no
//! path, so nothing of it is read as cut.
//!
//! What may be read is kept narrow. In doubt the stock stands and the
//! stepdown cuts the air, as it did before:
//!
//! - milling operations of the same setup only (no hole cycle, no lathe
//!   work, no part held in the spindle);
//! - a solid end mill, bull nose or ball nose: its cutting part is a
//!   convex body of the stated radius, corner and flute length. An
//!   indexable cutter has a lead angle and seats, so it is not read;
//! - not a suppressed operation, and not one with a compensated stretch:
//!   the operator's register moves that wall;
//! - no operation of a pattern folder, on either side: the post writes
//!   the folder's copies at other places, and copy 1 can be off;
//! - nothing at all when the program asks the control to smooth or blend
//!   the path ([`posted_exact`]: the #616 flag of the active setup or of
//!   the reader's, for every kind; a post whose header or options blend).
//!   Those inputs are in the digest, so changing them makes the reader
//!   Stale. A post or options chosen at post time are judged then, on the
//!   script that runs: a reader that read cuts is refused on a blend;
//! - nothing ahead of a probe that sets a work offset (not a suppressed
//!   one: it is not posted): the control moves the frame there, and the
//!   earlier cut with it.
//!
//! What else may move a posted path away from its cache, and why it is not
//! read for: the post's arc fit and rounding stay inside the carve's
//! margin (`SURE`, three times the arc fit tolerance); a five-axis post
//! subdivides only moves that turn the tool, and those are read at their
//! ends only; a rotated work offset posted to the control (G68) is a rigid
//! move of both operations alike; feed limits change no position. The
//! tool length and wear registers, and what the control does on its own
//! settings, are the operator's, as for every cached path the program and
//! verify read. A tool is read by its numbers (diameter, corner, flute
//! length), as every law reads it, not by a drawn cutter.
//!
//! Provenance: our own design over `ahead`'s walk; no vendor material.

use std::hash::Hasher;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::{ahead_of, digest_of, Ahead};
use crate::model;
use crate::multiaxis::PriorCut;
use crate::operation::{OpParams, OpType, Section};
use crate::tools::{Tool, ToolKind};

/// Whether an operation reads the cuts ahead of it as air: Rotary Flow
/// with a stepdown.
fn reads(params: &OpParams) -> bool {
    matches!(params, OpParams::RotaryFlow { stepdown: Some(_), .. })
}

/// Whether an operation reads the floor that the cuts ahead cleared: an
/// upright Face staged from a Top Z (#8152), and only when the stock grid
/// refuses it. Its path then carries [`FACE_FLOOR_NOTE`].
fn face_reads(params: &OpParams) -> bool {
    matches!(params, OpParams::Face { stepdown: Some(_), top_z: Some(_), tilt: None, .. })
}

/// The note of a Face staged from the floor that the cuts ahead cleared
/// (#8152): a post that lets the control blend the path refuses it.
pub const FACE_FLOOR_NOTE: &str = "Stock at start: staged from the floor that earlier operations cut; stock left beside it may meet the tool's flank within 0.06 mm of its edge";

/// Whether the operation `name` is machined in a 3+2 frame: a Face reads
/// its cuts in the setup's own frame only.
fn tilted(world: &World, name: &str) -> bool {
    model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e)).is_none_or(|op| op.params.tilt().is_some())
}

#[path = "posted_exact.rs"]
mod posted_exact;
pub(crate) use posted_exact::posted;

/// Whether `op` is a probe that sets a work offset when it is posted.
fn sets_offset(op: &crate::schema::Operation) -> bool {
    !op.suppressed && matches!(op.params, OpParams::Probe { set_wcs: Some(_), .. })
}

/// The operations ahead of `name` whose cut may be read, in program
/// order, each with its tool and the signature of its poses.
/// `exact`: nothing when the program lets the control blend the path
/// ([`posted_exact::why`]); a Face's digest passes `false` (#8152: its
/// read is judged at post time on its note, so a post option edit does not
/// make every staged Face Stale).
fn credited(world: &World, name: &str, setup: Option<&str>, with_moves: bool, exact: bool) -> Vec<(Ahead, Tool, u64)> {
    let patterned = |op: &str| crate::pattern_folder::folder_of_member(world, op).is_some();
    if crate::part_in_spindle::of(world, setup).is_some() || patterned(name) || (exact && posted_exact::why(world, setup).is_some()) {
        return Vec::new();
    }
    let live = |a: &Ahead| model::find_by_name(world, &a.name).and_then(|e| Some((model::operation_of(world, &e)?, e)));
    let mut ahead = ahead_of(world, name, setup, with_moves);
    if let Some(i) = ahead.iter().rposition(|a| a.kind == OpType::Probe && live(a).is_some_and(|(op, _)| sets_offset(&op))) {
        ahead.drain(..=i);
    }
    ahead
        .into_iter()
        .filter(|a| a.cut && a.lift == 0.0 && a.nose.is_none() && !patterned(&a.name))
        .filter(|a| a.kind != OpType::Drill && matches!(a.kind.info().section, Section::Mill2D | Section::Mill3D | Section::MultiAxis))
        .filter_map(|a| {
            let (op, e) = live(&a).filter(|(op, _)| !op.suppressed)?;
            let plain = e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| t.path.comps.is_empty().then_some(t.pose_sig()));
            let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t))?;
            let solid = tool.indexable.is_none() && matches!(tool.kind, ToolKind::EndMill | ToolKind::BullNose | ToolKind::BallNose);
            let pose = plain.flatten().filter(|_| solid)?;
            Some((a, tool, pose))
        })
        .collect()
}

/// The corner radius the reading takes: a ball's whole radius, else the
/// larger of the two the tool states.
fn corner_of(a: &Ahead, tool: &Tool) -> f64 {
    if a.ball { a.radius } else { a.corner.unwrap_or(0.0).max(tool.corner_r) }
}

/// What the setup's earlier operations cut, for an operation of `params`
/// that reads it; empty for every other one.
#[must_use]
pub fn prior_cuts(world: &World, name: &str, setup: Option<&str>, params: &OpParams) -> Vec<PriorCut> {
    let face = face_reads(params);
    if !(reads(params) || face) {
        return Vec::new();
    }
    credited(world, name, setup, true, true)
        .into_iter()
        .filter(|(a, _, _)| !(face && tilted(world, &a.name)))
        .map(|(a, tool, _)| PriorCut { corner: corner_of(&a, &tool), radius: a.radius, flute_len: tool.flute_len, moves: a.moves })
        .collect()
}

/// The program-ahead term of the stamp of an operation of `params`:
/// [`super::super::prior_digest`], and for a reader of [`prior_cuts`] also
/// each operation it reads with the tool numbers and the poses it reads,
/// and what decides whether the control blends the path
/// ([`posted_exact::term`]). An operation that reads none keeps its
/// term.
#[must_use]
pub fn stepdown_digest(world: &World, name: &str, setup: Option<&str>, params: &OpParams) -> Option<u64> {
    let whole = super::super::prior_digest(world, name, setup);
    let face = face_reads(params);
    if !(reads(params) || face) {
        return whole;
    }
    let read: Vec<_> = credited(world, name, setup, false, !face).into_iter().filter(|(a, _, _)| !(face && tilted(world, &a.name))).collect();
    if read.is_empty() {
        return whole;
    }
    let mut h = std::hash::DefaultHasher::new();
    if face {
        // #8152: the scoped salt of a Face that reads the floor; such a
        // cache reads Stale once. Its post is judged on its note.
        h.write(b"face-floor-prior-cuts-8152");
        h.write_u64(whole.unwrap_or_default());
    } else {
        h.write(b"rotary-flow-prior-cuts-7511");
        h.write_u64(whole.unwrap_or_default());
        h.write_u64(posted_exact::term(world, setup));
    }
    for (a, tool, pose) in read {
        for x in [corner_of(&a, &tool), tool.flute_len] {
            h.write_u64(x.to_bits());
        }
        h.write_u64(pose);
        h.write_u64(digest_of(&[a]));
    }
    Some(h.finish())
}
