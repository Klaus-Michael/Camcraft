//! #1953: one small, named layout test for each page and window, so a UI
//! refit PR that moves one page updates that page's test in the same PR,
//! and a failure names the page. Behaviour (labels, roles, enabled state,
//! commands) is asserted elsewhere and holds without these positions.
//!
//! Each page test asserts the coarse law only: the page's anchor widgets
//! are in the Properties leaf and stack top to bottom in the given order.
//! #6191: a page may scroll; its actions pass `fit_rule::assert_page_reachable`.
//! The pages that also have a detailed layout test keep it:
//! - Stock: `stock_size::the_stock_page_is_laid_out_in_groups_like_the_wcs_page`
//! - setup Machine / Tool list / Settings / Fixtures: `machine_page`,
//!   `tool_list_page`, `setup_settings_page`, `fixture_rows`
//! - tool editor window: `structural::tool_editor_structure`,
//!   `structural::tool_cutter_params_structure`
//! - machine editor window: `structural::wire_machine_editor_structure`
//! - G-code window: `gcode_viewer`
//! - tool library window (#3892, was `layout_page_tool_library`):
//!   `page_layout_tool_library::layout_window_tool_library`
//! - dock panes: `layout`
//!
//! Provenance: our own page law over the egui_kittest AccessKit tree; no
//! HSMWorks material involved.


use super::fit_rule::assert_page_reachable;
use super::structural::{at, at_where, painted};
use super::*;
use crate::state::SetupPage;

type H = Harness<'static, ShellUi>;

/// The seeded shell with one setup (`Setup1`) and `t` targeted.
pub(super) fn page(t: UiTarget) -> H {
    page_in(shell_harness(), t)
}

/// `page` in a harness of the caller's size.
fn page_in(mut h: H, t: UiTarget) -> H {
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, t);
    h.run_steps(3);
    h
}

/// The page law: each anchor is drawn, lies across the Properties leaf's
/// width, starts at or under its top, and the anchors stack top to bottom.
/// #6191: an anchor may start under the leaf's bottom (the body scrolls);
/// the page's primary actions pass [`assert_page_reachable`].
pub(super) fn assert_page_layout(h: &H, page: &str, anchors: &[&str]) {
    super::name_census::census(h, &format!("page: {page}"));
    let Some(leaf) = super::layout::leaf_rect(&h.state().dock, &Tab::Properties) else {
        panic!("{page} page: the Properties leaf is not laid out");
    };
    let mut last: Option<(&str, f32)> = None;
    for a in anchors {
        let node = match *a {
            "Delete" => h.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties").query_by_label(a),
            // The TextInput inherits this name but is deliberately next to Set,
            // one row below the caption. Only the caption anchors the layout.
            "STEP facet budget (next import)" => h.query_by_role_and_label(egui::accesskit::Role::Label, a),
            // A property row names its control by the row's label (#1119),
            // so one row can match both the label and the control; either
            // copy reports the row's place.
            _ => h.query_all_by_label(a).next(),
        };
        let Some(node) = node else {
            panic!("{page} page: no widget labelled {a:?}");
        };
        let r = node.rect();
        assert!(
            r.left() >= leaf.left() - 1.0 && r.right() <= leaf.right() + 1.0,
            "{page} page: {a:?} {r:?} leaves the Properties leaf {leaf:?} across"
        );
        assert!(
            r.top() >= leaf.top() - 1.0,
            "{page} page: {a:?} {r:?} starts above the Properties leaf {leaf:?}"
        );
        if let Some((prev, y)) = last {
            assert!(r.top() > y, "{page} page: {a:?} (top {}) must be under {prev:?} (top {y})", r.top());
        }
        last = Some((a, r.top()));
    }
}

/// Where the seeded shell's parts sit: the ribbon above the dock, the
/// three leaves in Browser | Viewport | Properties order on one row, the
/// seed's rows in the browser, the compass in the viewport, the page in the
/// right leaf and the status strip at the bottom. Moved here from the
/// structural skeleton (#1953).
pub(super) fn assert_shell_layout(h: &H) {
    let texts = painted(h);
    let tab_y = at(&texts, "Browser").y;
    for t in ["New", "Open", "Save", "Tools", "Stock", "Origin", "Undo", "Redo", "Panels"] {
        assert!(h.get_by_role_and_label(egui::accesskit::Role::Button, t).rect().top() < tab_y, "shell: ribbon {t:?} above the dock tabs");
    }
    let ver = crate::build_info::toolbar_version();
    let build = texts.iter().find(|(t, _)| t.starts_with(&ver)).map(|(_, p)| *p);
    assert!(build.is_some_and(|b| b.y < tab_y), "shell: the build identity sits on the ribbon");
    // #5229 (revD): the view has no tab title; its room starts right of
    // the Browser card.
    let (b, p) = (at(&texts, "Browser"), at(&texts, "Properties"));
    let view = h.state().dock.rect_of(&Tab::Viewport).expect("the view's room");
    let v = view.left_top();
    assert!(b.x < v.x && v.x < p.x, "shell: order must be Browser | Viewport | Properties");
    // #6191: the "card titles share a row within 1 px" pin left (pixel only).
    let in_browser = |q: egui::Pos2| q.y > b.y && q.x < v.x;
    // #7697: no "Project tools" row - the Browser lists no tool; the tool
    // library window does.
    for row in ["Setups", "SETUP", "Stock", "Fixtures", "MODELS", "Block"] {
        at_where(&texts, row, in_browser);
    }
    assert!(
        texts.iter().any(|(t, q)| t.starts_with("Contour1") && in_browser(*q)),
        "shell: the seed's operation row is in the browser"
    );
    let caption = at(&texts, "G54 \u{b7} Top front right");
    assert!(caption.x > v.x && caption.x < p.x, "shell: the view compass's caption belongs to the viewport");
    assert!(h.get_by_label("Operation: Contour1").rect().min.x > v.x, "shell: the page is the right leaf");
    // The status strip is the lowest painted row (Debug info door, units chip);
    // #5955: the status is a kit toast over the view, found by its start.
    let status = h.state().state.status.clone();
    let s = texts.iter().find(|(t, _)| t.starts_with(&status.chars().take(40).collect::<String>())).map(|(_, p)| *p).expect("the status toast is painted");
    let props = super::layout::leaf_rect(&h.state().dock, &Tab::Properties);
    let Some(props) = props else { panic!("shell: the Properties leaf is not laid out") };
    assert!(view.contains(s) && s.y < props.bottom(), "shell: the status toast {s:?} lies over the view {view:?}");
    let door = h.get_by_label("Debug info").rect();
    assert!(door.top() >= props.bottom() - 1.0, "shell: Debug info {door:?} is on the status strip");
    // #5233: the units chip is on the strip.
    let units = at(&texts, h.state().state.units().suffix());
    assert!(units.y >= props.bottom() - 1.0, "shell: the units chip {units:?} is on the status strip");
    super::issues_card::assert_issues_pill_layout(h);
}

#[test]
fn layout_shell() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run_steps(3);
    assert_shell_layout(&h);
}


#[test]
fn layout_page_viewport() {
    let mut h = shell_harness();
    h.run();
    super::viewport_overlays::assert_overlay_layout(&h);
    press_nav(&mut h, viewport_hud::Nav::Move);
    let pane = super::layout::leaf_rect(&h.state().dock, &Tab::Viewport).expect("viewport leaf");
    let move_choice = h.get_by_label("Move value").rect();
    let turn_choice = h.get_by_label("Rotate value").rect();
    let field = h.get_by_label("Move distance").rect();
    assert!(pane.contains(move_choice.min) && pane.contains(turn_choice.max), "value selectors fit inside the viewport");
    assert!(move_choice.bottom() <= field.top(), "the editor sits below the value selectors");
    assert!(field.bottom() <= hud(h.state()).nav_rect(viewport_hud::Nav::Display).top(), "the editor clears the icon bar");
    h.get_by_label("Rotate value").click();
    h.run();
    let angle = h.get_by_label("Rotate angle").rect();
    assert!(pane.contains(angle.min) && pane.contains(angle.max), "the angle editor fits inside the viewport");
}

#[test]
fn layout_shell_light() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named("light".to_owned()));
    h.run_steps(3);
    let laid = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assert_shell_layout(&h)));
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
    h.run_steps(1);
    if let Err(e) = laid {
        std::panic::resume_unwind(e);
    }
}

#[test]
fn layout_page_stock() {
    let _g = snapshot_guard();
    let mut h = page(UiTarget::Stock);
    assert_page_layout(&h, "Stock", &["Shape", "Size", "Material", "Position and rotation", "Stock axis", "Fit to models", "Profiles", "Add text…", "Quick op", "Add quick op"]);
    // #8276: "Apply" sits in the footer beside Close.
    assert_page_reachable(&mut h, "Stock", &["Fit to models", "Apply", "Close", "Add text…", "Add quick op"]);
}

#[test]
fn layout_page_wcs() {
    let _g = snapshot_guard();
    // #870: the origin line under the heading makes the page one row
    // taller; at 720 px the compass's bottom row scrolls under the footer.
    // #6191: that is allowed; the page is laid out at 1280 x 720.
    let mut h = page(UiTarget::Wcs);
    for label in ["Pick origin", "Pick X axis", "Pick Y axis", "Pick Z axis", "Clear"] {
        assert!(h.query_by_label(label).is_some(), "WCS feature table has {label}");
    }
    assert_page_layout(&h, "WCS", &["Turn X+", "Turn X-", "Level", "Bottom", "Pick markers in viewport", "NW", "SW", "Work offset", "Probe work offset"]);
    // #870: the one "Set origin" sits in the footer; it and the grid stay reachable.
    assert_page_reachable(&mut h, "WCS", &["Set origin", "Pick origin", "SW", "Probe work offset"]);
}

#[test]
fn layout_page_model() {
    let _g = snapshot_guard();
    let mut h = page(UiTarget::Model("Block".into()));
    // #1992: Set under its label. #6191: at 720 (was 724), the body scrolls to Apply.
    assert_page_layout(&h, "Model", &["Model: Block", "STEP facet budget (next import)", "Set", "Turn X+", "Turn Y-", "Apply"]);
    assert_page_reachable(&mut h, "Model", &["Set", "Apply"]);
}

#[test]
fn layout_page_model_group_narrow() {
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(920.0, 720.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::ModelGroup(crate::state::ModelGroupAction::Create {
            label: Some("Assembly".into()),
            members: vec!["Block".into()],
        }));
    h.run_steps(5);
    assert_page_layout(
        &h,
        "Model Group",
        &[
            "Model Group: Assembly",
            "Stable key: ModelGroup1",
            "Rename group",
            "1 member(s)",
            "Add models…",
            "Delete group (keep models)",
        ],
    );
    assert_page_reachable(&mut h, "Model Group", &["Rename group", "Add models…", "Delete group (keep models)"]);
}

#[test]
fn layout_page_tool() {
    let _g = snapshot_guard();
    let mut h = page(UiTarget::Tool("EM-0600-4FL".into()));
    // #3930: the selected tool's page is a read-only summary: the heading,
    // the door row ("Edit in tool library", "Edit tool shape", "Delete"),
    // then the label-left rows.
    assert_page_layout(
        &h,
        "Tool",
        &["Tool: EM-0600-4FL", crate::egui_app::tool_summary::EDIT_IN_LIBRARY, "Type", "Diameter", "Corner radius", "Flute length", "Holder"],
    );
    // The door row wraps in a narrow pane, above the first summary row.
    let door = h.get_by_label(crate::egui_app::tool_summary::EDIT_IN_LIBRARY).rect();
    let first = h.query_all_by_label("Type").next().map_or(f32::MAX, |n| n.rect().top());
    for b in ["Edit tool shape", "Delete"] {
        let r = h.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties").get_by_label(b).rect();
        assert!(r.top() >= door.top() - 1.0 && r.bottom() <= first + 1.0, "{b:?} {r:?} stands in the door row {door:?}");
    }
    assert_page_reachable(&mut h, "Tool", &[crate::egui_app::tool_summary::EDIT_IN_LIBRARY, "Edit tool shape"]);
}

/// #2007 / #2397: the tool page's Profile tab moved into the tool shape
/// window; its layout test is `layout_window_tool_shape` in
/// `page_layout_windows.rs` (a rename, not a removal).

#[test]
fn layout_page_operation() {
    let _g = snapshot_guard();
    let mut h = page(UiTarget::Operation("Contour1".into()));
    // #5502: the plan-B page, every group folded; Delete lives in the
    // more-menu now.
    let tab = h.state().state.op_tab;
    h.state_mut().state.op_groups.fold_all(camcraft_app::operation::OpType::Contour, tab);
    h.run_steps(2);
    assert_page_layout(
        &h,
        "Operation",
        &["Operation: Contour1", "Tool and cutting data", "Geometry", "Heights", "Passes", "Lead in / Lead out", "Accuracy and output", "Generate"],
    );
    assert_page_reachable(&mut h, "Operation", &["Generate"]);
}

/// The Debug info panel (a dock tab since #2262): inside the screen, its
/// Copy button inside its tab's leaf.
/// #2384: the start page stands where the dock stands, below the
/// ribbon and above the status strip; its heading, the list and the
/// actions stack top to bottom from the left.
#[test]
fn layout_page_home() {
    use super::super::home::{OPEN, TITLE};
    let mut h = shell_harness();
    h.state_mut().state.recent = Default::default();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Button, super::super::home::HOME).click();
    h.run_steps(2);
    let band = h.get_by_role_and_label(egui::accesskit::Role::Button, "Donate").rect();
    let screen = h.ctx.content_rect();
    let mut last: Option<(&str, f32)> = None;
    for a in [TITLE, OPEN] {
        let r = h.query_all_by_label(a).next().unwrap_or_else(|| panic!("home page: no widget labelled {a:?}")).rect();
        assert!(r.top() > band.bottom(), "home page: {a:?} {r:?} is below the top band");
        assert!(r.bottom() < screen.bottom(), "home page: {a:?} {r:?} is on the screen");
        assert!(r.left() < screen.center().x, "home page: {a:?} {r:?} starts in the left half");
        if let Some((prev, y)) = last {
            assert!(r.top() >= y, "home page: {a:?} is not below {prev:?}");
        }
        last = Some((a, r.bottom()));
    }
}

#[test]
fn layout_window_debug_info() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.state_mut().state.layout_request = Some(crate::state::LayoutRequest::ToggleDebugInfo);
    h.run_steps(3);
    assert!(h.state().state.debug_info_open, "Debug info panel: not open");
    let screen = h.ctx.content_rect();
    let leaf = super::layout::leaf_rect(&h.state().dock, &Tab::DebugInfo).expect("Debug info panel: not docked");
    assert!(screen.contains_rect(leaf), "Debug info panel: leaf {leaf:?} leaves the screen {screen:?}");
    let copy = h.get_by_label("Copy").rect();
    assert!(leaf.contains_rect(copy), "Debug info panel: Copy {copy:?} leaves its leaf {leaf:?}");
}

/// The Setup fixtures page with one selected model: its Mark button sits
/// below the add buttons. #6191: the same left edge and width (pixel pins)
/// left; Mark and the adds stay reachable at 1280 x 720.
#[test]
fn layout_page_setup_fixtures_mark() {
    let _g = snapshot_guard();
    let mut h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures));
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::Select(Some("Block".into())));
        st.drain_actions();
    }
    h.run_steps(2);
    let mark = h.get_by_label("Mark Block as fixture").rect();
    let plate = h.get_by_label("Add fixture plate…").rect();
    let import = h.get_by_label("Import fixture…").rect();
    assert!(mark.top() > plate.bottom() && plate.top() > import.top(), "Mark under the adds: {mark:?} vs {plate:?} vs {import:?}");
    assert_page_reachable(&mut h, "Setup fixtures", &["Import fixture…", "Add fixture plate…", "Mark Block as fixture"]);
}

/// The G-code viewer window: inside the screen, a line wider than the
/// viewer stays on one row at the listing's left edge, and toggling trace
/// keeps the window on the screen with its trace box reachable (#6191).
#[test]
fn layout_window_gcode_wrap_and_trace() {
    let _g = snapshot_guard();
    let lines = [
        "%",
        "G00 G90 G54 X12.5 Y-40. S8000 M3",
        "M30",
        "(A COMMENT FAR WIDER THAN THE VIEWER WINDOW - TOOL 1 IS A 6 MM FLAT END MILL, 3 FLUTES, 20 MM FLUTE LENGTH, 50 MM STICKOUT)",
        "%",
    ];
    let mut h = shell_harness();
    h.state_mut().state.post_view = Some(PostView {
        path: std::path::PathBuf::from("p.nc"),
        program: lines.join("\n"),
        line_pos: vec![None; lines.len()],
        open: true,
        line: 0,
        blocks: Vec::new(),
        trace: false,
        not_judged: None,
    });
    h.run();
    let screen = h.ctx.content_rect();
    let gcode_rect = |h: &H| {
        h.ctx
            .memory(|m| m.area_rect(egui::Id::unique("gcode-viewer")))
            .expect("G-code window: not open")
    };
    let before = gcode_rect(&h);
    assert!(screen.contains_rect(before), "G-code window: {before:?} leaves the screen {screen:?}");
    let wide = h.get_by_label(lines[3]).rect();
    let short = h.get_by_label(lines[2]).rect();
    assert!(
        (wide.height() - short.height()).abs() < 0.5,
        "G-code window: wide line {wide:?} wrapped vs {short:?}"
    );
    assert!(
        (wide.left() - short.left()).abs() < 0.5,
        "G-code window: wide line {wide:?} left differs from {short:?}"
    );
    h.get_by_label("trace").click();
    h.run_steps(5);
    let after = gcode_rect(&h);
    assert!(screen.contains_rect(after), "G-code window went {before:?} -> {after:?} off the screen when trace was ticked");
    super::fit_rule::assert_reachable(&mut h, "G-code window (trace on)", after, &["trace"]);
    h.get_by_label("trace").click();
    h.run_steps(5);
    let back = gcode_rect(&h);
    assert!(screen.contains_rect(back), "G-code window went {before:?} -> {back:?} off the screen when trace was cleared");
    super::fit_rule::assert_reachable(&mut h, "G-code window (trace off)", back, &["trace"]);
}
