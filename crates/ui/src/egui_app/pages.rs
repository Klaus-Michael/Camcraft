//! M-c: the property pages, graduated from the spike (S3) verbatim - the
//! dispatcher on the shell's ui target plus the five 2D operation pages, the
//! height law, and the setup pages (stock / work offsets / tool / model).
//!
//! These pages graduated from the spike verbatim; the imgui panels they
//! mirrored (operations.rs/setup.rs, plus the property-page code in
//! app.rs) retired at M-g, so the law they shared now lives in
//! `crate::operations` (height wording, retypes, warning folds - called
//! through, never restated) and here. Same fields, same notes and echoes,
//! same command shapes - every change rides `state.pending` /
//! the command methods, never an ad-hoc field poke (AGENTS.md, "Everything
//! Is a Command"). The M-c pages arrived as one scroll (parity first); the
//! named post-M-g carry-over landed here: the operation page is now the
//! specced named sections (SECTIONS - geometry, heights, passes, leads and
//! links, feeds) as a tab bar (`op_tabs`), each field keeping its
//! within-section order, the open tab transient pane state that queues
//! nothing (M9.1 B stacked them into one pane; user feedback brought the
//! tabs back). Two
//! deliberate translations, both from the go/no-go
//! report (S4):
//!
//! * `InputDouble` becomes `DragValue` (divergence D5): egui has no
//!   InputDouble, and DragValue edits + commits with no custom state -
//!   click to type, drag to step. The typed-entry and drag paths hit the
//!   same field the imgui widget did; `tests.rs` proves both.
//! * The warning wall renders through `crate::operations::fold_warnings`
//!   (the M1.5.4 display law, reused, not restated).
//!
//! One string-level fix rides here: imgui's `##id` anchors ("Apply##stk")
//! showed only their head, but egui 0.36 has no `##` convention - it would
//! paint the anchor literally. Every such label is now plain ("Apply"),
//! which is what imgui displayed and therefore what parity means; egui's
//! auto-ids are unique per allocation, so the anchors were never needed.
//! (The spike's page code carried them; this step's column-model fix for
//! the browser was the same class of graduation-time repair.)
//!
//! Since the user's 2026-11-06 review the operation dialog lives in its
//! own modules on the `layout` property grid: `op_page` (header, status
//! banner, tabs, action bar), `geo_page`, `params_page` and its
//! kind-family pages, `heights_page`, `lead_page` / `approach_page`, and
//! the shared widgets in `fields` (re-exported below for the setup pages).
//!
//! The kind is not a page field (M9.1): the operation page has no Type
//! combo - the button that made the operation decided what it is, and the
//! browser row's right-click is the only retype verb. Every surface that
//! retypes (the quick-adds, the menu's command) rides `crate::operations`'
//! one law, so they cannot disagree about what a retype preserves.
//!
//! Provenance: our own port, specced from imgui operations.rs/setup.rs
//! (our code) and the egui vendored sources; no HSMWorks material involved.

use egui::{Id, ScrollArea, Ui};

use camcraft_app::commands::from_euler_degrees;
use camcraft_app::geometry::{quat_from_axis_angle, quat_mul, quat_to_euler};
use camcraft_app::model;
use camcraft_app::operation::SrcRef;
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::units;

use crate::actions;
use crate::state::{CommandKind, ErrorScope, ModelUi, State, UiTarget};

use super::layout::hint;
use super::theme::Tokens;

#[path = "page_id.rs"]
pub(in crate::egui_app) mod page_id;

// The value widgets graduated to `fields` with the property grid (user
// review 2026-11-06); the setup pages below and the sibling modules keep
// reading them through this path.
pub(crate) use super::fields::{captioned, field, num, num_plain};

// --------------------------------------------------------------- properties

/// The dock's properties pane: dispatch on the shell's ui target, exactly
/// like operations.rs's contents() dispatcher. The operation page owns
/// its scroll (its action bar stays fixed under it); every other page
/// scrolls whole.
/// The Setups page's pick rows mark themselves drawn; the shell's
/// per-frame sweep (#664, #667) disarms the rest after the dock.
pub fn properties(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    // The number fields of the page belong to the thing it edits (#8935).
    let (page, label) = (page_id::of(state), page_id::label(state));
    super::fields::owner::owned(ui, &page, &label, |ui| properties_inner(ui, state, pal));
}

fn properties_inner(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    // The pane's own room, before the page draws: a page that widens its
    // content must not widen what AccessKit reports as the pane (#5962).
    let room = ui.available_rect_before_wrap();
    let ppp = ui.ctx().pixels_per_point();
    let resp = ui
        .scope(|ui| {
            super::layout::field_ring::begin(ui);
            properties_body(ui, state, pal);
            super::layout::field_ring::finish(ui);
        })
        .response;
    resp.ctx.accesskit_node_builder(resp.id, |b| {
        b.set_role(egui::accesskit::Role::Pane);
        b.set_label("Properties");
        b.set_bounds(egui::accesskit::Rect {
            x0: f64::from(room.min.x * ppp),
            y0: f64::from(room.min.y * ppp),
            x1: f64::from(room.max.x * ppp),
            y1: f64::from(room.max.y * ppp),
        });
    });
}

fn properties_body(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    let t = state.pane_target();
    // Only an open Boundary group draws its viewport marks (M11.5 UX):
    // any other page this frame hides them and stops the collecting.
    state.boundary_view.shown = false;
    if !matches!(t, UiTarget::Operation(_)) {
        state.boundary_pick = None;
    }
    if let UiTarget::Operation(n) = &t {
        super::op_page::operation_page(ui, state, n.as_str(), pal);
        return;
    }
    if let UiTarget::Tool(n) = &t {
        super::tool_settings::page(ui, state, n);
        return;
    }
    let is_wcs = matches!(t, UiTarget::Wcs);
    let is_stock = matches!(t, UiTarget::Stock);
    let mut stock = None;
    let has_close = matches!(&t, UiTarget::Stock | UiTarget::Wcs | UiTarget::Model(_) | UiTarget::ModelGroup(_) | UiTarget::SetupNode(..));
    // The Close row (the WCS page's footer) stays fixed under the scroll:
    // its measured height is kept free (UX review 4 Dec, finding 1).
    let band = if has_close { super::layout::band_reserve(ui, "properties_close", 40.0) } else { 0.0 };
    let content_height = (ui.available_height() - band).max(80.0);
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(content_height)
        .show(ui, |ui| {
            // #3390: keep the gap that the scroll bar needs on the right.
            super::layout::keep_scroll_gutter(ui, 120.0);
            match t {
            UiTarget::None => super::op_page::no_operation_page(ui, state),
            UiTarget::Operation(_) | UiTarget::Tool(_) => {}
            UiTarget::Stock => {
                state.sync_setup_ui();
                ui.heading("Stock");
                ui.separator();
                stock = super::stock_page::stock_page(ui, state);
                setup_error(ui, state);
            }
            UiTarget::Wcs => {
                state.sync_setup_ui();
                // #342: one WCS per setup; the word is its post label.
                let active = camcraft_app::setup::active(&state.world);
                ui.heading(camcraft_app::setup::wcs_label(&state.world, active.as_deref()));
                // #870: where the origin is, in words, before any field.
                super::wcs_footer::origin_line(ui, state);
                ui.separator();
                super::wcs_page::wcs_page(ui, state);
                // #343: the WCS node's dialog names its post word too.
                // #1648: the Work offset (G54-G59) control lives here, not on the Setup page.
                if let Some(name) = active.as_deref() {
                    // #1926: the feature picks that set the origin and axes
                    // sit next to the work offset (both moved off the Setup page).
                    super::layout::group(ui, super::wcs_pick_row::GROUP, None, |ui| {
                        super::wcs_pick_row::row(ui, state, name); // #701
                    });
                }
                super::layout::group(ui, &super::wcs_page::offset_group_title(&state.world, active.as_deref()), None, |ui| {
                    super::setup_wcs_pick::picker(ui, state, active.as_deref());
                });
                setup_error(ui, state);
            }
            UiTarget::Model(n) => {
                state.sync_setup_ui();
                pages_model::model_page(ui, state, n);
                setup_error(ui, state);
            }
            UiTarget::ModelGroup(key) => {
                super::model_group_page::page(ui, state, key, pal);
                setup_error(ui, state);
            }
            // #343: a setup's own node pages.
            UiTarget::SetupNode(name, page) => {
                state.sync_setup_ui();
                super::setup_pages::page(ui, state, &name, page);
                setup_error(ui, state);
            }
            UiTarget::Setups => {
                state.sync_setup_ui();
                ui.heading("Setups");
                ui.separator();
                pages_setups::setups_page(ui, state);
                setup_error(ui, state);
            }
            }
        });
    if has_close {
        let top = ui.cursor().min.y;
        ui.separator();
        // #870, #8276: the WCS and Stock footers carry Apply / Set origin beside Close.
        let close = if is_wcs {
            super::wcs_footer::footer(ui, state)
        } else if is_stock {
            super::stock_page::footer::footer(ui, state, stock.as_ref())
        } else {
            ui.button("Close").clicked()
        };
        super::layout::note_band(ui, "properties_close", ui.min_rect().bottom() - top + ui.spacing().item_spacing.y);
        if close {
            state.close_property_editor();
        }
    }
}

fn setup_error(ui: &mut Ui, state: &State) {
    if let Some(msg) = state.error_for(ErrorScope::Setup).map(str::to_owned) {
        super::error_text::error_text(ui, super::colorvision::text_inks(ui, &state.session_prefs).error, &msg);
    }
}

// #2501: the post section, the setups page and the model page live in
// their own files at the 400-line law; the names other modules read
// through `pages` are re-exported here.
#[path = "pages_post.rs"]
mod pages_post;
pub(super) use pages_post::post_section;
#[path = "pages_setups.rs"]
mod pages_setups;
pub(super) use pages_setups::sheet_footer;
#[path = "pages_model.rs"]
mod pages_model;

// The WCS page lives in `wcs_page` (#739 split it out at the 400-line law).

pub(super) use super::fixtures_page::fixtures_section;

// ----------------------------------------------------------------- tool shape window

/// #2397: the tool shape editor - its own modal window for the body, the
/// profile and the holder. The old combined tool editor is gone; every
/// door that opened it opens this. #3930: the holder pick and the tool's
/// settings are the tool library window's; Properties shows a summary.
/// #7413: `clear` is the Issues card, or its pill when the card is folded:
/// the window opens above it, so the card its refusal word points to stays
/// in sight.
pub(crate) fn tool_shape_editor_window(ctx: &egui::Context, state: &mut State, clear: Option<egui::Rect>) {
    let Some(_subject) = state.tool_shape_editor.clone() else {
        return;
    };
    state.sync_tool_ui();
    let exists = state.tool_ui.exists;
    let title = if exists {
        format!("Tool shape: {}", state.tool_ui.name)
    } else {
        "Tool shape".to_owned()
    };
    let unit = state.units();
    let err = state.error_for(ErrorScope::Tool).map(str::to_owned);
    // The kit window: its title row closes it; the shape scrolls inside the
    // window's body, and a refusal stands above the shape (#2397, #5958).
    // #7413: the user can resize it, and it opens wide enough for the
    // controls beside the whole points table and side view.
    let closed = super::kit_window::resizable_editor(
        ctx,
        Id::unique("tool-shape-editor"),
        ("settings", &title),
        super::tool_profile_page::WINDOW,
        clear,
        |ui| {
            // A refusal stands above the shape, never below the fold.
            // #6300: the word only; the reason is a row of the Issues card.
            if err.is_some() {
                super::issues_card::tool_library_reasons::refusal_word(ui, state);
            }
            let (id, name) = (page_id::named(state, &state.tool_ui.name), state.tool_ui.name.clone());
            super::fields::owner::owned(ui, &id, &name, |ui| super::tool_profile_page::editor(ui, state, exists, unit));
        },
    );
    if closed {
        state.close_tool_shape_editor();
    }
}

#[cfg(test)]
#[path = "tap_hand_tests.rs"]
mod tap_hand_tests;

#[cfg(test)]
mod turn_tests {
    //! The page tests that stayed with pages.rs; the WCS turn tests moved
    //! with `turn_wcs` to `wcs_page_tests` (#739).

    use camcraft_app::tools;
    use super::*;

    /// #2397: opening the shape editor is pure view state - the named path
    /// re-fetches the draft from the world (every field starts at the
    /// document's numbers, the law that lets the live preview be honest);
    /// the new-tool door starts a real draft in Properties, numbered past
    /// what's taken. Neither queues a command.
    #[test]
    fn open_tool_shape_editor_syncs_the_draft_from_the_world() {
        let mut state = State::new();
        let (name, tool) = tools::catalog()
            .into_iter()
            .find(|(n, _)| *n == "EM-0600-4FL")
            .expect("test fixture: the catalog has it");
        state.pending.push_back(CommandKind::AddTool {
            name: name.to_owned(),
            tool: tool.clone(),
        });
        state.drain_actions();
        actions::open_tool_shape_editor(&mut state, name);
        assert_eq!(state.tool_shape_editor.as_deref(), Some(name));
        assert!(state.pending.is_empty(), "opening an editor queues nothing");
        assert!(state.tool_ui.exists);
        assert_eq!(state.tool_ui.name, name);
        assert_eq!(state.tool_ui.diameter, tool.diameter);
        assert_eq!(state.tool_ui.shank_d, tool.shank_d);
        assert_eq!(state.tool_ui.holder_len, tool.holder_len);
        // The new-tool door: "Tool2" - numbered past the one tool the
        // document now holds, with the starter's plausible numbers, on the
        // empty Tool target that Properties reads as the draft.
        actions::begin_new_tool(&mut state);
        assert_eq!(state.ui_target, UiTarget::Tool(String::new()));
        assert!(state.new_tool_form);
        assert_eq!(state.tool_ui.name, "Tool2");
        assert!(!state.tool_ui.exists);
        assert!(state.pending.is_empty());
        // A retarget ends the draft.
        actions::target(&mut state, UiTarget::Stock);
        assert!(!state.new_tool_form);
    }
}
