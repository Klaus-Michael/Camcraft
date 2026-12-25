//! The Geometry tab's hole pick (#6098): armed on a Drill, Bore or Thread
//! page, a plain click on a hole's round wall or its round edge toggles
//! that ONE hole in or out of the list. The rule is the app's
//! (`operation::pick_hole`, shared with the MCP `add_picked_hole` and
//! `remove_picked_hole` tools): the hole's centre, axis and diameter come
//! from recognition in the operation's source, never from the click, and
//! a click on no recognised hole is refused by name and changes nothing.
//! Each landed pick is one undoable `EditOperationParams` built on the
//! STORED operation, with only its hole list changed; while the page holds
//! edits that are not applied, a pick is refused by name, so it never
//! commits them and never drops them (review of #6134).
//!
//! Provenance: our own viewport pick over general CAM hole selection; no
//! vendor material consulted.

use camcraft_app::commands::EditOperationParams;
use camcraft_app::model;
use camcraft_app::operation::{self, HolePick, HolePickAction, OpParams};
use camcraft_app::pick::FeaturePick;
use camcraft_app::units;

use crate::egui_app::op_tabs::SEC_GEO;
use crate::state::{CommandKind, ErrorScope, OpUi, State, UiTarget};

/// The pick button's words, as the page and its tests find them.
pub const PICK_HOLES: &str = "Pick holes";
pub const STOP_PICKING: &str = "Stop picking holes";
/// What a hole pick edits.
const HOLE_LIST: &str = "hole list";

/// One landed pick of a hole or a sheet tab (#5319): the same edit, with
/// the sentence the status line says once it is stored.
#[derive(Debug)]
pub struct Picked {
    pub name: String,
    pub params: OpParams,
    pub said: String,
    /// What the pick edits, as a refusal names it.
    pub what: &'static str,
    /// #7642: new source model when a pick on a model switches off Stock.
    pub new_source: Option<camcraft_app::operation::SrcRef>,
}

/// Store one landed pick as one undoable edit (the `PickedHole` command).
pub(crate) fn apply(state: &mut State, picked: Picked) {
    let Picked { name, params, said, what, new_source } = picked;
    let built = match new_source {
        Some(src) => EditOperationParams::with_source(&state.world, &name, params, src),
        None => EditOperationParams::new(&state.world, &name, params),
    };
    match built {
        Ok(command) => {
            state.history.execute(&state.world, command);
            state.doc_version += 1;
            *state.status = said;
        }
        Err(err) => state.refuse(ErrorScope::Operation, format!("{what} not updated: {err}")),
    }
}

/// A landed hole (or tab, #5319) pick re-mirrors the same page; the
/// picks stay armed there so the next click picks the next one.
pub(crate) fn remirror(state: &mut State, name: &str, op: &camcraft_app::schema::Operation) {
    let armed = if state.op_ui.name == name { state.op_ui.picks } else { Default::default() };
    state.op_ui = OpUi::from_op(name, op);
    state.op_ui.picks = armed;
}

/// Does this draft keep a hole list that a pick can edit?
#[must_use]
pub fn takes(params: &OpParams) -> bool {
    matches!(params, OpParams::Drill { .. } | OpParams::Bore { .. } | OpParams::Thread { .. })
}

/// Arm the hole pick; every other viewport collector stands down.
pub fn arm(state: &mut State) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::HolePick);
    state.op_ui.picks.holes = true;
    *state.status = "Picking holes: click a hole's wall or round edge to add it; click a listed hole to remove it".into();
}

/// Disarm the hole pick.
pub fn disarm(state: &mut State) {
    if state.op_ui.picks.holes {
        state.op_ui.picks.holes = false;
        state.clear_pick_highlight();
    }
}

/// The page's button: arm, or stop.
pub fn toggle(state: &mut State) {
    if state.op_ui.picks.holes {
        disarm(state);
        *state.status = "Stopped picking holes".into();
    } else {
        arm(state);
    }
}

/// Whether viewport clicks route to the hole pick now.
#[must_use]
pub fn collecting(state: &State) -> bool {
    state.op_ui.picks.holes
        && takes(&state.op_ui.params)
        && !state.op_ui.name.is_empty()
        && state.panels_open.properties
        && state.properties_shown
        && state.section_shown(SEC_GEO)
        && state.pane_target() == UiTarget::Operation(state.op_ui.name.clone())
}

/// One viewport hit: the hole under it goes in or out of the open
/// operation's list (the page draft follows, and the edit lands as one
/// command). A refusal names why and changes nothing.
pub fn take(state: &mut State, found: &FeaturePick) {
    if !state.op_ui.picks.holes {
        return;
    }
    let name = state.op_ui.name.clone();
    let Some(op) = model::find_by_name(&state.world, &name).and_then(|e| model::operation_of(&state.world, &e)) else {
        state.refuse_drop(format!("no operation named '{name}'"));
        return;
    };
    let label = op.params.kind().info().label;
    if let Some(why) = operation::hole_pick_frame_problem(&state.world, op.setup.as_deref()) {
        state.refuse_drop(format!("{label}: {why}"));
        return;
    }
    if op.params != state.op_ui.params || op.area != state.op_ui.area || op.tool != state.op_ui.tool {
        state.refuse_drop(format!("{label}: the page has edits that are not applied - Apply them (or close the page to drop them) before you pick holes"));
        return;
    }
    let pick = HolePick { picked: Some(&found.entity), at: found.at, action: HolePickAction::Toggle };
    let done = match operation::pick_hole(&state.world, &name, &op.params, op.setup.as_deref(), &op.src, pick) {
        Ok(done) => done,
        Err(why) => {
            state.refuse_drop(why);
            return;
        }
    };
    let u = state.units();
    let h = done.hole;
    let count = match &done.params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes.len(),
        _ => 0,
    };
    let mut said = format!(
        "{label}: hole {} {} (X {} Y {} Ø{} {}) - {count} in the list",
        done.number,
        if done.added { "added" } else { "removed" },
        units::len(h.xy.x, u, 3),
        units::len(h.xy.y, u, 3),
        units::len(2.0 * h.radius, u, 3),
        u.as_str(),
    );
    if let Some(camcraft_app::operation::SrcRef::Entity(ref model_name)) = done.new_source {
        state.op_ui.src_kind = 1;
        state.op_ui.src_name.clone_from(model_name);
        said.push_str(&format!("; Source set to {model_name}"));
    }
    for note in &done.notes {
        said.push_str("; ");
        said.push_str(note);
    }
    state.op_ui.params = done.params.clone();
    state.pending.push_back(CommandKind::PickedHole(Picked {
        name,
        params: done.params,
        said,
        what: HOLE_LIST,
        new_source: done.new_source,
    }));
}

/// Remove one axial hole by 0-based index from the open Drill, Bore or Thread
/// operation (#6099: keyboard and AccessKit equal path to modifier-click).
/// When the page draft matches the stored operation, commits immediately as
/// one undoable `EditOperationParams`; when unapplied draft edits exist,
/// removes from the draft so those edits are neither dropped nor prematurely
/// committed.
pub(crate) fn remove_at(state: &mut State, name: &str, index: usize) {
    let remove_from = |params: &mut OpParams| -> Option<(camcraft_app::drilling::Hole, usize)> {
        let holes = match params {
            OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes,
            _ => return None,
        };
        if index >= holes.len() {
            return None;
        }
        let removed = holes.remove(index);
        Some((removed, holes.len()))
    };
    let stored = model::find_by_name(&state.world, name).and_then(|e| model::operation_of(&state.world, &e));
    let clean = stored.as_ref().is_some_and(|op| {
        op.params == state.op_ui.params && op.area == state.op_ui.area && op.tool == state.op_ui.tool
    });
    if clean && let Some(op) = stored {
        let mut next = op.params.clone();
        let Some((h, count)) = remove_from(&mut next) else { return };
        let u = state.units();
        let label = op.params.kind().info().label;
        let said = format!(
            "{label}: hole {} removed (X {} Y {} Ø{} {}) - {count} in the list",
            index + 1,
            units::len(h.xy.x, u, 3),
            units::len(h.xy.y, u, 3),
            units::len(2.0 * h.radius, u, 3),
            u.as_str(),
        );
        state.op_ui.params = next.clone();
        state.pending.push_back(CommandKind::PickedHole(Picked {
            name: name.to_owned(),
            params: next,
            said,
            what: HOLE_LIST,
            new_source: None,
        }));
    } else {
        let _ = remove_from(&mut state.op_ui.params);
    }
}
