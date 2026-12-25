//! #255: the structural twins of the three pixel snapshots. The PNG
//! goldens (`tests/snapshots/egui_app*.png`, `egui_tool_editor.png`) ride
//! the release lane now; what each one guarded is asserted here as text -
//! the AccessKit tree egui_kittest exposes (widgets by label, role,
//! enabled/disabled, window presence) plus the text the painted strips
//! lay out (the ribbon, the browser rows and the dock's tab titles are
//! painted, not widgets, so their galleys are the readable surface).
//! Text-only and coarse-geometry-only, so they hold on every OS and merge
//! like code.
//! Provenance: our own tests, specced from the egui_kittest/kittest and
//! AccessKit public APIs; no HSMWorks material involved.

use egui_kittest::kittest::NodeT;

use super::*;

#[path = "structural/tips.rs"]
mod tips;

#[path = "structural/corner_relief.rs"]
mod corner_relief;

#[path = "structural/pocket_fit.rs"]
mod pocket_fit;

#[path = "structural/finish3d_direction.rs"]
mod finish3d_direction;

#[path = "tool_properties.rs"]
mod tool_properties;

#[path = "structural/thread_repeat.rs"]
mod thread_repeat;

#[path = "structural/plane_labels.rs"]
mod plane_labels;

#[path = "structural/folder_refresh.rs"]
mod folder_refresh;

#[path = "break_through.rs"]
mod break_through;

#[path = "structural/donate.rs"]
mod donate;

#[path = "structural/status_chips.rs"]
mod status_chips;

#[path = "structural/trace_centerline.rs"]
mod trace_centerline;

/// Every painted text of the last frame with its top-left, in paint order.
pub(super) fn painted(h: &Harness<'static, ShellUi>) -> Vec<(String, egui::Pos2)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.pos)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        walk(&s.shape, &mut out);
    }
    out
}

/// Where a painted text sits; fails with the whole list so a miss reads.
pub(super) fn at(texts: &[(String, egui::Pos2)], want: &str) -> egui::Pos2 {
    at_where(texts, want, |_| true)
}

/// As `at`, for a text painted more than once (the ribbon's "Setups" cell
/// and the browser's "Setups" row): the first copy `inside` accepts.
pub(super) fn at_where(
    texts: &[(String, egui::Pos2)],
    want: &str,
    inside: impl Fn(egui::Pos2) -> bool,
) -> egui::Pos2 {
    match texts.iter().find(|(t, p)| t == want && inside(*p)) {
        Some((_, p)) => *p,
        None => panic!(
            "no painted text {want:?}; painted: {:?}",
            texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>()
        ),
    }
}

fn disabled(h: &Harness<'static, ShellUi>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

/// The seeded shell's skeleton - what `egui_app.png` pinned, as
/// behaviour only (#1953): the ribbon cells, the build identity, the dock
/// tab titles, the seed's browser rows and page, the status line and
/// every floating window closed. No position: where each part sits is
/// `assert_shell_layout`'s job (`page_layout::layout_shell`), so a refit
/// that moves a pane fails a layout test, not this one.
fn assert_shell_skeleton(h: &Harness<'static, ShellUi>) {
    let texts = painted(h);
    let shows = |want: &str| texts.iter().any(|(t, _)| t == want);
    let shows_prefix = |want: &str, has: &str| texts.iter().any(|(t, _)| t.starts_with(want) && t.contains(has));
    for t in ["New", "Open", "Save", "Stock", "Origin", "Undo", "Redo", "Tools", "Panels"] {
        assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, t).is_some(), "the ribbon has {t:?} (#5889: named, icon-only)");
    }
    // The build identity's version, from the same helper the toolbar paints
    // (#556): tests pin it (#449), so the real CARGO_PKG_VERSION never shows
    // here; the ribbon paints "v… · test" or the version alone.
    let ver = crate::build_info::toolbar_version();
    assert!(shows_prefix(&ver, ""), "no painted build identity starting {ver:?}");
    for t in ["Browser", "Properties"] {
        assert!(shows(t), "the workspace paints the {t:?} card title");
    }
    // #5229 (revD): the view is no card and has no tab title.
    assert!(!shows("Viewport"), "no \"Viewport\" tab title over the view");
    // #343: each setup owns its WCS, Stock, Machine, Post, Fixtures and Tool list rows; the kit row (#5952) paints its name, then its value.
    // #7697: no "Project tools" row - the Browser lists no tool; the tool
    // library window does.
    for row in ["Setups", "SETUP", "Stock", "Fixtures", "MODELS", "Block"] {
        assert!(shows(row), "the browser paints the {row:?} row");
    }
    assert!(shows_prefix("Operations", ""), "the setup's Operations row must show in the browser");
    for (name, value) in [("WCS", "G54"), ("Machine", ""), ("Post", ""), ("Tools in this setup", "")] {
        let value_shows = value.is_empty() || texts.iter().any(|(t, _)| t.contains(value));
        assert!(shows_prefix(name, "") && value_shows, "the setup's {name} row ({value:?}) must show in the browser");
    }
    assert!(shows_prefix("Contour1", ""), "the seed's operation row must show in the browser");
    assert!(shows("G54 \u{b7} Top front right"), "the view compass's caption names the WCS and the view");
    // View switches live behind the browser's View door now.
    assert!(h.query_by_label("View").is_some(), "browser View door");
    // Properties: the seed's page, its sections, and the draft law's
    // disabled Apply (nothing staged on a fresh frame).
    for label in ["Operation: Contour1", "Type: 2D Contour", "Tool and cutting data", "Geometry", "Heights", "Passes", "Lead in / Lead out", "Accuracy and output"] {
        assert!(h.query_by_label(label).is_some(), "property page must show {label:?}");
    }
    assert!(!disabled(h, "Generate"), "Generate is live on a valid op");
    assert!(disabled(h, "Apply"), "Apply waits for a staged edit");
    assert!(disabled(h, "Align WCS (3-2-1)"), "3-2-1 waits for three picks");
    // The status (#5955: a kit toast over the view) and the Debug info door.
    let status = h.state().state.status.clone();
    assert!(status.starts_with("generated Contour1"), "seed status: {status}");
    // #1696: the Report door stands beside it. The window it opens stays
    // closed by the next pin (no floating window open by default).
    assert!(h.get_by_label("Report an issue").rect().min.y > 600.0, "the Report door is on the status strip");
    assert!(shows_prefix(&status.chars().take(40).collect::<String>(), ""), "the status toast paints {status:?}");
    assert!(h.query_by_label("Debug info").is_some(), "the Debug info door");
    // Every floating surface is closed by default.
    let titled: Vec<_> = h
        .query_all_by_role(egui::accesskit::Role::Window)
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert!(titled.is_empty(), "no floating window may be open by default: {titled:?}");
    assert!(h.query_by_label("Shank diameter").is_none(), "the tool editor stays closed");
    // #561: no locate-in-fixture mate draft is armed by default.
    assert!(h.state().state.locate_pick.is_none(), "the locate picks start unarmed");
    assert!(h.query_by_label("Apply locate").is_none(), "the locate form is drawn only while armed");
    // #561 review: nor its turn row, its offset frame or its refusal line.
    for gone in ["Turn (deg)", "Offset (setup X / Y / Z)", "Not yet: "] {
        assert!(h.query_by_label_contains(gone).is_none(), "{gone} is drawn only while armed");
    }
}

/// `egui_app.png`'s intent in the dark house look.
#[test]
fn shell_structure_dark() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    harness.run_steps(3);
    assert_eq!(theme::current(), theme::Tokens::DARK, "the house look is dark");
    let fill = harness.ctx.global_style().visuals.panel_fill;
    assert_eq!(fill, theme::Tokens::DARK.ink, "egui's visuals follow the dark table");
    assert_shell_skeleton(&harness);
}

#[test]
fn shell_structure_model_group() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::ModelGroup(crate::state::ModelGroupAction::Create {
            label: None,
            members: vec!["Block".into()],
        }));
    harness.run_steps(5);
    for label in [
        "Model Group: ModelGroup1",
        "Stable key: ModelGroup1",
        "Rename group",
        "1 member(s)",
        "Add models…",
        "Delete group (keep models)",
    ] {
        assert!(
            harness.query_by_label(label).is_some(),
            "model-group page has {label:?}"
        );
    }
    let texts = painted(&harness);
    assert!(
        texts.iter().any(|(text, _)| text == "ModelGroup1"),
        "the Browser paints the group label",
    );
    assert!(
        texts.iter().any(|(text, _)| text == "Block"),
        "the expanded group paints its member",
    );
}

/// `egui_app_light.png`'s intent: the light column lands through the
/// switcher's door (the world's `ThemeRef`, synced on the frame edge),
/// reads (contrast law), and moves no widget out of the skeleton.
#[test]
fn shell_structure_light() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    theme_set(&mut harness.state_mut().state.session_prefs, &ThemeRef::Named("light".to_owned()));
    harness.run_steps(3);
    let light = theme::current();
    let fill = harness.ctx.global_style().visuals.panel_fill;
    // Restore before asserting, so a failure cannot leave the shared
    // table light for the next test that takes the lock.
    let skeleton = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        assert_shell_skeleton(&harness);
    }));
    theme_set(&mut harness.state_mut().state.session_prefs, &ThemeRef::Dark);
    harness.run_steps(1);
    assert_eq!(light, theme::Tokens::LIGHT, "the frame-edge sync rode the world's reference");
    assert_eq!(contrast::readable(&light), None, "the light table reads");
    assert_eq!(fill, theme::Tokens::LIGHT.ink, "egui's visuals follow the light table");
    if let Err(e) = skeleton {
        std::panic::resume_unwind(e);
    }
}

/// The release-lane goldens `settings_appearance_en.png` /
/// `settings_appearance_zh.png`'s intent (cut lane, #255): the Settings window
/// opens on Appearance with the language row, reading `English` in the source
/// language and `简体中文` (the CJK face's glyphs) once the language is
/// switched - a text swap, not a second window.
#[test]
fn settings_appearance_language_structure() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_role_and_label(egui::accesskit::Role::Button, crate::egui_app::settings_drop::SETTINGS).click();
    harness.run_steps(4);
    harness.run_steps(2);
    let texts = painted(&harness);
    assert!(texts.iter().any(|(t, _)| t == "English"), "the row reads English: {texts:?}");
    camcraft_i18n::set_lang(camcraft_i18n::Lang::ZhCn);
    harness.run_steps(2);
    let texts = painted(&harness);
    assert!(texts.iter().any(|(t, _)| t == "简体中文"), "the row reads 简体中文: {texts:?}");
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
    harness.run_steps(1);
}

/// #2397: `egui_tool_editor.png`'s intent, split in two. Properties keeps
/// the tool (#3930: as a read-only summary); one floating window over the
/// dock is the tool shape editor - titled by the tool, the Body / Profile
/// tabs at its top (#3930: the holder library is the tool library
/// window's), Close at its foot.
#[test]
fn tool_editor_structure() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Tool("EM-0600-4FL".to_owned());
    harness.run();
    harness.run();
    // Properties states the settings; it has no editable surface (#3930).
    assert!(harness.query_by_label("Diameter").is_some(), "Properties states the diameter");
    assert_eq!(
        harness
            .get_by_role_and_label(egui::accesskit::Role::Pane, "Properties")
            .query_all_by_role(egui::accesskit::Role::SpinButton)
            .count(),
        0,
        "the summary has no number field"
    );
    assert!(
        harness
            .query_all_by_role(egui::accesskit::Role::Window)
            .all(|n| n.accesskit_node().label().as_deref() != Some("Tool: EM-0600-4FL")),
        "the old combined tool editor is gone"
    );
    crate::actions::open_tool_shape_editor(&mut harness.state_mut().state, "EM-0600-4FL");
    harness.run_steps(3);
    let win = harness
        .query_all_by_role(egui::accesskit::Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Tool shape: EM-0600-4FL"))
        .expect("the shape editor window is titled by the tool");
    let wr = win.rect();
    // The window owns the shape surface: the Body / Profile tabs, then
    // Close. The holder pick is not here (#3930).
    for label in ["Body", "Profile"] {
        assert!(win.query_by_label(label).is_some(), "the shape window shows {label:?}");
    }
    for label in ["Apply holder", "Holder gauge length"] {
        assert!(win.query_by_label(label).is_none(), "the shape window has no {label:?}");
    }
    assert!(
        win.query_all_by_label("Diameter").next().is_none(),
        "the settings do not stand in the shape window"
    );
    // The summary stays on the page behind it.
    assert!(harness.query_by_label("Shank diameter").is_some(), "Properties keeps the summary");
    assert!(
        wr.min.x > 0.0 && wr.max.x < 1280.0 && wr.min.y > 0.0 && wr.max.y <= 720.0,
        "the editor floats inside the shell: {wr:?}"
    );
}

/// #93 slice 3: the Draw cutter view's parameters stand in the shape
/// window under the tabs, in the order the tool is drawn (cutter, flutes,
/// shank), above Apply cutter.
#[test]
fn tool_cutter_params_structure() {
    let mut harness = shell_harness();
    harness.run();
    crate::actions::open_tool_shape_editor(&mut harness.state_mut().state, "EM-0600-4FL");
    harness.run_steps(2);
    harness.get_by_label("Profile").click();
    harness.run();
    harness.get_by_label("Draw cutter").click();
    harness.run_steps(2);
    let win = harness
        .query_all_by_role(egui::accesskit::Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Tool shape: EM-0600-4FL"))
        .expect("the shape editor window");
    let mut last_y = f32::MIN;
    for label in ["cutter Ø", "flutes", "shank Ø", "Neck", "Apply cutter"] {
        let r = win.get_by_label(label).rect();
        assert!(r.center().y > last_y, "{label:?} must follow the row above it");
        last_y = r.center().y;
    }
    assert!(win.get_by_label("shank length").rect().min.x > win.get_by_label("shank Ø").rect().max.x, "shank length beside shank Ø");
}

/// #771: a setup's own page carries the orientation section - two
/// dropdowns ("Plane orientation" and "Orientation point"), each
/// expanding its method's controls below it. The default method is
/// Axes (#769's rows); the face (#330), points (#555) and manual
/// (#326) rows stay behind their dropdown entries, each still drawn
/// verbatim by its own row function (their content is pinned by the
/// row-direct suites). The origin side shows the model box reading.
#[test]
fn setup_page_alignment_rows_structure() {
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.drain_actions();
        crate::actions::target(st, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
    }
    h.run_steps(3);
    // #771: the two dropdowns head the section, the plane one on
    // Axes by default.
    let plane_combo = h
        .get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("Axes"))
        .rect();
    let point_combo = h
        .get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("From model box"))
        .rect();
    assert!(plane_combo.min.y < point_combo.min.y, "the plane dropdown heads the section, the point dropdown follows");
    // The axes rows (#769) are the default expansion: every option on
    // screen, nothing armed, Apply hidden until an axis is picked.
    let axes = h.query_by_label_contains("Part axes - pick an edge or two points").expect("the axes rows show");
    assert!(plane_combo.max.y < axes.rect().min.y, "the axes rows expand under the dropdown");
    for label in ["+Y by Edge", "+Y by Two points", "Pick +Y edge", "Flip +Y", "+X by Edge", "+X by Two points", "Pick +X edge", "Flip +X"] {
        assert!(h.query_by_label(label).is_some(), "the axes rows must show {label:?}");
        assert!(!disabled(&h, label), "{label:?} is live");
    }
    assert!(h.query_by_label("Apply axes").is_none(), "Apply waits for an axis pick");
    assert!(h.state().state.axis_pick.is_none(), "nothing is armed by drawing the page");
    // The other methods stay behind their dropdown entries: the face
    // row (#330), the points row (#555) and the manual picker's turn
    // (#326/#606) are not drawn while Axes is selected.
    assert!(h.query_by_label_contains("Lay on a plane - pick a face").is_none(), "the face row waits behind the dropdown");
    assert!(h.query_by_label_contains("Lay on a plane - pick three points").is_none(), "the points row waits behind the dropdown");
    assert!(
        h.query_all_by_label_contains("Turn")
            .all(|n| n.accesskit_node().role() == egui::accesskit::Role::Tab),
        "the manual picker waits behind the dropdown"
    );
    // The origin side shows the model box reading: the box point combo
    // and Place origin, with the box readout beside it.
    assert!(point_combo.max.y < h.get_by_label("Place origin").rect().min.y, "the origin controls expand under the dropdown");
    assert!(h.query_by_label_contains("there is no model to read a box from").is_some(), "the box readout says when there is no model yet");
    // #330 (reopened), #606: short lines, so every option lies inside the
    // narrow properties pane - not merely on screen: one long row ran
    // Flip, the level box and the pick buttons past the pane's right edge,
    // and a control clipped at that edge is out of reach even where the
    // window still has pixels. The pane is the dock leaf's tab body.
    let pane = h
        .state()
        .dock
        .body_of(&Tab::Properties)
        .expect("the properties leaf");
    assert!(pane.width() > 100.0 && pane.width() < 640.0, "the pane is the narrow right leaf: {pane:?}");
    for label in ["+Y by Two points", "Pick +Y edge", "Flip +Y", "+X by Two points", "Pick +X edge", "Flip +X", "Place origin"] {
        h.get_by_label(label).scroll_to_me(); h.run_steps(4); // #6570: kit rows are taller, the page scrolls
        let r = h.get_by_label(label).rect();
        assert!(pane.contains_rect(r), "{label:?} lies inside the properties pane {pane:?}: {r:?}");
    }
    h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("corner")).scroll_to_me(); h.run_steps(4);
    let corner = h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("corner")).rect();
    assert!(pane.contains_rect(corner), "the box point combo lies inside the pane: {corner:?}");
    assert!(h.state().state.points_pick.is_none(), "nothing is armed by drawing the page");
    assert!(h.state().state.cylinder_pick.is_none() && h.state().state.origin_pick.is_none(), "no #771 draft is armed by drawing the page");
    // #1648: the work-offset combo moved to the WCS page (one_wcs.rs pins
    // it, worded "Work offset n (NAME)", #931); the Setup page has none.
    let wcs = |v: &str| h.query_all_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some(v)).count();
    assert_eq!(wcs("Work offset 1 (G54)"), 0, "the Settings page has no work-offset combo (#1648)");
    assert_eq!(wcs("G54"), 0, "no bare word in the combo");
}

/// #535: the machine editor of a wire EDM stands the wire section in
/// its order - keys, codes, conditions - with every absent value saying
/// "not stated", and the spindle / tooling / coolant groups gone.
#[test]
fn wire_machine_editor_structure() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    harness.run();
    let mut m = camcraft_app::machine::parse_mch(include_str!("../../../../app/tests/edm/wire-iso-fixture.mch")).expect("fixture");
    m.edm = None;
    m.edm_codes.clear();
    harness.state_mut().state.machine_editor =
        Some(crate::egui_app::machine_editor::MachineEditor { path: "wire.mch".to_owned(), machine: m });
    harness.run_steps(3);
    let mut last_y = f32::MIN;
    for label in ["Wire keys", "EDM codes (the control's words)", "Conditions"] {
        let y = harness.get_by_label(label).rect().center().y;
        assert!(y > last_y, "{label:?} must follow the section above it");
        last_y = y;
    }
    for label in ["lower guide Z", "upper guide Z", "max taper (deg)", "code condition", "code comp_off", "code thread", "code cut", "code tip_disposal"] {
        assert!(harness.query_by_label(label).is_some(), "{label:?} row is drawn");
    }
    assert!(harness.query_all_by_label("not stated").count() >= 8, "absent values say so");
    for gone in ["Spindle (rpm)", "Tooling", "Coolants"] {
        assert!(harness.query_by_label(gone).is_none(), "{gone:?} has no place on a wire EDM");
    }
}

/// #1031: a lathe setup's Settings page carries the "Workholding max rpm"
/// row (a value, Apply, and Clear once a limit is stated); Apply lands one
/// undoable `SetSetupWorkholdingRpm`. A mill setup shows no row.
#[test]
fn setup_page_workholding_rpm_row_structure() {
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 1600.0)) // the row sits at the page's foot
        .build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.drain_actions();
        crate::actions::target(st, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
    }
    h.run_steps(3);
    let row = crate::egui_app::setup_workholding_row::ROW_LABEL.trim();
    assert!(h.query_by_label_contains(row).is_none(), "a mill setup has no chuck rating row");
    {
        let st = &mut h.state_mut().state;
        let lathe = camcraft_app::machine::Machine { kind: Some("lathe".into()), ..Default::default() };
        let load = camcraft_app::commands::LoadMachine::new(&st.world, "lathe.mch".into(), Some(lathe));
        st.history.execute(&st.world, load.expect("a lathe"));
    }
    h.run_steps(3);
    assert!(h.query_by_label_contains(row).is_some(), "a lathe setup shows the row");
    assert!(h.query_by_label_contains("No workholding limit stated").is_some());
    assert!(h.query_by_label("Clear rpm").is_none(), "nothing to clear yet");
    assert!(!disabled(&h, "Apply rpm"), "Apply is live");
    h.get_by_label("Apply rpm").click();
    h.run_steps(3);
    let world = &h.state().state.world;
    assert_eq!(camcraft_app::setup_workholding::of(world, Some("Setup1")), Some(2000.0), "the row's default, applied: {}", h.state().state.status);
    assert!(h.query_by_label_contains("Stated: 2000 rpm").is_some());
    assert!(h.query_by_label("Clear rpm").is_some_and(|n| !n.accesskit_node().is_disabled()), "Clear shows once stated");
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world), "one undo step");
    assert_eq!(camcraft_app::setup_workholding::of(&st.world, Some("Setup1")), None);
}

/// #948: at the default 1280 px window every ribbon button reads whole
/// (no elided galley, the "Milli..." clash gone: the four section doors
/// say four different things), and the group captions are painted again
/// under the cells they name. Text and coarse placement only.
#[test]
fn ribbon_labels_whole_and_captions_painted() {
    let _g = snapshot_guard();
    // #5889: the button labels paint from an 800-point window.
    let mut h = Harness::builder().with_size(Vec2::new(1920.0, 1080.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    // (text, top-left, elided) of every painted galley, in paint order.
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2, bool)>) {
        match shape {
            egui::Shape::Text(t) => {
                out.push((t.galley.text().to_owned(), t.pos, t.galley.elided));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    // #5500: each workflow tab shows its own groups; check two of them.
    use crate::ribbon_tabs::WorkTab;
    let tabs: [(WorkTab, &[&str], &[&str]); 2] = [
        (
            WorkTab::Setup,
            &["New", "Model", "Open", "Save", "Save As", "Setups", "Stock", "Origin", "Tools", "Undo", "Redo", "Panels", "Theme"],
            &["File", "Setup", "Edit", "View"],
        ),
        (
            WorkTab::Ops(camcraft_app::operation::Section::Mill2D),
            &["Face", "Contour", "Pocket", "Generate", "Regenerate stale", "Regenerate all", "Delete", "Frame", "Paths"],
            &["Create", "Toolpath", "Inspect", "Output"],
        ),
    ];
    for (tab, words, captions) in tabs {
        panes::select_tab(&mut h.state_mut().state, tab);
        h.run_steps(2);
        let mut all = Vec::new();
        for s in &h.output().shapes {
            walk(&s.shape, &mut all);
        }
        let tab_y = at(&painted(&h), "Browser").y;
        let ribbon: Vec<_> = all.iter().filter(|(_, p, _)| p.y < tab_y).cloned().collect();
        assert!(!ribbon.is_empty(), "the ribbon paints text");
        for (t, _, elided) in &ribbon {
            assert!(!elided, "{tab:?}: ribbon text {t:?} is elided at 1920 px");
        }
        // Every button is identifiable: each cell word once.
        for w in words {
            let n = ribbon.iter().filter(|(t, _, _)| t.replace('\n', " ") == *w).count();
            assert_eq!(n, 1, "{tab:?}: ribbon button {w:?} must be painted exactly once, found {n}");
        }
        // The group names stand under the cells, left to right.
        let caps: Vec<(&str, egui::Pos2)> = captions
            .iter()
            .map(|c| match ribbon.iter().rev().find(|(t, _, _)| t == c) {
                Some((_, p, _)) => (*c, *p),
                None => panic!("{tab:?}: caption {c:?} missing; ribbon: {ribbon:?}"),
            })
            .collect();
        let first_y = ribbon.iter().find(|(t, _, _)| t == words[0]).map(|(_, p, _)| p.y).unwrap_or(0.0);
        for (c, p) in &caps {
            assert!(p.y > first_y, "{tab:?}: caption {c:?} sits under the cell labels");
        }
        for pair in caps.windows(2) {
            assert!(pair[0].1.x < pair[1].1.x, "{tab:?}: captions run left to right: {pair:?}");
        }
    }
}

/// #645 re-review: the structural both-states check for the "Show origin
/// names" switch. The seeded document's G54 offset sits at world zero and
/// its triad carries the name row; while the switch is on (the #727
/// default) the painted frame shows that name inside the viewport and
/// the checkbox click drops it. The big `X`/`Y`/`Z` letters and the
/// triad's strokes ignore the switch. `view_names.rs` drives the same
/// checkbox through State and the view file; this pins what the shell
/// paints. The properties pane's WCS row also reads "G54", so the
/// painted probe stays inside the viewport, as the view-cube check does.
/// The re-review also pins the checkbox's AccessKit checked state, in
/// both states: `toggled()` is AccessKit 0.24's name for it. #4494: the
/// switch is in the Settings window's Graphics section now.
#[test]
fn origin_names_paint_on_and_quiet_off_letters_and_lines_always() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    // Redirect the at-once persist away from the real user's view.json -
    // the flip would otherwise write it out of this test process.
    let d = std::env::temp_dir().join(format!(
        "camcraft-view-structural-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    h.state_mut().state.view_store = Some(d.join("view.json"));
    // On: the painted frame shows the offset's name row in the viewport,
    // and the shared projection law agrees.
    h.run_steps(2);
    let texts = painted(&h);
    // #5229: the view has no tab title; its room is the seam's.
    let v = h.state().dock.rect_of(&Tab::Viewport).expect("the view").left();
    let p = at(&texts, "Properties").x;
    let in_viewport = |(t, q): &(String, egui::Pos2)| t == "G54" && q.x > v && q.x < p;
    let letters = |labels: &[([f32; 2], [f32; 3], String)]| -> Vec<String> {
        labels
            .iter()
            .filter(|(_, _, t)| interact::is_axis_label(t))
            .map(|(_, _, t)| t.clone())
            .collect()
    };
    let (segs_on, letters_on) = {
        let st = &h.state().state;
        assert!(st.show_gizmo_names, "the #727 default is on");
        let labels = interact::overlay_labels(st, 1.0);
        assert!(
            labels.iter().any(|(_, _, t)| t == "G54"),
            "on: the offset's name is in the labels: {labels:?}"
        );
        assert!(
            texts.iter().any(in_viewport),
            "on: the name row is painted in the viewport"
        );
        let segs = interact::gizmo_segments(st, 1.0);
        assert!(!segs.is_empty(), "the triad's strokes draw");
        (segs.len(), letters(&labels))
    };

    // Off: click the switch; letters and lines stay, the name row goes.
    let names = crate::egui_app::settings_moved::SHOW_ORIGIN_NAMES;
    crate::egui_app::settings_window::open_at(&mut h.state_mut().state, crate::egui_app::settings_window::Section::Graphics);
    h.run_steps(4);
    assert_eq!(
        super::settings_window::row_check(&h, names).accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True),
        "the checkbox reads checked in the default state"
    );
    h.get_by_label(names).click();
    h.run_steps(2);
    assert!(!h.state().state.show_gizmo_names, "the click flipped the flag");
    assert_eq!(
        super::settings_window::row_check(&h, names).accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False),
        "the checkbox reads unchecked after the click"
    );
    h.state_mut().state.settings.open = false;
    h.run_steps(2);
    let texts = painted(&h);
    let st = &h.state().state;
    let labels = interact::overlay_labels(st, 1.0);
    assert!(
        labels.iter().all(|(_, _, t)| t != "G54"),
        "off: no name row anywhere: {labels:?}"
    );
    assert!(
        !texts.iter().any(in_viewport),
        "off: the painted viewport no longer shows the name row"
    );
    assert_eq!(letters(&labels), letters_on, "the letters survive untouched");
    assert_eq!(
        interact::gizmo_segments(st, 1.0).len(),
        segs_on,
        "the strokes ignore the switch"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// #1450: a file hovering the window puts the plain "Drop to import model"
/// hint over the viewport; without one the hint is absent.
#[test]
fn the_drop_hint_shows_only_while_a_file_hovers() {
    let mut h = shell_harness();
    h.run();
    assert!(!painted(&h).iter().any(|(t, _)| t == super::super::file_drop::HINT), "no hint at rest");
    h.input_mut().hovered_files.push(egui::HoveredFile::default());
    h.run_steps(2);
    let texts = painted(&h);
    let p = at(&texts, "Drop to import model");
    assert!(p.x > 0.0 && p.y > 0.0, "the hint sits over the viewport: {p:?}");
    h.input_mut().hovered_files.clear();
    h.run_steps(2);
    assert!(!painted(&h).iter().any(|(t, _)| t == super::super::file_drop::HINT), "the hint goes when the drag leaves");
}

#[path = "structural/browser_file_menus.rs"]
mod browser_file_menus;
