//! The egui shell's pane layer, graduated from the spike's panels.rs -
//! every pane a faithful re-implementation of its imgui original (the
//! retired ribbon.rs/browser.rs): same strings, same command shapes, same
//! enabled rules. The strips are painted (super::painted) because that is
//! the law the spike proved; the property pages moved to `pages` with M-c,
//! leaving this module the keyboard layer and the two painted panes. Since
//! M-g the bundled Tabler glyphs ride both strips as egui textures
//! (super::icons), with the painted vector marks as their no-GPU twins -
//! the retired imgui icons module folded into this stack, not replaced.
//!
//! Layering holds (AGENTS.md): world access is `camcraft_app`'s public API
//! only, and every change goes through `state.pending` / the command
//! methods, never an ad-hoc field poke. The whole-pane law
//! (docs/spike-egui-go-no-go.md) forbids porting a pane by halves.
//!
//! Since M-f the surfaces here stopped forking their own command logic: the
//! ribbon cells, browser rows and keyboard shortcuts all fire through the
//! shared `crate::actions` layer - the same one the imgui ribbon/browser/menu
//! call - so each effect lives exactly once across both shells. `Cmd::Paths`
//! stays a direct field flip (view state, mirroring imgui ribbon.rs) and the
//! browser pushes its `Select` alongside `actions::target` (the tree law).

//!
//! #4393 split the ribbon and the status strip into `panes/` along the
//! domain seams (the 400-line law); this file keeps the keyboard layer and
//! re-exports the old names, so callers keep the `panes::` paths.

use egui::Ui;

use crate::state::State;

mod app_bar;
mod app_bar_controls;
mod app_bar_doc;
mod app_bar_row;
mod cmd;
mod gates;
mod key_owner;
mod menu_bar;
pub(in crate::egui_app) mod menu_rows;
mod mode_button;
mod mode_pref;
pub(crate) use mode_pref::row as machine_type_row;
mod op_field_search;
mod ribbon_fit;
mod ribbon_fold;
mod ribbon_ids;
mod ribbon_layout;
pub(in crate::egui_app) mod ribbon_menus;
mod ribbon_row;
mod ribbon_search;
mod ribbon_search_ui;
mod ribbon_strip;
mod row_plan;
mod run;
mod section_drop;
mod status_bar;
pub(crate) mod status_chips;
pub(super) mod table;
mod view_menus;

pub use app_bar::app_bar;
pub use menu_bar::menu_bar_h;
pub use ribbon_strip::{ribbon, ribbon_panel_h};
pub use status_bar::status;
#[cfg(test)]
pub(crate) use status_chips::texts as status_chip_texts;
pub(super) use cmd::Cmd;
#[cfg(test)]
pub(super) use op_field_search::FIELDS as OP_FIELDS;
#[cfg(test)]
pub(super) use ribbon_search::{hits as search_hits, run as search_run};
#[cfg(test)]
pub(super) use ribbon_fold::OPEN_NAME;
#[cfg(test)]
pub(super) use ribbon_search_ui::{SEARCH_NAME, take_key as take_search_key};
#[cfg(test)]
pub(super) use cmd::{GENERATE_NAME, label_of, ribbon_plan, text_of, tip_of};
#[cfg(test)]
pub(super) use app_bar::{FEEDBACK, FILE_MENU, HELP, HELP_URL, HIDE_DONATE, NAME};
#[cfg(test)]
pub(super) use app_bar_doc::{CLOSE_TAB, MORE_TABS, NEW_TAB, QUICK, document_name, tab_fill};
#[cfg(test)]
pub(super) use menu_bar::{menu_cmds, ribbon_cmds};
pub(super) use view_menus::RIBBON;
#[cfg(test)]
pub(super) use view_menus::dots;
pub(super) use table::TABLE;

pub(super) use run::run_cmd;
pub(super) use gates::{disabled_reason, enabled};
#[cfg(test)]
pub(super) use table::{Menu, id_of, menu_rows};
#[cfg(test)]
pub(super) use gates::{GateRoute, browser_refusal, follow_gate, gate_route, icon_of, toggled};
#[cfg(test)]
pub(super) use menu_rows::ABOUT;
#[cfg(test)]
pub(super) use ribbon_menus::{DROP_KEY, MenuKey};
#[cfg(test)]
pub(super) use ribbon_row::{GENERATE_MENU_NAME, GroupDrawn, KIT_HANDLES, RowDrawn, group_name};
#[cfg(test)]
pub(super) use section_drop::{drop_of, row_text};
#[cfg(test)]
pub(super) use run::toggle_pin;
#[cfg(test)]
pub(super) use row_plan::{RowFacts, left_groups, run_group};
#[cfg(test)]
pub(super) use key_owner::HOLDERS;
#[cfg(test)]
pub(super) use mode_button::MODE_NAME;
#[cfg(test)]
pub(super) use ribbon_layout::BUTTON_MIN_W;
#[cfg(test)]
pub(super) use ribbon_strip::{DRAWN_KEY, FITS_KEY, RIBBON_GAP_Y};

/// The operation kinds in panel order - the app's kind registry labels
/// (M5.0.2), one list for the whole surface. Shared with pages.rs: the
/// Type combo there and the ribbon tips here quote the same table.
pub(crate) const TYPES: [&str; camcraft_app::operation::KIND_COUNT] =
    camcraft_app::operation::ALL_LABELS;

// ---------------------------------------------------------------- shortcuts

/// The shell's keyboard layer: history keys always, destructive and file
/// keys only while no text field owns focus (imgui's io.WantTextInput
/// guard - a dialog must never spawn mid-type). The keys are declared once,
/// in the command table (#4484), and fire the menu bar's path, the same
/// `crate::actions` entry the ribbon uses. #8476: a window or prompt on top
/// holds the scene keys; the File menu's keys still fire (`key_owner`).
pub fn shortcuts(ui: &mut Ui, state: &mut State) {
    let typing = ui.memory(|m| m.focused().is_some());
    let held = ui.input(|i| key_owner::holds_scene_keys(i, state, typing));
    let fired: Vec<Cmd> = ui.input(|i| {
        table::TABLE
            .iter()
            .filter(|r| r.key.is_some_and(|k| k.fires(i, typing)))
            .filter(|r| !(held && key_owner::is_scene_key(r)))
            .map(|r| r.cmd)
            .collect()
    });
    for c in fired {
        run::run_cmd(c, state);
    }
}

// ------------------------------------------------------------------ browser

// #343: the browser tree moved to its own modules (the 400-line law) -
// rows in `browser_tree`, the pane and its click law in `browser_pane`,
// the operation menu in `tree_menu`. Re-exported so callers keep the path.
pub(crate) use super::browser_tree::kind_name;
#[cfg(test)]
pub(crate) use super::browser_tree::{Leaf, browser_rows, model_row_marks};
pub use super::browser_pane::browser;
