//! Pattern-folder copy resolution for [`crate::fixture_clearance`] (#7223):
//! mirrors [`crate::posting_pattern`] so every enabled shifted copy of an
//! active pattern folder is judged by the clearance report, and folder
//! refusals mark the setup `not_checked` rather than `pass`.
//!
//! Provenance: our own mirror of `posting_pattern::active`, `refusal`, and
//! `enabled_offsets`; no vendor material consulted.

use std::collections::HashMap;

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::pattern_folder::{enabled_offsets, folders, member_problem};
use crate::posting::{offset_frame, OffsetFrame};
use crate::schema::PatternDef;
use crate::{active_program, program_entry, setup, setup_wcs_flip};

type ActiveFolder = (String, PatternDef, Vec<String>);

pub(super) struct SetupPatterns {
    pub refusals: Vec<String>,
    copies: HashMap<String, Vec<(String, [f64; 3])>>,
}

impl SetupPatterns {
    pub(super) fn copies_for(&self, op_key: &str) -> &[(String, [f64; 3])] {
        self.copies.get(op_key).map_or(&[], Vec::as_slice)
    }
}

fn label(world: &World, key: &str) -> String {
    model::find_by_name(world, key)
        .map_or_else(|| key.to_owned(), |e| model::operation_label(world, key, &e))
}

fn active_folders(world: &World, ops: &[(String, Entity)]) -> Vec<ActiveFolder> {
    folders(world)
        .into_iter()
        .filter(|(_, def)| !def.suppressed)
        .filter_map(|(name, def)| {
            let posted: Vec<String> = def
                .members
                .iter()
                .filter(|m| ops.iter().any(|(n, _)| n == *m))
                .cloned()
                .collect();
            (!posted.is_empty()).then_some((name, def, posted))
        })
        .collect()
}

fn folder_refusal(
    world: &World,
    (name, def, posted): &ActiveFolder,
    all: &[ActiveFolder],
    ops: &[(String, Entity)],
) -> Option<String> {
    let folder = label(world, name);
    for (other, _, theirs) in all.iter().filter(|(other, _, _)| other != name) {
        if let Some(m) = posted.iter().find(|m| theirs.contains(*m)) {
            return Some(format!(
                "{folder}: member '{}' is also in pattern folder '{}' - an operation belongs to one folder only; set the members of one folder again",
                label(world, m),
                label(world, other)
            ));
        }
    }
    let declared = def.setup.as_deref();
    let square = setup::wcs_entity(world, declared)
        .and_then(|e| model::transform_of(world, &e))
        .is_none_or(|loc| matches!(offset_frame(&loc), OffsetFrame::Square));
    if !square || setup_wcs_flip::of_setup(world, declared).iter().any(|f| *f) {
        return Some(format!(
            "{folder}: the setup's WCS is turned or flipped - a pattern folder copies along an unturned WCS only"
        ));
    }
    let home = setup::effective(world, declared);
    for m in &def.members {
        let Some(e) = model::find_by_name(world, m) else {
            return Some(format!("{folder}: member '{m}' is gone - set the folder's members again"));
        };
        if let Some(why) = member_problem(world, m, &e) {
            return Some(format!("{folder}: {why}"));
        }
        if program_entry::effective_setup(world, &e) != home {
            return Some(format!(
                "{folder}: member '{}' is in another setup - move it back or take it out",
                label(world, m)
            ));
        }
    }
    let at = ops.iter().position(|(n, _)| *n == posted[0]);
    let together = at.is_some_and(|i| {
        ops.get(i..i + posted.len())
            .is_some_and(|s| s.iter().map(|(n, _)| n).eq(posted.iter()))
    });
    if !together {
        return Some(format!(
            "{folder}: its member operations must stand directly after it, in folder order - reorder them"
        ));
    }
    None
}

/// Resolve active pattern folders for `target` setup: collect any folder
/// refusals (matching `posting_pattern::refusal`) and the enabled shifted
/// `(copy_label, shift)` pairs per member operation key.
pub(super) fn for_setup(
    world: &World,
    target: Option<&str>,
    setup_ops: &[(String, Entity)],
) -> SetupPatterns {
    let all_ops = active_program::active(world);
    let active = active_folders(world, &all_ops);
    let mut refusals = Vec::new();
    let mut copies: HashMap<String, Vec<(String, [f64; 3])>> = HashMap::new();

    for folder in &active {
        let (name, def, posted) = folder;
        let in_target = setup::effective(world, def.setup.as_deref()).as_deref() == target
            || posted.iter().any(|m| setup_ops.iter().any(|(k, _)| k == m));
        if !in_target {
            continue;
        }
        if let Some(why) = folder_refusal(world, folder, &active, &all_ops) {
            refusals.push(why);
            continue;
        }
        let folder_label = label(world, name);
        for (copy, shift) in enabled_offsets(def).into_iter().filter(|(_, o)| *o != [0.0; 3]) {
            for m in posted {
                let copy_label = format!("{} copy {copy} ({folder_label})", label(world, m));
                copies.entry(m.clone()).or_default().push((copy_label, shift));
            }
        }
    }

    SetupPatterns { refusals, copies }
}
