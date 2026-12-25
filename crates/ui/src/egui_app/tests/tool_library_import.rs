//! #889: the Tool library page's "Import tool holders" toggle. #4494: it
//! stands in the Settings window's "Tools and import" section, and the
//! Import… menu links there. It is a checkbox, ticked by default; a
//! click flips the choice the import passes to `ImportTools` as its
//! `holders` parameter and writes it to the per-user preferences (never
//! the document or the history). Unticked, a library carrying a holder
//! body imports its tools bare; ticked, the body lands, and one undo
//! removes the import either way.
//! Provenance: our own page law over our own `camcraft-tools` format.
//!
//! Gate map (M4.4): covers ui::state (state_tool_library, state_prefs),
//! ui::egui_app::pages (tool_page), ui::egui_app::settings_moved.

use super::*;
use camcraft_app::commands::{AddTool, SetToolBody};
use camcraft_app::prefs::{self, FILE_NAME};
use camcraft_app::tool_library;
use egui::accesskit::Toggled;
use egui_kittest::kittest::NodeT;

const LABEL: &str = crate::egui_app::settings_moved::IMPORT_HOLDERS;
const LINK: &str = crate::egui_app::settings_moved::LINK_HOLDERS;
const IMPORT: &str = crate::egui_app::tool_library_dialog::list_header::IMPORT;
const TOOL: &str = "Lib6";

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-toollib-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    d
}

fn library_page() -> Harness<'static, ShellUi> {
    let mut harness = shell_harness();
    harness.run();
    crate::actions::target(&mut harness.state_mut().state, UiTarget::Tool(String::new()));
    harness.run();
    harness.run();
    harness
}

/// A library file holding one 6 mm end mill on a BT30 ER20 holder.
fn library_with_a_holder(dir: &std::path::Path) -> std::path::PathBuf {
    let w = camcraft_app::world::new_world();
    let mut h = camcraft_app::commands::History::default();
    let tool = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0600-4FL")
        .map(|(_, t)| t)
        .expect("catalog tool");
    h.execute(&w, AddTool::new(&w, TOOL, tool).expect("add"));
    h.execute(&w, SetToolBody::library(&w, TOOL, "BT30 ER20", None, None).expect("holder"));
    let path = dir.join("shop.camtools");
    std::fs::write(&path, tool_library::export_tool_library(&w).expect("export")).expect("write");
    path
}

fn has_body(state: &State) -> Option<bool> {
    model::find_by_name(&state.world, TOOL).map(|e| camcraft_app::tool_body::body_of(&state.world, &e).is_some())
}

#[test]
fn the_toggle_stands_on_the_page_ticked_and_is_remembered_per_user() {
    let mut harness = library_page();
    let store = temp_dir("pref").join(FILE_NAME);
    harness.state_mut().state.load_prefs_from(store.clone());
    harness.run();
    assert!(harness.query_by_label(IMPORT).is_some(), "the import button stands");
    // #4494: the Import… menu links to the choice in the Settings window.
    harness.get_by_label(IMPORT).click();
    harness.run();
    harness.run();
    assert!(harness.query_by_label(LABEL).is_none(), "the choice left the Import… menu");
    harness.get_by_label(LINK).click();
    harness.run_steps(4);
    assert!(harness.state().state.settings.open, "the link opens the Settings window");
    let dirty = harness.state().state.history.is_dirty();
    let node = super::settings_window::row_check(&harness, LABEL);
    assert_eq!(node.accesskit_node().toggled(), Some(Toggled::True), "ticked by default");
    harness.get_by_label(LABEL).click();
    harness.run();
    harness.run();
    assert_eq!(super::settings_window::row_check(&harness, LABEL).accesskit_node().toggled(), Some(Toggled::False));
    let st = &harness.state().state;
    assert!(!st.import_tool_holders);
    assert_eq!(st.history.is_dirty(), dirty, "a preference is not an unsaved change");
    super::settings_window::apply(&mut harness);
    let (saved, _) = prefs::load(&store);
    assert!(saved.skip_tool_holders, "written to the per-user file on Apply");
    let mut restarted = State::new();
    restarted.load_prefs_from(store);
    assert!(!restarted.import_tool_holders, "the choice survives a restart");
}

#[test]
fn the_import_menu_takes_keys_and_dismisses_on_a_document_change() {
    use camcraft_app::commands::ImportMode;
    use egui::accesskit::Role;
    use super::tool_library_editor::library_window;

    let mut h = library_page();
    let press = |h: &mut Harness<'static, ShellUi>, key| {
        h.key_press(key);
        h.run_steps(3);
    };
    library_window(&h).get_by_role_and_label(Role::Button, IMPORT).focus();
    h.run_steps(2);
    assert!(library_window(&h).get_by_role_and_label(Role::Button, IMPORT).is_focused());
    press(&mut h, Key::Space);
    assert!(h.query_by_label("Update same-named").is_some());
    press(&mut h, Key::Home);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().state.tool_import_mode, ImportMode::Update);
    assert!(h.query_by_label("Update same-named").is_some(), "picking a mode keeps the menu open");
    press(&mut h, Key::ArrowUp);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().state.tool_import_mode, ImportMode::Update, "Escape does not pick another mode");
    assert!(h.query_by_label("Update same-named").is_none());

    library_window(&h).get_by_role_and_label(Role::Button, IMPORT).focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert!(h.query_by_label("Update same-named").is_some(), "Enter reopens the menu");
    let version = h.state().state.doc_version;
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(3);
    assert_ne!(h.state().state.doc_version, version);
    assert!(h.query_by_label("Update same-named").is_none(), "the document change dismisses the menu");
    assert_eq!(h.state().state.tool_import_mode, ImportMode::Update);
}

#[test]
fn unticked_imports_bare_ticked_takes_the_holder_and_undo_restores() {
    let dir = temp_dir("import");
    let lib = library_with_a_holder(&dir);
    let mut state = State::new();
    state.import_tool_holders = false;
    state.import_tool_library_from(&lib);
    assert_eq!(has_body(&state), Some(false), "unticked: the tool arrives bare ({})", state.status);
    assert!(state.status.contains("not imported"), "the status names the left-out holder: {}", state.status);
    state.pending.push_back(CommandKind::Undo);
    state.drain_actions();
    assert_eq!(has_body(&state), None, "one undo removes the import");

    state.import_tool_holders = true;
    state.import_tool_library_from(&lib);
    assert_eq!(has_body(&state), Some(true), "ticked: the holder lands ({})", state.status);
    state.pending.push_back(CommandKind::Undo);
    state.drain_actions();
    assert_eq!(has_body(&state), None, "one undo removes tool and holder");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn state_imports_and_exports_pathpilot_csv_and_hurco_tcm_in_document_units() {
    use camcraft_app::commands::SetUnits;
    use camcraft_app::tool_numbers;
    use camcraft_app::units::Unit;

    let dir = temp_dir("tables");
    let csv = dir.join("pp.csv");
    std::fs::write(
        &csv,
        "Mill Tool Table,2026-11-18 - v1,This must be the first row - do not edit\r\n\
         Tool number,Description,Z offset,Diameter,Z offset wear,Diameter wear,Max RPM\r\n\
         1,endmill 1/4,0.0,0.2500000,0.0,0.0,0.0\r\n",
    )
    .expect("write csv");

    let mut state = State::new();
    state.history.execute(&state.world, SetUnits::new(&state.world, Unit::Inches).expect("inches"));
    state.import_tool_library_from(&csv);
    let e = model::find_by_name(&state.world, "endmill 1/4").expect("imported tool");
    let t = model::tool_of(&state.world, &e).expect("tool");
    assert!((t.diameter - 6.35).abs() < 1e-6, "inch CSV read as 6.35 mm: {}", t.diameter);
    assert_eq!(tool_numbers::number_of(&state.world, "endmill 1/4"), Some(1));

    let out_csv = dir.join("out.csv");
    state.export_tool_library_to(&out_csv);
    assert!(std::fs::read_to_string(&out_csv).expect("read").contains(",0.2500000,"));

    let out_tcm = dir.join("out.TCM");
    state.history.execute(&state.world, SetUnits::new(&state.world, Unit::Millimeters).expect("mm"));
    state.export_tool_library_to(&out_tcm);
    assert!(std::fs::read_to_string(&out_tcm).expect("read").contains("<Diameter>6.35</Diameter>"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #8116: a Hurco export of tools whose drawn holders state no gauge
/// length is refused, and the status line names the first tool of them.
/// No file is written; `.camtools` is the way out the refusal names.
#[test]
fn a_hurco_export_refuses_a_drawn_holder_and_names_the_tool_on_the_status_line() {
    use camcraft_app::spun::SpunPoint;
    let dir = temp_dir("gauge");
    let tcm = dir.join("drawn.TCM");
    let mut state = State::new();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool");
    let top = tool.flute_len + tool.shank_len;
    let drawn = vec![
        SpunPoint { z: top, r: 0.0, arc: 0.0 },
        SpunPoint { z: top, r: 10.0, arc: 0.0 },
        SpunPoint { z: top + 38.0, r: 10.0, arc: 0.0 },
        SpunPoint { z: top + 38.0, r: 0.0, arc: 0.0 },
    ];
    let names: Vec<String> = (1..=6).map(|i| format!("Drawn {i}")).collect();
    for name in &names {
        state.history.execute(&state.world, AddTool::new(&state.world, name, tool.clone()).expect("tool"));
        state.history.execute(&state.world, SetToolBody::spun(&state.world, name, Some(drawn.clone())).expect("drawn holder"));
    }
    state.export_tool_library_to(&tcm);
    let status: String = state.status.to_string();
    assert!(
        status.starts_with("tool library not exported: tool 'Drawn 1': its holder states no gauge length"),
        "{status}"
    );
    assert!(status.contains(".camtools"), "{status}");
    assert!(!tcm.exists(), "a refused export writes no file");
    let _ = std::fs::remove_dir_all(&dir);
}
