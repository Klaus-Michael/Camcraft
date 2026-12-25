//! #3893 (U2 of #3663): the Tool tab of the tool library window's editor -
//! the type, the geometry and the rows that the tool's kind reads. It
//! calls the same row pieces as Properties (`tool_settings_grid`), so a
//! new kind row lands in one place. #3895 (U4): the holder, the gauge
//! length and the stick-out follow the rows (`assembly_group`), and
//! #3930 its folded Body section (the stand-in holder, the body). The
//! cutting rows are on the Recipes tab (#3896, U5: `recipes_tab`).
//! #4336 (U10): the tab reads as the #3663 mock-up - Name, Type and Tool
//! number; a CUTTER group (diameter, flute length, corner radius, flutes,
//! helix angle, tool material, centre cutting, then the kind's own rows);
//! a SHANK group; then the assembly group. Each value is a draft field
//! with its unit as a suffix (the form seam); the footer's Apply lands
//! them through `ChangeTool` (and `SetToolNumber`), one undo step.
//! #4370: the Name row is a text field; Apply renames the tool
//! (`RenameTool`) and each operation that uses it.
//! Provenance: our own tab over the tool draft; no HSMWorks material
//! involved.

use crate::egui_app::layout::button;
use egui::{RichText, Ui};

use super::super::layout::{hint, text_row};
use super::super::tool_settings_grid as grid;
use crate::state::State;

/// The group headings (small capitals over a hairline, #4245).
pub(crate) const CUTTER: &str = "CUTTER";
pub(crate) const SHANK: &str = "SHANK";
/// The name row's label.
pub(crate) const NAME: &str = "Name";
/// #4370: what a new name does (Apply lands it as one `RenameTool`).
pub(crate) const NAME_HINT: &str =
    "the tool's name; Apply renames the tool, and each operation that uses it follows the new name";

/// The rows, then "Edit tool shape". Returns whether that button was
/// clicked; the caller opens the shape window after the window's draft is
/// put back (`State::with_library_draft`).
pub(super) fn draw(ui: &mut Ui, state: &mut State) -> bool {
    name_row(ui, state);
    grid::type_row(ui, state);
    grid::number_row(ui, state);
    section(ui, CUTTER, "the diameter, the flute length and the corner radius shape the cut; the flute count and the tool material feed the recipes");
    super::help::show(ui, super::help::CUTTER_HELP);
    cutter(ui, state);
    section(ui, SHANK, "the shank is the part that the holder clamps");
    super::help::show(ui, super::help::SHANK_HELP);
    grid::shank_rows(ui, state);
    super::assembly_group::draw(ui, state);
    ui.add_space(6.0);
    button(ui, "Edit tool shape")
        .on_hover_text("open the drawn holder profile, the cutter and the body in their own window")
        .clicked()
}

/// #4370: the Name row is a text field. The typed name is a draft of
/// the window (`State::set_library_name_text`); the footer's Apply lands
/// it with the other draft fields.
fn name_row(ui: &mut Ui, state: &mut State) {
    let name = state.tool_ui.name.clone();
    let mut text = state.library_name_text(&name);
    if text_row(ui, NAME, &mut text, "tool_library_name", 220.0).changed() {
        state.set_library_name_text(&name, text);
    }
    hint(ui, NAME_HINT);
}

/// The cutter's rows in the mock-up's order, then the rows that only the
/// tool's kind reads (point angle, pitch, hand, ...).
fn cutter(ui: &mut Ui, state: &mut State) {
    grid::diameter_row(ui, state);
    grid::flute_row(ui, state);
    grid::corner_row(ui, state);
    if super::recipes_fill::rotating(state.tool_ui.tool_kind()) {
        let u = state.units();
        // #6889: the stated machine limits (and the tool's chip load limit, #6137) the held edit is judged by.
        let lim = super::recipes_held::limits_of(&state.world, &state.tool_ui);
        super::recipes_tab::flutes_row(ui, &mut state.tool_ui, u, lim);
        super::super::tool_catalog_rows::helix_row(ui, &mut state.tool_ui);
        super::recipes_tab::tool_material_row(ui, &mut state.tool_ui);
    }
    grid::centre_cutting_row(ui, state);
    grid::kind_specific(ui, state);
}

/// A group heading: small capitals in the dimmed ink over a hairline.
fn section(ui: &mut Ui, title: &str, detail: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(title).small().weak()).on_hover_text(detail);
    ui.separator();
}
