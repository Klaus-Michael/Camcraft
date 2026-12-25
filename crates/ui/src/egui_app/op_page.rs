//! The operation page's frame (reorganised on the user's 2026-11-06
//! review: "interface is hard to read, badly organised"): a compact
//! label | control header for Tool, Source and Setup; ONE coloured status
//! banner that expands to the warning list on click; the section tab bar;
//! the open tab's content in its own scroll; and a fixed action bar at
//! the bottom, outside the scroll - Generate primary, Apply, Clear
//! toolpath and Close secondary, Delete operation apart and marked destructive.
//! Every change still rides `state.pending` / the command methods; tab
//! and banner state are view state, never commands.
//!
//! Provenance: our own port of the M-c operation page (no vendor
//! material, strings or layouts consulted).

use egui::{RichText, ScrollArea, Ui};

use camcraft_app::model;
use camcraft_app::schema::Operation;
use crate::operation_state::{OperationState, Word};

use crate::operations::{fold_warnings, unresolved_note};
use crate::start_exit_pick::{self, StartExitAct, act_id, armed_id};
use crate::state::{CommandKind, State};

use super::colorvision::text_inks;
mod actions;
mod band;
mod groups;
mod header;
mod menu;
mod plan_b;
mod summary;
#[cfg(test)]
pub(crate) use band::{Band, band as band_of};
#[cfg(test)]
pub(crate) use groups::GROUPS;
#[cfg(test)]
pub(crate) use menu::MENU_NAME;
#[cfg(test)]
pub(crate) use plan_b::{GONE, feeds_warn};
#[cfg(test)]
pub(crate) use summary::summary as group_summary;
use super::layout::{button, group, list_row, small_button, status_banner_located};
use super::op_tabs::{SEC_FEEDS, SEC_GEO, SEC_LEADS, SEC_MACHINE, SEC_PASSES};
use super::theme::Tokens;

/// The hover text of a refusal line that names its spot (#261 part 2);
/// the structural test finds the link by it.
pub(crate) const REFUSAL_LINK_HINT: &str = "show where the operation was refused in the viewport";

/// The label of the primary verb and of the rename editor's commit, shared
/// by both page forms (the guides name them).
const GENERATE: &str = "Generate";
const APPLY_NAME: &str = "Apply name";

/// Room the action bar (and the line above it) keeps under the scroll on
/// the first frame; then the bar's measured height (`layout::band_reserve`).
const BAR_RESERVE: f32 = 112.0;
/// The key of the action bar's measured height.
const BAND: &str = "op_page";

/// The empty state of the properties pane when nothing is targeted and
/// nothing is selected (M9.1): the kind comes from the button you
/// pressed, so this page points at the doors that press it.
pub(super) fn no_operation_page(ui: &mut Ui, state: &mut State) {
    ui.add_space(8.0);
    ui.heading("No operation selected");
    ui.add_space(4.0);
    list_row(ui, "Select an operation in the browser to edit its parameters, or create a new one.");
    ui.add_space(10.0);
    super::first_steps::guide(ui, state);
    ui.add_space(4.0);
    list_row(ui, "Create an operation from the ribbon (2D, 3D, Drill, or Multi-axis).");
    list_row(ui, "Pick geometry, adjust parameters, then Generate and Simulate.");
    ui.add_space(8.0);
    ui.small("Tip: keep the Browser and Properties panes open while you work.");
}

pub(super) fn operation_page(ui: &mut Ui, state: &mut State, name: &str, pal: &Tokens) {
    state.sync_ops_ui();
    super::issues_card::refusal_field::pump(ui.ctx(), state, name); // #6442: a Show field click
    // #7202: this page answers an open field search; a field that never
    // took the focus is named.
    if let Some(field) = super::layout::field_find::on_page(ui.ctx(), name) {
        *state.status = format!("Field search: {field} did not take the focus");
    }
    let target = name.to_owned();
    let live: Option<Operation> = model::find_by_name(&state.world, &target)
        .as_ref()
        .filter(|e| model::is_operation(&state.world, e))
        .and_then(|e| model::operation_of(&state.world, e));
    let label = model::find_by_name(&state.world, &target)
        .map(|e| model::operation_label(&state.world, &target, &e))
        .unwrap_or_else(|| target.clone());
    let exists = live.is_some();
    // The heights' context is the operation's declared setup, never the
    // active cursor: what the page echoes is what that operation's
    // generate will see.
    let live_setup = live.as_ref().and_then(|o| o.setup.clone());
    // #5502: the Contour pilot draws the plan-B page (fold groups).
    if crate::op_groups::plan_b(state.op_ui.params.kind()) {
        plan_b::page(ui, state, &target, &label, live.as_ref(), live_setup.as_deref(), pal);
        return;
    }
    // Everything but the action bar scrolls; the scroll's own viewport is
    // also what bounds the page's width (the dock body may scroll
    // sideways), so the bar takes the same width under it.
    let max_h = (ui.available_height() - super::layout::band_reserve(ui, BAND, BAR_RESERVE)).max(80.0);
    let out = ScrollArea::vertical().id_salt("op_page_scroll").max_height(max_h).auto_shrink([false, false]).show(ui, |ui| {
        // egui draws the vertical scrollbar over the viewport's right
        // edge. A control flush right in the control column - the box of
        // a check_row is 18 px - then sits under the bar and the bar
        // takes clicks meant for it. Stop the content short of that zone.
        super::layout::keep_scroll_gutter(ui, 120.0);
        ui.horizontal(|ui| {
            ui.heading(format!("Operation: {label}"));
            if exists && small_button(ui, "Rename").clicked() {
                state.rename_draft = Some((target.clone(), label.clone()));
            }
        });
        if let Some(op) = &live {
            list_row(ui, format!("Type: {}", op.params.kind()));
        }
        menu::rename_editor(ui, state, &target);
        crate::frame_cost::time("ui/properties.op.header", || header::header_rows(ui, state, &target, live.as_ref(), exists));
        super::engrave_text::text_group(ui, state, &target, live.as_ref());
        if exists {
            crate::frame_cost::time("ui/properties.op.status", || status(ui, state, &target));
            needs_review_banner(ui, state, &target);
        }
        ui.separator();
        // The named sections (M1.4's tabs): a kind shows only the sections
        // it has fields for. The open tab is transient pane state
        // (`State::op_tab`), never a command, never saved.
        let kind = state.op_ui.params.kind();
        let tab = super::op_tabs::tab_bar(ui, kind, &mut state.op_tab);
        if start_exit_pick::pick_tab(&state.op_ui.params) != Some(tab) {
            start_exit_pick::disarm(state);
        }
        if tab == SEC_GEO
            && let Some(note) = live
                .as_ref()
                .and_then(|op| crate::height_memo::pocket_fit::advice(&state.world, &target, op))
        {
            super::layout::consequence_wide(ui, &note);
        }
        if let Some(role) = state.op_ui.start_exit_pick.filter(|_| start_exit_pick::collecting(state)) {
            list_row(ui, 
                RichText::new(format!("Picking {} - click on the part or stock in the viewport", role.label()))
                    .strong(),
            );
        } else {
            super::geo_page::pick_mode_line(ui, state);
        }
        if tab == SEC_GEO {
            crate::frame_cost::time("ui/properties.op.picks", || super::geo_page::pick_block(ui, state, &target, live_setup.as_deref(), pal));
        }
        // The single-concept tabs ride one titled group; Heights draws
        // one group per height and Lead in / Lead out its own groups.
        let title = match tab {
            SEC_PASSES => Some("Cutting passes"),
            SEC_FEEDS => Some("Feed rates"),
            SEC_MACHINE => Some("Bar feeder"),
            _ => None,
        };
        ui.ctx().data_mut(|d| {
            d.insert_temp(armed_id(), state.op_ui.start_exit_pick);
            d.insert_temp(act_id(), None::<StartExitAct>);
        });
        let fields = crate::frame_cost::span("ui/properties.op.fields");
        match title {
            Some(t) => {
                group(ui, t, None, |ui| super::params_page::params_fields(ui, state, tab));
            }
            None => super::params_page::params_fields(ui, state, tab),
        }
        drop(fields);
        // #3324: a kind that does not take a start or exit pick says so
        // by name, on the tab where the contour's rows sit (else Geometry).
        let picks_tab = if super::op_tabs::has_section(kind, SEC_LEADS) { SEC_LEADS } else { SEC_GEO };
        if tab == picks_tab {
            let u = state.units();
            // #3333: the sinker kinds type their start and exit points here.
            super::sinker_pick_rows::sinker_pick_groups(ui, u, &mut state.op_ui.params);
            // #3328: the hole kinds type their first and last hole here.
            super::start_exit_rows::hole_order_groups(ui, u, &mut state.op_ui.params);
            // #3325: the closed-loop kinds type the loop cut first and last.
            super::start_exit_rows::closed_loop_groups(ui, u, &mut state.op_ui.params);
            super::offset_pick_rows::offset_groups(ui, u, &mut state.op_ui.params);
            super::offset_pick_rows::circular_groups(ui, u, &mut state.op_ui.params);
            super::start_exit_rows::not_taken_groups(ui, kind);
            // #3331: a turning kind's picks, typed in the lathe (Z, X) plane.
            super::turning_start_exit_rows::meridian_groups(ui, state.units(), &mut state.op_ui.params);
        }
        // #4674: the Pick buttons of the Face and the hole groups sit in
        // the groups above, so the act is read after them.
        if let Some(act) = ui.ctx().data(|d| d.get_temp::<Option<StartExitAct>>(act_id())).flatten() {
            match act {
                StartExitAct::Toggle(role) => start_exit_pick::toggle(state, role),
                StartExitAct::ClearIf(role) => {
                    if state.op_ui.start_exit_pick == Some(role) {
                        start_exit_pick::disarm(state);
                    }
                }
            }
            ui.ctx().request_repaint();
        }
        if tab == SEC_FEEDS {
            // M13.2: material, edge, flutes and the suggestion.
            super::feeds_page::cutting_group(ui, state, &target);
        }
        if tab == SEC_GEO {
            // The Boundary group (M11.5): how far the area reaches, under
            // the picks that say where it is.
            crate::frame_cost::time("ui/properties.op.boundary", || super::boundary::boundary_group(ui, state));
        }
        if let Some(note) = crate::frame_cost::time("ui/properties.op.unresolved", || {
            unresolved_note(&state.world, live_setup.as_deref(), Some(&state.op_ui.src()), &state.op_ui.params)
        }) {
            ui.colored_label(text_inks(ui, &state.session_prefs).warn, note);
        }
    });
    ui.set_max_width((out.inner_rect.width() - 12.0).max(120.0));
    let top = ui.cursor().min.y;
    crate::frame_cost::time("ui/properties.op.actions", || actions::actions(ui, state, &target, live.as_ref(), exists, actions::Verbs::Legacy));
    super::layout::note_band(ui, BAND, ui.min_rect().bottom() - top + ui.spacing().item_spacing.y);
}

/// The status banner's line and details, from the world (pure; the
/// tests read it). M10.1 C: the tool law's verdict outranks the stamp.
pub(super) fn status_text(state: &State, target: &str) -> (String, super::layout::Tone, Vec<String>) {
    use super::layout::Tone;
    let ent = model::find_by_name(&state.world, target);
    let warnings = ent
        .as_ref()
        .map(|e| camcraft_app::operation::first_traverse_entity_warnings_cached(&state.world, e))
        .unwrap_or_default();
    let notes: Vec<String> = ent
        .as_ref()
        // #2201: read in place - a clone of the whole path each frame.
        .and_then(|e| model::with_toolpath(&state.world, e, |tp| tp.path.notes.clone()))
        .unwrap_or_default();
    // #5488: the one operation state; the count and the word are shared
    // with the pills, the Browser row and the status line.
    let os = ent.as_ref().map(|e| OperationState::read(state, e));
    let moves = os.as_ref().map_or(0, |o| o.moves);
    let mut details: Vec<String> = fold_warnings(&warnings);
    details.extend(super::approach_page::entry_status_lines(&notes));
    // #339 slice 4: who the fixture warnings strike, or that no single
    // fixture reproduces them - said, never guessed.
    details.extend(state.struck_lines(target));
    let tail = os
        .as_ref()
        .map(OperationState::warning_count_text)
        .filter(|t| !t.is_empty())
        .map_or_else(String::new, |t| format!(" \u{b7} {t}"));
    let (line, tone) = match os.as_ref().map(|o| (o.word, o.blocked.clone())) {
        // #6006: the reason is in the Issues card, once.
        Some((Word::Blocked, _)) => (format!("Blocked \u{b7} see Issues \u{b7} {moves} moves cached"), Tone::Error),
        None | Some((Word::Never, _)) => ("Status: never generated".to_owned(), Tone::Quiet),
        // #4480: the reason, and that an old path is kept but not current.
        Some((Word::Failed, _)) => {
            // #5887: the reason is in the Issues card, once.
            let kept = if moves > 0 { format!(" \u{b7} {moves} moves from an earlier run, not current") } else { String::new() };
            (format!("Failed \u{b7} see Issues{kept}"), Tone::Error)
        }
        Some((Word::PostRefused, _)) => (format!("Post refused \u{b7} {moves} moves{tail}"), Tone::Error),
        Some((Word::Incomplete, _)) => {
            let line = os.as_ref().and_then(OperationState::incomplete_line).unwrap_or_default();
            (format!("{line} \u{b7} {moves} moves{tail}"), Tone::Warn)
        }
        Some((Word::Review, _)) => (format!("Review \u{b7} {moves} moves{tail}"), Tone::Warn),
        Some((Word::UpToDate, _)) => (format!("OK \u{b7} {moves} moves{tail}"), Tone::Ok),
        Some((Word::Stale, _)) => {
            // #6185: the facts and the reason are in the Issues card, once.
            ("Stale".to_owned(), Tone::Warn)
        }
    };
    // #4444: a generation in work says so first; the cached state follows.
    let line = match state.generation_word(target) { Some(b) => format!("{b} \u{b7} {line}"), None => line };
    (line, tone, details)
}

fn status(ui: &mut Ui, state: &mut State, target: &str) {
    let (line, tone, details) = status_text(state, target);
    // #261: a warning line that names a move frames it on click (the
    // fold lines lead `details`, aligned with `warning_focus`).
    let focus: Vec<Option<[f64; 3]>> = model::find_by_name(&state.world, target)
        .and_then(|e| model::with_toolpath(&state.world, &e, crate::path_lines::warning_focus))
        .unwrap_or_default();
    let links: Vec<bool> = focus.iter().map(Option::is_some).collect();
    if let Some(p) = status_banner_located(ui, "op_status", &line, tone, &details, &links)
        .and_then(|i| focus.get(i).copied().flatten())
    {
        // View state, like every camera move: no command (AGENTS.md).
        crate::actions::frame_at(state, p);
    }
}

/// Migration warning banner for un-carriable parameters dropped on open (#1517).
pub(super) fn needs_review_banner(ui: &mut Ui, state: &mut State, target: &str) {
    let notes = model::find_by_name(&state.world, target)
        .map(|e| camcraft_app::commands::turn_places::review_notes(&state.world, &e))
        .unwrap_or_default();
    if notes.is_empty() {
        return;
    }
    let warn = text_inks(ui, &state.session_prefs).warn;
    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(warn, format!("Needs review: {}", notes.join("; ")));
            if button(ui, "Mark reviewed")
                .on_hover_text("Clear the migration review warning so this operation can post")
                .clicked()
            {
                state.pending.push_back(CommandKind::MarkOperationReviewed(target.to_owned()));
            }
        });
    });
}

#[cfg(test)]
#[path = "agie_inspection_tests.rs"]
mod agie_inspection_tests;
