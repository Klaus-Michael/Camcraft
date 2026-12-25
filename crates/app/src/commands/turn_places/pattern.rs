//! #8412: a pattern folder repeats its members along the X and Y of the
//! setup. A turn moves copy 1 with the part, and the direction of the copies
//! stays, because it can be the pitch of whole parts on the table. The
//! simulation judges copy 1 only, so no check finds a copy that misses its
//! hole. So a folder remembers the turn, and the post waits until the user
//! marks the copies as reviewed.
//!
//! One rule, and no list of the ways to change a folder: the review stores
//! the state that it covers, and the hold compares that state with the state
//! now. Provenance: our own pattern folder and review note laws.

use std::collections::HashSet;

use flecs_ecs::prelude::{Entity, World};

use super::Location;
use super::bodies;
use crate::model;
use crate::operation::SrcRef;
use crate::pattern_folder::{PatternReview, PatternTurn, ReviewedMember, copy_count, pattern_of};
use crate::program_entry::{effective_setup, sequence};
use crate::schema::{Operation, PatternDef, PatternKind};
use crate::setup;
use crate::setup_align::{alignment, compose, inverse};

/// The review note of a member; only the user can clear it (`MarkOperationReviewed`).
pub const DIRECTION: &str = "the part was turned after the direction of its pattern folder was stated: check the direction of the copies, and correct it";

/// A copy that moves less stands still: the longest pattern reads back from
/// a file with an error of about 1e-8 mm.
const STILL_MM: f64 = 1e-6;

/// Folders that a command writes: key, before, after.
pub(crate) type Folders = Vec<(String, PatternDef, PatternDef)>;

pub(crate) fn write(world: &World, rows: &Folders, forward: bool) {
    for (key, before, after) in rows {
        if let Some(e) = model::find_by_name(world, key) {
            e.entity_view(world).set(if forward { after.clone() } else { before.clone() });
        }
    }
}

/// The folders of `setup` (`None`: of each setup) with a turn of the setup,
/// of a part or of a profile. It deletes
/// their review. An operation can be out of the folder during the turn, so
/// the folder remembers it, whatever its members and copies are.
pub(crate) fn folders(world: &World, setup: Option<&str>, delta: Location) -> Folders {
    if !turns(delta) {
        return Vec::new();
    }
    let rows = sequence(world).into_iter().filter(|(_, e)| setup.is_none() || effective_setup(world, e).as_deref() == setup);
    rows.filter_map(|(key, e)| pattern_of(world, &e).map(|def| (key, def))).map(turned).collect()
}

fn turned((key, before): (String, PatternDef)) -> (String, PatternDef, PatternDef) {
    let after = PatternDef { turn: Some(PatternTurn::default()), ..before.clone() };
    (key, before, after)
}

/// The review notes of an operation: those that it stores, and the note on
/// the copies of its folder. The post, the lists and the review read this.
#[must_use]
pub fn review_notes(world: &World, op: &Entity) -> Vec<String> {
    let mut notes = model::operation_meta_of(world, op).needs_review;
    notes.extend(open(world, op).map(|_| DIRECTION.to_owned()));
    notes
}

/// Whether the copies of this operation wait for a review.
pub(crate) fn waits(world: &World, op: &Entity) -> bool {
    open(world, op).is_some()
}

/// The folder that writes a copy of this operation away from copy 1, after a
/// turn, in a state that no review covers; and that state.
fn open(world: &World, op: &Entity) -> Option<(Entity, PatternDef, PatternReview)> {
    // Each row of the operation list asks this in each frame, so the folders
    // that did not turn cost no name, no sort and no copy.
    let mut turned = Vec::new();
    world.each_entity::<&PatternDef>(|e, def| {
        if def.turn.is_some() && !def.suppressed {
            turned.push((*e, def.clone()));
        }
    });
    if turned.is_empty() {
        return None;
    }
    let name = model::name_of(world, op)?;
    let (folder, def) = turned.into_iter().find(|(_, def)| def.members.contains(&name))?;
    let setup = effective_setup(world, &folder);
    let now = state(world, setup.as_deref(), &def);
    let reviewed = def.turn.as_ref().and_then(|t| t.reviewed.as_ref()).is_some_and(|r| same(r, &now));
    let copies = (2..=copy_count(&def.kind)).any(|n| !def.disabled_instances.contains(&n));
    (!reviewed && copies && effective_setup(world, op) == setup).then_some((folder, def, now))
}

/// The folder with a review of its state now, when `op` waits for one.
pub(crate) fn reviewed(world: &World, op: &Entity) -> Folders {
    let Some((folder, before, now)) = open(world, op) else { return Vec::new() };
    let after = PatternDef { turn: Some(PatternTurn { reviewed: Some(now) }), ..before.clone() };
    model::name_of(world, &folder).map(|key| (key, before, after)).into_iter().collect()
}

fn state(world: &World, setup: Option<&str>, def: &PatternDef) -> PatternReview {
    let member = |key: &String| {
        let e = model::find_by_name(world, key);
        ReviewedMember {
            key: key.clone(),
            setup: e.and_then(|e| effective_setup(world, &e)),
            suppressed: e.is_some_and(|e| crate::active_program::is_suppressed(world, &e)),
            sources: e.and_then(|e| model::operation_of(world, &e)).map(|op| sources(world, &op)).unwrap_or_default(),
        }
    };
    let mut disabled = def.disabled_instances.clone();
    disabled.sort_unstable();
    PatternReview {
        rot: alignment(world, setup).unwrap_or_default().rot,
        kind: def.kind.clone(),
        members: def.members.iter().map(member).collect(),
        disabled,
    }
}

/// The turn and the shape of what the operation cuts. A shift is not a part
/// of it: the copies go with copy 1.
fn sources(world: &World, op: &Operation) -> Vec<([f64; 4], u64)> {
    let mut names: Vec<String> = match &op.src {
        SrcRef::Stock => {
            let (named, second) = super::bodies::standing_stocks(world, op.setup.as_deref());
            std::iter::once(named).chain(second).collect()
        }
        SrcRef::Entity(name) => vec![name.clone()],
        SrcRef::Selection(items) => items.iter().map(|i| i.entity.clone()).collect(),
    };
    names.sort_unstable();
    names.dedup();
    let source = |name: &String| {
        let e = model::find_by_name(world, name)?;
        let shape = super::shapes::shape(world, &e);
        Some((model::transform_of(world, &e).unwrap_or_default().rot, shape.unwrap_or_default()))
    };
    names.iter().filter_map(source).collect()
}

/// A file writes each number in full, but the load makes a direction a unit
/// vector again, and that can change its last digit.
fn same(a: &PatternReview, b: &PatternReview) -> bool {
    // How far the last copy of a row moves, in mm: a pattern can be 100 km
    // long, so a limit on the direction alone would let a copy move.
    let off = |n: u32, d: &[f64; 3], s: f64, dir: &[f64; 3], spacing: f64| {
        let last = f64::from(n.saturating_sub(1));
        (d[0] * s - dir[0] * spacing).hypot(d[1] * s - dir[1] * spacing) * last
    };
    let kind = match (&a.kind, &b.kind) {
        (PatternKind::Linear { dir: d, count: n, spacing: s }, PatternKind::Linear { dir, count, spacing }) => {
            n == count && off(*n, d, *s, dir, *spacing) <= STILL_MM
        }
        (
            PatternKind::Grid { dir1: d1, count1: n1, spacing1: s1, dir2: d2, count2: n2, spacing2: s2 },
            PatternKind::Grid { dir1, count1, spacing1, dir2, count2, spacing2 },
        ) => n1 == count1 && n2 == count2 && off(*n1, d1, *s1, dir1, *spacing1) + off(*n2, d2, *s2, dir2, *spacing2) <= STILL_MM,
        _ => false,
    };
    let of = |rot: &[f64; 4]| Location { rot: *rot, ..Default::default() };
    // A damaged file can hold a review with no rotation in it (all zeros):
    // the product is then zero, which is not "no turn".
    let unit = |rot: &[f64; 4]| (rot.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-6;
    let still = |a: &[f64; 4], b: &[f64; 4]| unit(a) && !turns(compose(of(a), inverse(of(b))));
    let member = |(a, b): (&ReviewedMember, &ReviewedMember)| {
        let sources = a.sources.iter().zip(&b.sources).all(|(a, b)| a.1 == b.1 && still(&a.0, &b.0));
        a.key == b.key && a.setup == b.setup && a.suppressed == b.suppressed && a.sources.len() == b.sources.len() && sources
    };
    let members = a.members.len() == b.members.len() && a.members.iter().zip(&b.members).all(member);
    kind && still(&a.rot, &b.rot) && a.disabled == b.disabled && members
}

/// Whether a save must state that this folder did not turn: its setup holds
/// the part turned, or a model of the document was turned by its own
/// transform (#8879: an older file can hold that turn and no statement, and
/// the stock names no model). A fixture is no part only where the live turn
/// exempts it (#8927: the tag of an imported or tagged body hides no turned
/// part); #8605 asks a turned fixture by name. An older version drops the
/// statement, so a folder that was turned there is found again.
pub(crate) fn checked(world: &World, folder: &Entity) -> bool {
    let setup_turned = alignment(world, effective_setup(world, folder).as_deref()).is_some_and(turns);
    let part_turned = model::model_entities(world)
        .into_iter()
        .any(|(name, e)| !turned_exempt(world, &name, &e) && turns(model::transform_of(world, &e).unwrap_or_default()));
    (setup_turned || part_turned) && pattern_of(world, folder).is_some_and(|def| def.turn.is_none())
}

/// The exemption of the live turn (`Changes::model`, turn_places.rs): a vise
/// or a plate that CamCraft made and that no operation cuts turns under no
/// pattern folder, so it is no part of one. Each other body can be the part,
/// with a tag or without one. A load has no stock in flight, so the cut reads
/// the stocks the body can be the part of (`bodies::stocks_of`), as the live
/// turn's own check of a fixture does.
fn turned_exempt(world: &World, name: &str, e: &Entity) -> bool {
    if !(model::is_fixture(world, e) && bodies::is_workholding(world, name)) {
        return false;
    }
    let stocks = bodies::stocks_of(world, name);
    !setup::operation_order(world)
        .iter()
        .filter_map(|(_, op)| model::operation_of(world, op))
        .any(|op| bodies::cuts(world, &op, name, &stocks))
}

/// A file of an older version cannot say if the folder or the part came
/// first. So each folder in a turned setup with no statement asks once, and
/// each folder with a member that a move of the part `left_behind` (#8605).
pub(super) fn check_loaded(world: &World, stated: &HashSet<String>, left_behind: &HashSet<String>) {
    let member = |e: &Entity| pattern_of(world, e).is_some_and(|def| def.turn.is_none() && def.members.iter().any(|m| left_behind.contains(m)));
    let asked = sequence(world).into_iter().filter(|(key, e)| !stated.contains(key) && (checked(world, e) || member(e)));
    let rows: Folders = asked.filter_map(|(key, e)| pattern_of(world, &e).map(|def| turned((key, def)))).collect();
    write(world, &rows, true);
}

fn turns(delta: Location) -> bool {
    let [x, y, z, _] = delta.rot;
    x.abs().max(y.abs()).max(z.abs()) > 1e-12
}
