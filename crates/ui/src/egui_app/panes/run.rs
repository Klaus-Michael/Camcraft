//! The shell's one command path and the pin gesture, split from panes.rs
//! (#4393, the 400-line law); our own design notes.

use camcraft_app::operation;

use crate::actions;
use crate::state::{Sim, State, UiTarget};

use super::cmd::{Cmd, MAX_PINS};

/// The one command path of the ribbon, the menus, the command search and
/// the keyboard (#4484): every command fires the shared actions layer
/// (`crate::actions`), so the effect lives there exactly once and
/// menu, tree and shortcut cannot fork a variant of it (actions.rs's
/// rule). `Cmd::Paths` stays a direct field flip - view state, not a
/// command, exactly imgui's run_toggle_paths (ribbon.rs:98).
pub(in crate::egui_app) fn run_cmd(c: Cmd, state: &mut State) {
    match c {
        Cmd::New => actions::new_document(state),
        // The recent files are submenus of the File menu (recent_drop.rs).
        Cmd::Model => actions::open_model_dialog(state),
        Cmd::Project => actions::open_project(state),
        Cmd::Save => actions::save_project(state),
        Cmd::SaveAs => actions::save_project_as(state),
        Cmd::Post => actions::post_program(state),
        Cmd::Setups => {
            // A document without a setup: the page that makes the first one.
            let page = camcraft_app::setup::active(&state.world).map_or(UiTarget::Setups, |name| UiTarget::SetupNode(name, crate::state::SetupPage::Settings));
            actions::target(state, page);
        }
        // The setup's row, and the setup itself, as a click in the Browser does.
        Cmd::Activate(n) => {
            if let Some(name) = super::cmd::setup_named(state, n) {
                actions::target(state, UiTarget::SetupNode(name.clone(), crate::state::SetupPage::Settings));
                state.pending.push_back(crate::state::CommandKind::ActivateSetup(Some(name)));
            }
        }
        Cmd::Stock => actions::target(state, UiTarget::Stock),
        Cmd::Origin => actions::target(state, UiTarget::Wcs),
        Cmd::Tools => actions::target(state, UiTarget::Tool(String::new())),
        Cmd::Create(i) if super::gates::wants_tool(i, state) => super::gates::follow_gate(c, state),
        Cmd::Create(i) => actions::add_operation(state, i),
        Cmd::Undo => actions::undo(state),
        Cmd::Redo => actions::redo(state),
        Cmd::Run => actions::generate_selected(state),
        Cmd::RegenerateStale => crate::regenerate_actions::regenerate_stale(state),
        Cmd::RegenerateAll => crate::regenerate_actions::regenerate_all(state),
        Cmd::Delete => actions::delete_selected(state),
        Cmd::Frame => actions::frame_all(state),
        Cmd::Paths => state.toggle_all_toolpaths(),
        Cmd::Simulate => {
            // View state, like Paths: the cell arms or disarms the
            // transport. The playhead inside is immediate-mode by
            // AGENTS.md's explicit exemption - no command to route.
            state.sim = if state.sim.is_some() { None } else { Some(Sim::new()) };
        }
        Cmd::Deviate => {
            // View state like Simulate, with one difference the actions
            // layer holds: arming RUNS the program sim (a world read,
            // never a world write), so the effect lives in actions.
            actions::toggle_deviate(state);
        }
        // Immediate-mode view state (the Paths law): which list stands
        // open is a frame fact, not a document fact - nothing to undo,
        // and a click on the button of the open list closes it.
        Cmd::More(s) => state.ribbon_more = (state.ribbon_more != Some(s)).then_some(s),
        // View > Panels and View > Theme are submenus; from the command
        // search they open the windows that have the same choices.
        Cmd::View => state.panel_setups_open = true,
        Cmd::Theme => crate::egui_app::settings_window::open_at(state, crate::egui_app::settings_window::Section::Appearance),
        Cmd::Copy => {
            if let Some(name) = state.selected_operation() {
                actions::copy_operation(state, &name);
            }
        }
        Cmd::Paste => actions::paste_operation(state),
        // The window close button's keyboard and menu siblings (M-g):
        // Quit -> request_quit -> exit_requested -> el.exit().
        Cmd::Quit => actions::quit(state),
        Cmd::Projection => actions::toggle_projection(state),
        // #6941: view state, like the Display menu's Measure row.
        Cmd::Measure => {
            crate::measure_pick::toggle(state);
        }
        // #4493: the per-user Settings window; view state, no command.
        Cmd::Settings => crate::egui_app::settings_window::open(state),
        // #3393: view state; the browser pane opens the recipe list.
        Cmd::ApplyCutRecipe => state.cut_recipe_apply = true,
        // #5892: a view command; the viewport bar's act is its one effect.
        Cmd::Nav(kind) => crate::egui_app::viewport_bar::act(state, kind),
    }
}

/// The pin gesture (M6.2): toggle one kind's presence in the document's
/// pinned list. The pins are saved with the project, so the toggle is a
/// `SetRibbonPins` command on the history (issue #143): Ctrl+Z puts the
/// previous pins back and the document counts as changed. The status
/// line says what happened, because a silent toggle is a half-answer.
pub(in crate::egui_app) fn toggle_pin(state: &mut State, i: usize) {
    let Some(k) = operation::KindInfo::ALL.get(i) else {
        debug_assert!(false, "toggle_pin({i}) past the kind table");
        diag_warn!("ribbon: unknown op kind {i}");
        return;
    };
    let mut pins = camcraft_app::ribbon::pinned_of(&state.world);
    let verb = match pins.iter().position(|p| *p == i) {
        Some(at) => {
            pins.remove(at);
            "unpinned"
        }
        // The bar's op budget: a fifth pin is refused by name, not
        // silently dropped (Prime Directive - the gesture asked for
        // something the law declines, so the law says so).
        None if pins.len() >= MAX_PINS => {
            *state.status = format!(
                "the ribbon keeps {MAX_PINS} pins - unpin one first (right-click a pinned cell)"
            );
            return;
        }
        None => {
            pins.push(i);
            "pinned"
        }
    };
    match camcraft_app::commands::SetRibbonPins::new(&state.world, &pins) {
        Ok(command) => {
            state.history.execute(&state.world, command);
            state.clear_reason("Ribbon");
            *state.status = format!("{verb} {} on the ribbon", k.caption);
        }
        // Unreachable from the toggle (it always changes the list), but a
        // refusal is named, never swallowed.
        Err(err) => state.fail("Ribbon", "ribbon pin not changed", err.to_string()),
    }
}
