//! The post page's program number and comment rows (#258): what every
//! post writes as the program's identity (the O-word, or the program
//! name on Heidenhain and SINUMERIK). Each field edits a draft held in
//! egui's memory (immediate-mode, not undoable) and commits on Enter or
//! focus loss by queueing `SetProgramNumber` / `SetProgramComment` -
//! only when the typed value differs from the document's. Escape drops
//! the typed text (#8224).
//! Provenance: our own panel (issue #258).

use camcraft_app::posting;
use egui::Ui;
use solidcraft_ui_kit::{row, row_height, text_field_reserving};

use crate::state::{CommandKind, State};

/// The shown text of the document's program number: blank for none.
#[must_use]
pub(crate) fn number_text(number: Option<u32>) -> String {
    number.map(|n| n.to_string()).unwrap_or_default()
}

/// #7049: the Klartext name of each file of a split export, `203 (Top), 204 (Back)`; else the one name.
/// The map is used whenever it states a name: file k of a mixed job is program k (`204 (Setup2)`).
/// When the map refuses (a split past 9999), the row says so and shows no stale number.
fn shown_program_names(state: &State, info: &camcraft_app::schema::ProgramInfo) -> Option<String> {
    match posting::posted_program_names(&state.world) {
        Ok(map) if !map.is_empty() => {
            let each = map.iter().map(|(setups, name)| format!("{name} ({setups})"));
            Some(each.collect::<Vec<_>>().join(", "))
        }
        Err(_) => Some("refused".to_owned()),
        Ok(_) => {
            let post = posting::post_of(&state.world);
            posting::posted_program_name(&post, info, 1).ok().flatten()
        }
    }
}

/// The two rows, under the post's Output choice.
pub(super) fn program_rows(ui: &mut Ui, state: &mut State) {
    let info = posting::program_info(&state.world);
    let shown_number = number_text(info.number);
    let shown_comment = info.comment.clone().unwrap_or_default();
    row(ui, "Program number", |ui| {
        if let Some(text) = field(ui, "program_number", &shown_number, 60.0, "1", "O0001 when blank (1 to 9999)") {
            state.pending.push_back(CommandKind::SetProgramNumber(text));
        }
    });
    if let Some(name) = shown_program_names(state, &info) {
        row(ui, "Program name on control", |ui| {
            ui.label(egui::RichText::new(name).monospace())
                .on_hover_text("what the post writes after BEGIN PGM and END PGM: the program number, or CAMCRAFT when blank. \
                                Not the file name and not the comment. With one file per setup or per operation: \
                                the first program; later ones count up (CAMCRAFT2, CAMCRAFT3 when blank)");
        });
    }
    row(ui, "Program comment", |ui| {
        let hover = "the program's comment - the program name on Heidenhain ISO and SINUMERIK, but not on Heidenhain Klartext; \
                     the machine's name when blank. At most 40 characters, no ( ) % ; *";
        if let Some(text) = field(ui, "program_comment", &shown_comment, 180.0, "machine name", hover) {
            state.pending.push_back(CommandKind::SetProgramComment(text));
        }
    });
}

/// One draft field, named by its row's `label` (#1119): `Some(typed)` when a commit (Enter or focus loss)
/// changed the value, else `None`. Unfocused, the field shows the
/// document's value, so an undo is seen at once.
fn field(ui: &mut Ui, salt: &str, shown: &str, width: f32, hint: &str, hover: &str) -> Option<String> {
    let id = ui.scope_id().with(salt);
    let mut draft: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| shown.to_owned());
    let size = egui::vec2(width.min(ui.available_width()), row_height());
    let resp = ui.allocate_ui(size, |ui| text_field_reserving(ui, &mut draft, hint, 0.0).1)
        .inner.on_hover_text(hover);
    if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, draft));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    // #8224: Escape takes the focus away too; it drops the typed text.
    let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
    (resp.lost_focus() && !escaped && draft.trim() != shown).then_some(draft)
}
