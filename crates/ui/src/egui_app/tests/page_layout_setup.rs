//! #1953: the named layout checks of the setup pages (Setups, Settings,
//! Machine, Post, Fixtures, Tool list), split out of `page_layout.rs` (the
//! 400-line limit). Same page law: `assert_page_layout`, and the #6191
//! fit rule: `assert_page_reachable`.
//! Gate map: covers ui::egui_app::pages (setup pages).
//! Provenance: our own page law over the egui_kittest AccessKit tree; no
//! HSMWorks material involved.

use super::fit_rule::assert_page_reachable;
use super::page_layout::{assert_page_layout, page};
use super::*;
use crate::state::SetupPage;

#[test]
fn layout_page_setups() {
    let _g = snapshot_guard();
    let mut h = page(UiTarget::Setups);
    assert_page_layout(&h, "Setups", &["Setup1", "Carry stock and WCS over", "Guided setup…", "Export setup sheets…"]);
    assert_page_reachable(&mut h, "Setups", &["Guided setup…", "Export setup sheets…"]);
}

#[test]
fn layout_page_setup_settings() {
    let _g = snapshot_guard();
    let mut h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    assert_page_layout(&h, "Setup settings", &["Its own stock (the Stock node)", "+Y by Edge", "+X by Edge", "Place origin"]);
    assert_page_reachable(&mut h, "Setup settings", &["Place origin"]);
}

// #6570: the setup's machine page is in the Machines window; its layout
// test is `machines_window::layout_window_machines_setup`.

#[test]
fn layout_page_setup_post() {
    let _g = snapshot_guard();
    // #6571: the Post node opens the Post process window; its layout check is
    // `post_process_window::layout_window_post_setup`. Properties shows one line.
    let mut h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.state_mut().state.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Post);
    h.run_steps(3);
    assert_page_layout(&h, "Setup post", &[crate::egui_app::post_process_window::IN_WINDOW]);
}

#[test]
fn layout_page_setup_fixtures() {
    let _g = snapshot_guard();
    let mut h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures));
    assert_page_layout(&h, "Setup fixtures", &["Import fixture…", "Add built-in vise…", "Add accessory…", "Add fixture plate…"]);
    assert_page_reachable(&mut h, "Setup fixtures", &["Import fixture…", "Add fixture plate…"]);
}

#[test]
fn layout_page_setup_tools() {
    let _g = snapshot_guard();
    let mut h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Tools));
    assert_page_layout(&h, "Setup tool list", &["Tools in this setup", "Export tool list…", "Export setup sheets…"]);
    assert_page_reachable(&mut h, "Setup tool list", &["Export tool list…", "Export setup sheets…"]);
}

#[test]
fn part_in_spindle_rows_and_ribbon_gating_on_mill_setup() {
    use camcraft_app::machine::Kind;
    use camcraft_app::operation::{Family, KindInfo, OpType};
    use camcraft_app::part_in_spindle;

    let _g = snapshot_guard();
    let mut h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    h.state_mut().state.session_prefs.library.show_machine_type = true; // 43c: the button is a preference
    assert!(h.query_by_label("Part in spindle").is_some());
    assert!(h.query_by_label("Length offset register (H)").is_some());
    assert!(h.query_by_label("Collet stick-out").is_some());
    assert!(h.query_by_label("Collet outer diameter").is_some());

    h.state_mut().state.pending.push_back(crate::state::CommandKind::DeleteOperation("Contour1".into()));
    h.state_mut().state.drain_actions();
    h.run();

    assert_page_reachable(&mut h, "Setup settings", &["Apply part in spindle"]);
    h.get_by_label("Apply part in spindle").click();
    h.run();
    h.state_mut().state.drain_actions();
    h.run();
    let status = h.state().state.status.clone();
    assert!(
        part_in_spindle::active(&h.state().state.world, Some("Setup1")),
        "part_in_spindle not active; status={status:?}"
    );
    assert!(h.query_by_label("Clear part in spindle").is_some());
    assert!(h.query_by_label("Table stations").is_some());
    assert!(h.query_by_label("Set station").is_some());

    // Machine mode button keeps the machine identity ("Milling"), while
    // ribbon/menu work_kind resolves to Lathe, admitting Turning + Drill and hiding milling.
    assert!(h.query_by_label("Machine mode: Milling").is_some());
    assert!(h.query_by_label("Machine mode: Turning").is_none());
    let wk = part_in_spindle::active_work_kind(&h.state().state.world);
    assert_eq!(wk, Kind::Lathe);
    let row: Vec<&str> = super::ribbon_kit_row::drawn(&h).groups.iter().map(|g| g.title).collect();
    assert_eq!(row, ["Setup", "Turning", "Drill", "Run"], "the row of a part in the spindle is the lathe's");
    let drill = KindInfo::ALL.iter().find(|k| k.ty == OpType::Drill).expect("drill");
    let contour = KindInfo::ALL.iter().find(|k| k.ty == OpType::Contour).expect("contour");
    let turn = KindInfo::ALL.iter().find(|k| k.family() == Family::Turn).expect("turn");
    assert!(drill.admits(wk));
    assert!(turn.admits(wk));
    assert!(!contour.admits(wk));
}

fn wcs_evidence(h: &mut Harness<'static, ShellUi>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_6645_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        let _ = std::fs::create_dir_all(&dir);
        let path = std::path::PathBuf::from(dir).join(format!("{name}.png"));
        h.render().expect("render WCS shell").save(path).expect("save WCS evidence");
    }
}

/// #6645: on the WCS page inside the full shell, "Probe work offset" sits
/// under Work offset, toggles a leading ProbeWCS1 operation in Setup1, and
/// undoes cleanly (optional PNG renders via `CAMCRAFT_6645_EVIDENCE_DIR`).
#[test]
fn layout_page_wcs_probe_work_offset() {
    use camcraft_app::commands::SetSetupProbeWorkOffset;

    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 860.0))
        .build_ui_state(frame, ShellUi::seeded());
    rack(&mut h.state_mut().state, &["PRB-0400"]);
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Wcs);
    h.run_steps(4);

    assert!(h.query_by_label("Probe work offset").is_some());
    assert!(!SetSetupProbeWorkOffset::is_enabled(&h.state().state.world, Some("Setup1")));
    h.get_by_label("Probe work offset").scroll_to_me();
    h.run_steps(3);
    wcs_evidence(&mut h, "after-unchecked");

    h.get_by_label("Probe work offset").click();
    h.run_steps(4);
    assert!(SetSetupProbeWorkOffset::is_enabled(&h.state().state.world, Some("Setup1")));
    let names: Vec<String> = camcraft_app::setup::operation_order(&h.state().state.world)
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    assert_eq!(names.first().map(String::as_str), Some("ProbeWCS1"), "{names:?}");
    wcs_evidence(&mut h, "after-checked");

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(!SetSetupProbeWorkOffset::is_enabled(&h.state().state.world, Some("Setup1")));
}
