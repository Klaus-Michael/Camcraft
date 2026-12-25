//! #3930 (U4b of #3663): a saved tool's Properties page is a summary. It
//! shows what the tool is - the type, the sizes, the holder, the speeds,
//! the material group and the tool number - as read-only rows, and one
//! door, "Edit in tool library", that opens the tool library window on
//! the tool. The window edits each of these (its Tool, Recipes and
//! Details tabs and its Body section), so Properties no longer has a
//! second draft of them to Apply.
//! #7414: the door opens the window on the tool's Tool tab, and each
//! geometry row has its own Edit button, which opens that tab with the
//! row's field in focus (the find-a-field request of #6443). The tool shape
//! window's Profile tab names the same place ([`numbers_note`]).
//! Provenance: our own read-only page over the tool draft; no HSMWorks
//! material involved.

use egui::Ui;

use camcraft_app::tools::ToolKind;
use camcraft_app::units::{self, Unit};

use super::layout::{list_row_truncated, note, prop_row, small_button};
use crate::state::{State, ToolEditorTab};

/// The button that opens the tool library window on the tool.
pub(crate) const EDIT_IN_LIBRARY: &str = "Edit in tool library";
/// #7414: a geometry row's button; its accessible name adds the row's label.
pub(crate) const EDIT: &str = "Edit";
/// #7414: the Profile tab's line on where the tool's numbers are edited,
/// and its button.
pub(crate) const NUMBERS_NOTE: &str = "Diameter, flute length and shank are edited on the tool library's Tool tab.";
pub(crate) const OPEN_TOOL_TAB: &str = "Open Tool tab";
/// #7414: an Edit button's hover, and a ball nose corner's (its field is
/// the diameter).
const EDIT_HOVER: &str = "open this field on the tool library's Tool tab";
pub(crate) const BALL_CORNER_HOVER: &str = "a ball nose's corner radius is half its diameter: opens Diameter on the tool library's Tool tab";
/// The room an Edit button takes at the row's right end.
const EDIT_ROOM: f32 = 44.0;

/// The door to the window: opens it (or keeps it open) on `name`, on its
/// Tool tab (#7414). The Properties subject and the document selection do
/// not change.
pub(super) fn edit_button(ui: &mut Ui, state: &mut State, name: &str) {
    if ui
        .button(EDIT_IN_LIBRARY)
        .on_hover_text("open this tool in the tool library window: its geometry, holder, body, recipes and details")
        .clicked()
    {
        open_numbers(state, name, None);
    }
}

/// #7414: open `name` in the tool library window on its Tool tab, where
/// its numbers are, whatever tab the window showed last; with `field`, the
/// Tool tab focuses the row of that label when it draws it. #8275: while
/// the editor holds unapplied drafts of another tool it asks first
/// (`leave_prompt::open_tool`); the tab and the focus are then not moved.
pub(crate) fn open_numbers(state: &mut State, name: &str, field: Option<&'static str>) {
    super::tool_library_dialog::leave_prompt::open_tool(state, name);
    if let Some(editor) = state.tool_library.as_mut().and_then(|v| v.editor.as_mut()).filter(|e| e.draft.name == name) {
        editor.face.tab = ToolEditorTab::Tool;
        editor.focus = field;
    }
}

/// #7414: the tool shape window's line on where the tool's numbers are
/// edited - the tool library's Tool tab - with the button that opens them:
/// a dimmed line that wraps, and a small button.
fn numbers_note(ui: &mut Ui, state: &mut State) {
    ui.add_space(6.0);
    note(ui, NUMBERS_NOTE);
    if small_button(ui, OPEN_TOOL_TAB).on_hover_text("open this tool in the tool library window on its Tool tab").clicked() {
        let name = state.tool_ui.name.clone();
        open_numbers(state, &name, None);
    }
}

/// The widest controls column that is a side column (240 pt beside the
/// points); a wider one stands over the points, in a narrow window.
const SIDE_COLUMN_W: f32 = 260.0;

fn note_drawn() -> egui::Id {
    egui::Id::unique("camcraft.tool_numbers_note")
}

/// #7414: the line at the foot of the Profile tab's controls column (Draw
/// holder and Draw cutter) when that column stands beside the taller points
/// column: there it adds no height. Only a saved tool reaches the column.
pub(super) fn numbers_note_in_column(ui: &mut Ui, state: &mut State) {
    if ui.available_width() > SIDE_COLUMN_W {
        return;
    }
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx().data_mut(|d| d.insert_temp(note_drawn(), frame));
    numbers_note(ui, state);
}

/// #7414: the line at the foot of the Profile tab when no side column drew
/// it this frame (a narrow window stacks the controls over the points), so
/// it moves none of the stacked parts. `exists`: only a saved tool.
pub(super) fn numbers_note_after(ui: &mut Ui, state: &mut State, exists: bool) {
    let frame = ui.ctx().cumulative_frame_nr();
    if exists && ui.ctx().data(|d| d.get_temp::<u64>(note_drawn())) != Some(frame) {
        numbers_note(ui, state);
    }
}

/// The read-only rows of the tool draft (synced from the document). A
/// geometry row's Edit button gives the label of the Tool tab's row that
/// edits it (#7414); the caller opens the window there.
pub(super) fn rows(ui: &mut Ui, state: &State) -> Option<&'static str> {
    let u = state.units();
    let t = &state.tool_ui;
    let kind = t.tool_kind();
    let l = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    let mut edit = None;
    row(ui, "Type", super::tool_settings_grid::kind_name(t.kind));
    match kind {
        ToolKind::Electrode => {
            edit_row(ui, "Electrode X size", &l(t.diameter), "Electrode X size", EDIT_HOVER, &mut edit);
            edit_row(ui, "Electrode Y size", &l(t.width), "Electrode Y size", EDIT_HOVER, &mut edit);
        }
        ToolKind::Torch | ToolKind::Waterjet => edit_row(ui, "Kerf width", &l(t.diameter), "Kerf width", EDIT_HOVER, &mut edit),
        ToolKind::Wire => edit_row(ui, "Wire diameter", &l(t.diameter), "Wire diameter", EDIT_HOVER, &mut edit),
        _ => edit_row(ui, "Diameter", &l(t.diameter), "Diameter", EDIT_HOVER, &mut edit),
    }
    if kind == ToolKind::BallNose {
        // #263: a ball's corner is its ball, half the diameter: the
        // diameter is the field that edits it.
        edit_row(ui, "Corner radius", &l(t.diameter * 0.5), "Diameter", BALL_CORNER_HOVER, &mut edit);
    } else if reads_corner(kind) {
        edit_row(ui, "Corner radius", &l(t.corner_r), "Corner radius", EDIT_HOVER, &mut edit);
    }
    edit_row(ui, "Flute length", &l(t.flute_len), "Flute length", EDIT_HOVER, &mut edit);
    edit_row(ui, "Shank diameter", &l(t.shank_d), "Shank diameter", EDIT_HOVER, &mut edit);
    edit_row(ui, "Shank length", &l(t.shank_len), "Shank length", EDIT_HOVER, &mut edit);
    edit_row(ui, "Holder", &holder(state, u), super::tool_holder_picker::HOLDER, EDIT_HOVER, &mut edit);
    if !matches!(kind, ToolKind::Torch | ToolKind::Waterjet | ToolKind::Electrode | ToolKind::Wire) {
        row(ui, "Spindle rpm", &format!("{:.0}", t.rpm));
    }
    row(ui, "Feed", &format!("{} {}", units::len(t.feed, u, 1), u.feed_suffix()));
    if !t.material_group.is_empty() {
        row(ui, "Material group", &t.material_group);
    }
    row(ui, "Tool number", &t.number.to_string());
    edit
}

fn row(ui: &mut Ui, label: &str, value: &str) {
    prop_row(ui, label, |ui| ui.label(value));
}

/// #7414: a row with its Edit button; a click gives `field`, the label of
/// the Tool tab's row that edits the value. The value stands where the
/// other rows' values stand and elides in the room the button leaves (its
/// hover shows it whole); the button follows it at the row's right end.
/// Its accessible name is "Edit <label>", so each row's button has its own.
fn edit_row(ui: &mut Ui, label: &'static str, value: &str, field: &'static str, hover: &str, edit: &mut Option<&'static str>) {
    prop_row(ui, label, |ui| {
        let room = (ui.available_width() - EDIT_ROOM).max(0.0);
        ui.allocate_ui(egui::vec2(room, ui.available_height()), |ui| {
            ui.set_min_width(room);
            list_row_truncated(ui, value);
        });
        let r = small_button(ui, EDIT).on_hover_text(hover);
        if super::fields::named(r, &format!("{EDIT} {label}")).clicked() {
            *edit = Some(field);
        }
    });
}

/// The kinds that read a typed corner radius (the grid's rule).
fn reads_corner(kind: ToolKind) -> bool {
    !matches!(
        kind,
        ToolKind::Tap
            | ToolKind::Torch
            | ToolKind::Waterjet
            | ToolKind::Electrode
            | ToolKind::Wire
            | ToolKind::ThreadMill
            | ToolKind::ThreadMillSingle
            | ToolKind::TSlot
            | ToolKind::Keyseat
            | ToolKind::Lollipop
            | ToolKind::FormMill
    )
}

/// One line on the holder the collision checks read.
fn holder(state: &State, u: Unit) -> String {
    let l = |v: f64| units::len(v, u, 1);
    if let Some((entry, ..)) = state.editor_library_holder() {
        return format!("library holder {entry}");
    }
    match state.editor_tool_body() {
        Some(b) if b.machine_default => "the machine's default holder".to_owned(),
        Some(b) if b.spun.is_some() => "a drawn holder outline".to_owned(),
        Some(b) => format!("body {}", b.source),
        None => {
            let t = &state.tool_ui;
            format!("holder cylinder Ø{} × {} {}", l(t.holder_d), l(t.holder_len), u.suffix())
        }
    }
}
