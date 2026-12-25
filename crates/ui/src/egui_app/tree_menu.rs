//! The browser's operation menu rows (split from `panes`, #343): a
//! right-click on an operation row - or on a setup's Operations row, for
//! Paste - offers the verbs and the retype list; every row is one undoable
//! command. #5952: the kit's Browser draws the menu (`NodeMenu::Items`,
//! `browser_menu`); this file only says which rows there are and what each
//! one queues.
//! Provenance: our own port of the imgui tree menu (our code); no HSMWorks
//! material consulted.

use camcraft_app::model;
use camcraft_app::operation;

use crate::actions;
use crate::state::{CommandKind, State, TreeMenuTarget, UiTarget};

use super::tree_entry;

/// The tree menu's verb rows, keyed past every kind ordinal.
const MENU_CLEAR: usize = usize::MAX;
pub(super) const MENU_DELETE: usize = usize::MAX - 1;
const MENU_RENAME: usize = usize::MAX - 2;
const MENU_COPY: usize = usize::MAX - 3;
const MENU_PASTE: usize = usize::MAX - 4;
/// #110: suppress / unsuppress, and the after-action row that steps
/// through `AfterOperation::ALL`.
const MENU_SUPPRESS: usize = usize::MAX - 5;
const MENU_AFTER: usize = usize::MAX - 6;
const MENU_SAVE_RECIPE: usize = usize::MAX - 7;
const MENU_APPLY_RECIPE: usize = usize::MAX - 8;
/// Item codes at or past this are verbs, below it are kind ordinals.
const FIRST_VERB: usize = usize::MAX / 2;

/// One menu row: a heading (`code` is `None`) or an item.
pub(super) struct Line {
    pub text: String,
    pub on: bool,
    pub code: Option<usize>,
    /// A decision row: its item is a submenu whose one child, with this
    /// text, runs it. Enter on the row only opens the submenu.
    pub confirm: Option<String>,
}

impl Line {
    fn head(text: &str) -> Self {
        Self { text: text.to_owned(), on: false, code: None, confirm: None }
    }
    fn item(text: &str, on: bool, code: usize) -> Self {
        Self { text: text.to_owned(), on, code: Some(code), confirm: None }
    }
}

/// The after-action row's text: what happens now; a click steps on.
fn after_row_label(a: operation::AfterOperation) -> &'static str {
    match a {
        operation::AfterOperation::None => "After: continue (click to change)",
        operation::AfterOperation::OptionalStop => "After: optional stop (M1)",
        operation::AfterOperation::ProgramStop => "After: program stop (M0)",
        operation::AfterOperation::GoHome => "After: go home",
    }
}

/// The operation named by an operation target, if it still stands.
fn op_of(state: &State, target: &TreeMenuTarget) -> Option<(String, camcraft_app::schema::Operation)> {
    let TreeMenuTarget::Operation(name) = target else { return None };
    let entity = model::find_by_name(&state.world, name)?;
    Some((name.clone(), model::operation_of(&state.world, &entity)?))
}

/// The entry named by an entry target, if it still stands.
fn entry_of(state: &State, target: &TreeMenuTarget) -> Option<(String, camcraft_app::schema::ProgramEntry)> {
    let TreeMenuTarget::Entry(n) = target else { return None };
    let entity = model::find_by_name(&state.world, n)?;
    Some((n.clone(), camcraft_app::program_entry::entry_of(&state.world, &entity)?))
}

/// The operation's retype menu (M9.1): what replaced the page's Type
/// combo. Grouping is the retired combo's law restated once -
/// `Section::ORDER` headers, `KindInfo::admits` hiding a section none
/// of whose kinds the machine can run (M13.5 B: the lathe's Drilling
/// header fronts the axial Drill alone, every other row of it dark),
/// and the current kind's section staying listed even when the
/// machine says no, so a mid-edit machine swap never erases the
/// operation's own name. A kind row is a submenu whose one child
/// ("Confirm change to ...") queues `ChangeOperationKind` - one undo unit,
/// the numbers carried by the one retype law. A kind that the machine does
/// not admit is a dark (disabled) item; the command door (`family_gate`)
/// still refuses the retype for any other path.
/// Empty when the target no longer stands (the menu then closes).
pub(super) fn lines(state: &State, target: &TreeMenuTarget) -> Vec<Line> {
    if let Some((_, e)) = entry_of(state, target) {
        return tree_entry::entry_lines(&e)
            .into_iter()
            .map(|(text, on, code)| Line { text: text.to_owned(), on, code, confirm: None })
            .collect();
    }
    let op = op_of(state, target);
    if matches!(target, TreeMenuTarget::Operation(_) | TreeMenuTarget::Entry(_)) && op.is_none() {
        return Vec::new();
    }
    let name = op.as_ref().map(|(n, _)| n.as_str());
    let here = op.as_ref().map(|(_, o)| o.params.kind().ordinal());
    // #110: the op's suppression and after-action, for the menu rows.
    let flow = op.as_ref().map(|(_, o)| (o.suppressed, o.after));
    // #388: an op's rows (its retype) read its own setup's machine, the
    // one the retype gate judges; a new op joins the active setup.
    // #4487: both read the work kind, so a part-in-spindle mill setup
    // offers Turning + Drill and no milling kinds.
    let machine = match &op {
        Some((_, o)) => camcraft_app::part_in_spindle::work_kind(&state.world, o.setup.as_deref()),
        None => camcraft_app::part_in_spindle::active_work_kind(&state.world),
    };
    let mut lines = vec![Line::head("Operation")];
    if name.is_some() {
        lines.push(Line::item("Rename operation", true, MENU_RENAME));
        lines.push(Line::item("Copy operation", true, MENU_COPY));
        lines.push(Line::item("Save as Cut Recipe", true, MENU_SAVE_RECIPE));
    } else if matches!(target, TreeMenuTarget::Operations) {
        lines.push(Line::item("Apply Cut Recipe…", true, MENU_APPLY_RECIPE));
    }
    lines.push(Line::item("Paste operation", state.operation_clipboard.is_some(), MENU_PASTE));
    if name.is_some() {
        lines.push(Line::item("Clear toolpath", true, MENU_CLEAR));
        lines.push(Line::item("Delete operation (undoable)", true, MENU_DELETE));
        // #110: beside the verbs, so they stay on screen however long
        // the kind list below runs.
        let suppressed = flow.is_some_and(|(s, _)| s);
        lines.push(Line::item(if suppressed { "Unsuppress operation" } else { "Suppress operation" }, true, MENU_SUPPRESS));
        // One row that steps through the after-actions (a pick is one
        // undoable edit), so the menu grows by two rows, not six.
        lines.push(Line::item(after_row_label(flow.map_or(operation::AfterOperation::None, |(_, a)| a)), true, MENU_AFTER));
    }
    // #155: a Pause / Home entry after this row (a setup's: at its end),
    // last of the verbs so every row above keeps its place.
    for (text, on, code) in tree_entry::add_lines() {
        if let Some(code) = code {
            lines.push(Line::item(text, on, code));
        }
    }
    let here_section = here.and_then(|index| operation::KindInfo::ALL.get(index).map(|k| k.section));
    for s in operation::Section::ORDER.into_iter().filter(|_| name.is_some()) {
        // The current kind's own section keeps every row (dark where
        // the machine says no); any other section lists only what the
        // door admits, and leaves the menu when that is nothing.
        let rows = if here_section == Some(s) { s.kinds() } else { s.kinds_for(machine) };
        if rows.is_empty() {
            continue;
        }
        lines.push(Line::head(s.label()));
        for i in rows {
            let Some(k) = operation::KindInfo::ALL.get(i) else { continue };
            let current = Some(i) == here;
            let text = if current { format!("{} (current)", k.label) } else { k.label.to_owned() };
            let confirm = (!current).then(|| format!("Confirm change to {}", k.label));
            lines.push(Line { text, on: k.admits(machine) && !current, code: Some(i), confirm });
        }
    }
    lines
}

/// Act on the item `code` of an operation, setup-Operations or entry menu:
/// one undoable command.
pub(super) fn act(ctx: &egui::Context, state: &mut State, target: &TreeMenuTarget, code: usize) {
    if let Some((n, e)) = entry_of(state, target) {
        tree_entry::act(state, code, &n, &e);
        return;
    }
    let op = op_of(state, target);
    if matches!(target, TreeMenuTarget::Operation(_) | TreeMenuTarget::Entry(_)) && op.is_none() {
        return;
    }
    let name = op.as_ref().map(|(n, _)| n.as_str());
    if tree_entry::add(state, code, name) {
        // queued: the add rows of an operation or a setup's list
    } else if code == MENU_PASTE {
        // A dark Paste (nothing copied) queues nothing.
        if state.operation_clipboard.is_some() {
            actions::paste_operation(state);
        }
    } else if code == MENU_APPLY_RECIPE {
        super::browser_pane::cut_recipe_dialog::open_apply(ctx, state);
    } else if let Some((name, o)) = &op {
        let name = name.clone();
        match code {
            MENU_RENAME => {
                let label = model::find_by_name(&state.world, &name)
                    .map(|e| model::operation_label(&state.world, &name, &e))
                    .unwrap_or_else(|| name.clone());
                state.rename_draft = Some((name.clone(), label));
                actions::target(state, UiTarget::Operation(name));
            }
            MENU_COPY => actions::copy_operation(state, &name),
            MENU_SAVE_RECIPE => super::browser_pane::cut_recipe_dialog::open_save(ctx, &name),
            MENU_CLEAR => state.pending.push_back(CommandKind::ClearToolpath(name)),
            MENU_DELETE => state.pending.push_back(CommandKind::DeleteOperation(name)),
            MENU_SUPPRESS => state.pending.push_back(CommandKind::SuppressOperation { name, suppressed: !o.suppressed }),
            MENU_AFTER => {
                let all = operation::AfterOperation::ALL;
                let k = all.iter().position(|a| *a == o.after).unwrap_or(0);
                let after = all.get((k + 1) % all.len()).copied().unwrap_or_default();
                state.pending.push_back(CommandKind::EditOperationAfter { name, after });
            }
            // The kit item is a submenu whose child confirms (`Line::confirm`).
            kind if kind < FIRST_VERB && kind != o.params.kind().ordinal() => {
                state.pending.push_back(CommandKind::ChangeOperationKind { name, kind });
            }
            _ => {}
        }
    }
}
