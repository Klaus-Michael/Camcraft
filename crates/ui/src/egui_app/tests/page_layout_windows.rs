//! Named layout checks for floating windows, fixture modals, and Machines.
//! #1991. Provenance: our own layout law over the egui_kittest AccessKit tree; no HSMWorks material involved.

use super::*;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;

#[test]
fn layout_window_tips() {
    let mut h = shell_harness();
    h.state_mut().state.tips_open = true;
    h.run_steps(3);
    assert_window_layout(&h, "Tips", &["Drive CamCraft from your AI agent", "Undo AI changes", "Verify before you post", "Start from an example"]);
}

/// Every anchor exists, sits inside `container`, and stacks top to bottom.
fn assert_stack_in(h: &H, container: egui::Rect, who: &str, anchors: &[&str]) {
    super::name_census::census(h, &format!("window: {who}"));
    let mut last: Option<(&str, f32)> = None;
    for a in anchors {
        // The topmost node of a name: the window's own row stands above the
        // toolbar's button of the same name (#5892).
        let Some(node) = h.query_all_by_label(a).min_by(|x, y| x.rect().top().total_cmp(&y.rect().top())) else {
            panic!("{who}: no widget labelled {a:?}");
        };
        let r = node.rect();
        assert!(container.expand(1.0).contains_rect(r), "{who}: {a:?} {r:?} leaves {container:?}");
        if let Some((prev, y)) = last {
            assert!(r.top() > y, "{who}: {a:?} (top {}) must be under {prev:?} (top {y})", r.top());
        }
        last = Some((a, r.top()));
    }
}

/// Floating `egui::Window`: inside the screen, anchors inside it top to bottom.
pub(super) fn assert_window_layout(h: &H, title: &str, anchors: &[&str]) {
    let screen = h.ctx.content_rect();
    let Some(win) = h
        .query_all_by_role(egui::accesskit::Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some(title))
    else {
        panic!("{title} window: not open");
    };
    let wr = win.rect();
    assert!(screen.contains_rect(wr), "{title} window: {wr:?} leaves the screen {screen:?}");
    assert_stack_in(h, wr, title, anchors);
}

/// Modal area: its full frame stays on screen, including every anchor and the dismiss button.
pub(super) fn assert_modal_layout(h: &H, id: &str, who: &str, anchors: &[&str], dismiss: &str) {
    let screen = h.ctx.content_rect();
    let modal = h.ctx.memory(|m| m.area_rect(egui::Id::unique(id)));
    let Some(modal) = modal else { panic!("{who}: modal area is not laid out") };
    assert!(screen.contains_rect(modal), "{who}: {modal:?} leaves the screen {screen:?}");
    assert_stack_in(h, modal, who, anchors);
    // The kit's footer is not a child of the message node: find the dismiss
    // button by its place inside the modal.
    let inside = h
        .get_all_by_role_and_label(egui::accesskit::Role::Button, dismiss)
        .any(|b| modal.expand(1.0).contains_rect(b.rect()));
    assert!(inside, "{who}: no {dismiss} button inside {modal:?}");
}

// #2397: the tool shape editor window - the Body / Profile tabs, then
// Close. #3930: the holder library left it for the tool library window.
#[test]
fn layout_window_tool_shape() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run_steps(2);
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, "EM-0600-4FL");
    h.run_steps(3);
    // The Profile tab: the points and the side view stand in the right
    // column, the outline controls in the left.
    h.get_by_label("Profile").click();
    h.run_steps(2);

    assert_window_layout(
        &h,
        "Tool shape: EM-0600-4FL",
        &["Body", "Holder profile", "Parametric", "Apply profile"],
    );
    assert!(h.query_by_label("Apply holder").is_none(), "the shape window has no holder library");
    // #5958: Close is the kit title row's button, above the shape.
    let win = h
        .query_all_by_role(egui::accesskit::Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Tool shape: EM-0600-4FL"))
        .expect("the shape window");
    let close = win.query_all_by_role_and_label(egui::accesskit::Role::Button, crate::egui_app::layout::KIT_CLOSE).next().expect("the shape window's own close button");
    assert!(
        close.rect().top() < h.get_by_label("Apply profile").rect().top(),
        "Close is the title row's, above the profile controls"
    );
    // #2007 through #2397: the fixed frame keeps every door inside it.
    let win_rect = win.rect();
    for a in ["Draw holder", "Draw cutter", "Import DXF…", "Export DXF…", "Import STEP…"] {
        for r in h.query_all_by_label(a).map(|n| n.rect()) {
            assert!(win_rect.contains_rect(r), "Tool shape window: {a:?} {r:?} leaves the window {win_rect:?}");
        }
    }
    // #2007 through #2397: the points table keeps all its rows - one
    // remove button for each point, and the holder line stands under
    // the last row, not across the table body. #5960: the rows are kit
    // grid rows, each remove button named by its point.
    let rows: Vec<egui::Rect> = win.query_all_by_label_contains("Remove point ").map(|n| n.rect()).collect();
    assert_eq!(rows.len(), h.state().state.tool_profile_ui.points.len(), "one remove button for each point");
    let last = rows.iter().fold(f32::MIN, |m, r| m.max(r.bottom()));
    let under = win.query_all_by_label_contains("holder Ø").next().expect("the holder line under the table").rect();
    assert!(under.top() >= last - 1.0, "Tool shape window: the table hides rows - its last row ends at {last}, the line under it starts at {}", under.top());
}

#[test]
fn layout_window_unsaved_prompt() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::Quit);
    h.run_steps(3);
    assert_modal_layout(
        &h,
        "unsaved-prompt",
        "Unsaved changes modal",
        &["Unsaved changes", "Save the changes to Untitled before closing?", "Don't Save"],
        "Cancel",
    );
}

#[test]
fn layout_window_overwrite_prompt() {
    // #3608: a Save held because the project file on disk changed.
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.state_mut().state.save_guard.held = Some(std::path::PathBuf::from("job.camproj"));
    h.run_steps(3);
    assert_modal_layout(
        &h,
        "overwrite-prompt",
        "Overwrite modal",
        &[
            "job.camproj: the file on disk changed",
            "job.camproj on disk changed after this window opened or saved it. \
             Overwrite puts your document in place of that file. \
             Save As writes your document to a new file and does not change the file on disk.",
            "Overwrite",
        ],
        "Cancel",
    );
}

#[test]
fn layout_window_machine_mode_prompt() {
    // #5489: switching mode over existing operations opens the kit Confirm prompt.
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run_steps(2);
    crate::machine_modes::set_machine_mode(&mut h.state_mut().state, camcraft_app::machine::Kind::WireEdm);
    h.run_steps(3);
    assert_modal_layout(
        &h,
        "machine-mode-prompt",
        "Machine mode modal",
        &[
            "Switch machine mode",
            "Switch the document to Wire EDM (Sodick ALC400G)?",
            "1 operation does not fit this machine: Contour1",
            "The post Fanuc does not serve a wire EDM machine",
        ],
        "Cancel",
    );
}

#[test]
fn layout_window_step_units_prompt() {
    // #1874, #3659: a STEP file with no length unit opens the unit prompt.
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.state_mut().state.step_units_ask =
        Some(crate::state::StepUnitsAsk { path: std::path::PathBuf::from("plate.step"), as_fixture: None });
    h.run_steps(3);
    assert_modal_layout(
        &h,
        "step-units-prompt",
        "STEP units modal",
        &["Length unit", "Choose the unit that the model was drawn in. CamCraft does not guess the unit.", "Millimeters (mm)"],
        "Cancel",
    );
}

#[test]
fn layout_window_dxf_units() {
    // #1863: a drawing with no $INSUNITS opens the units prompt.
    let _g = snapshot_guard();
    let mut h = shell_harness();
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n5\n0\nENDSEC\n0\nEOF\n";
    let source = crate::state::DxfSource::Bytes { name: "free.dxf".into(), data: std::sync::Arc::from(dxf.as_bytes()) };
    h.state_mut().state.pending.push_back(CommandKind::ImportDxf { source, units: None });
    h.run_steps(3);
    assert_modal_layout(&h, "dxf-units-prompt", "DXF units modal", &["DXF units", "Millimeters"], "Cancel");
}

fn assert_fixture_modal(cmd: CommandKind, who: &str, anchors: &[&str]) {
    let mut h = shell_harness();
    let dir = std::env::temp_dir().join(format!("camcraft-layout-fixlib-{}", std::process::id()));
    h.state_mut().state.fixture_lib_dir = Some(dir.clone());
    h.state_mut().state.pending.push_back(cmd);
    h.run_steps(3);
    // #5958: the kit window; the fit rule at 1280 x 720 (#6191), no pixel pins.
    super::fit_rule::reachable_at_min_window(&mut h, who, super::fit_rule::Room::Screen, anchors);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn layout_window_fixture_library() {
    let _g = snapshot_guard();
    assert_fixture_modal(
        CommandKind::FixtureLibrarySaveDialog(String::new()),
        "Fixture library save modal",
        &["Save fixture to library", "Placed by", "Bottom centre", "Note", "Cancel"],
    );
    assert_fixture_modal(
        CommandKind::FixtureLibraryInsertDialog(String::new()),
        "Fixture library insert modal",
        &["Insert from library", "Datum at (into the setup)", "Turn about Z (yaw)", "Delete from library…"],
    );
}

#[test]
fn layout_window_fixture_vise() {
    let _g = snapshot_guard();
    assert_fixture_modal(
        CommandKind::BuiltinViseDialog(String::new()),
        "Fixture vise modal",
        &["Add built-in vise", "Size (jaw width)", "Jaw width", "Base height", "Place"],
    );
}

#[test]
fn layout_window_fixture_plate() {
    let _g = snapshot_guard();
    assert_fixture_modal(
        CommandKind::FixturePlateDialog(String::new()),
        "Fixture plate modal",
        &["Add fixture plate", "Preset", "Length (X)", "Dowel holes", "Place"],
    );
}

#[test]
fn layout_window_fixture_accessory() {
    let _g = snapshot_guard();
    assert_fixture_modal(
        CommandKind::AccessoryDialog(String::new()),
        "Fixture accessory modal",
        &["Add accessory", "Parallels", "Height", "Origin X", "Place"],
    );
}

#[test]
fn layout_window_gcode() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.state_mut().state.post_view = Some(PostView {
        path: std::path::PathBuf::from("program.nc"),
        program: "%\nG00 G90 G54 X12.5 Y-40. S8000 M3\nM30\n%".to_owned(),
        line_pos: vec![None; 4],
        open: true,
        line: 0,
        blocks: Vec::new(),
        trace: false,
        not_judged: None,
    });
    h.run_steps(3);
    assert_window_layout(&h, "G-code - program", &["trace", "G00 G90 G54 X12.5 Y-40. S8000 M3", "M30"]);
}

/// #2339: the Panel setups window - the save row, the saved list, the
/// auto-load choice and the reset, top to bottom, inside the window.
#[test]
fn layout_window_panel_setups() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.state_mut().state.panel_setups_open = true;
    h.run_steps(3);
    assert_window_layout(
        &h,
        "Panel setups",
        &[
            "Save the open panels as they stand, or put a saved setup back.",
            "Saved setups",
            "No saved setups yet.",
            "Open with the panels as they were at the last close",
            "Reset to default",
        ],
    );
}

/// The shell at `size` with the viewport's Display menu open: the
/// harness, the viewport pane and the Display button.
fn display_menu_at(size: Vec2) -> (H, egui::Rect, egui::Rect) {
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
    h.run();
    let pane = super::layout::leaf_rect(&h.state().dock, &Tab::Viewport).expect("viewport leaf");
    let button = hud(h.state()).nav_rect(viewport_hud::Nav::Display);
    let bar = crate::egui_app::viewport_bar::bar_rect(pane);
    assert!(bar.contains_rect(button), "the Display button sits in the toolbar");
    click_viewport(&mut h, button.center());
    h.run_steps(2);
    // The kit popup owns its area: the rows stand for it (#5959). The first
    // row is above the button and inside the viewport.
    let menu = h.get_by_label(crate::egui_app::viewport_bar::label(crate::egui_app::viewport_bar::MENU_TOOLS[0])).rect();
    assert!(menu.bottom() <= button.top(), "{size:?}: the menu row {menu:?} covers the Display button {button:?}");
    assert!(pane.expand(1.0).contains_rect(menu), "{size:?}: the menu row {menu:?} leaves the viewport {pane:?}");
    (h, pane, button)
}

/// #2818: the Display menu of the viewport toolbar. It opens above its
/// button, inside the viewport, with its groups from top to bottom.
/// #4491: at 1280 x 720 (the menu bar of #4484 takes room) the menu also
/// stays above its button.
#[test]
fn layout_window_display_menu() {
    // The plan's smallest screen (#4245, 1366 x 768).
    let (h, pane, button) = display_menu_at(Vec2::new(1366.0, 768.0));
    // #5497: the Tools group is first, Move and Rotate on top.
    let tools = crate::egui_app::viewport_bar::MENU_TOOLS.map(crate::egui_app::viewport_bar::label);
    let mut anchors: Vec<&str> = tools.to_vec();
    anchors.extend([
        "Display mode",
        "Look at a face",
        "Look at a work plane",
        crate::egui_app::display_menu::MEASURE,
        "Grid",
        "Origin axes",
        crate::egui_app::display_menu::GROUP_PROJECTION,
    ]);
    assert_stack_in(&h, pane, "Display menu", &anchors);
    // #5534: the graphics rows left the menu, so every row above (#6941: the
    // Projection flyout is the last) shows at 1366 x 768 with no scroll,
    // above the button.
    let last = h.get_by_label(crate::egui_app::display_menu::GROUP_PROJECTION).rect();
    assert!(last.bottom() <= button.top(), "the menu stands above the Display button");
    // #4491: a low window. The first group shows from the top of the menu.
    let (h, pane, _) = display_menu_at(Vec2::new(1280.0, 720.0));
    assert_stack_in(&h, pane, "Display menu at 720 px", &[
        crate::egui_app::viewport_bar::label(crate::egui_app::viewport_bar::MENU_TOOLS[0]),
        crate::egui_app::viewport_bar::label(crate::egui_app::viewport_bar::MENU_TOOLS[1]),
    ]);
    // #4491 on the kit popup: a small, narrow window (compact pill, long menu).
    // `display_menu_at` pins the first row inside the pane and above the button.
    let _ = display_menu_at(Vec2::new(900.0, 520.0));
}

/// #4493: the Settings window at the plan's smallest screen (1366 x 768).
/// #5957: it is the kit's Preferences window: the page list stands top to
/// bottom, each page's rows stand top to bottom, and the footer (Restore
/// page defaults, OK, Cancel, Apply) stands under them, all on screen.
#[test]
fn layout_window_settings() {
    use crate::egui_app::settings_window::{self as settings, Section};
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run();
    settings::open(&mut h.state_mut().state);
    h.run_steps(3);
    let title = settings::TITLE;
    let window = |h: &H| {
        let r = solidcraft_ui_registry::rect_of("settings:window").expect("the kit publishes the window");
        assert!(h.ctx.content_rect().contains_rect(r), "{title} window: {r:?} leaves the screen");
        r
    };
    let tabs: Vec<&str> = Section::ALL.iter().map(|s| s.label()).collect();
    assert_stack_in(&h, window(&h), title, &tabs);
    let pages: [(Section, &[&str]); 9] = [
        (Section::Appearance, &["Colour theme", "Colour vision", settings::LANGUAGE, "UI scale", settings::RESET]),
        (Section::Graphics, &["Line width", "Anti-aliasing", "Show origin names", settings::RESET]),
        (Section::Device, &["Adapter", "Backend", "Sample counts", settings::OK]),
        (Section::Tools, &["Import tool holders", settings::RESET]),
        (Section::Ai, &["Offline only", settings::RESET]),
        (Section::Toolbar, &["On the toolbar", "Add a button", settings::RESET]),
        (Section::Navigation, &["Mouse mapping", settings::RESET]),
        (Section::Updates, &["Check for updates", settings::APPLY]),
        (Section::About, &["Source commit", crate::build_info::SOURCE_SHA]),
    ];
    for (section, anchors) in pages {
        h.get_by_role_and_label(egui::accesskit::Role::Button, section.label()).click();
        h.run_steps(2);
        assert_stack_in(&h, window(&h), title, anchors);
    }
}
