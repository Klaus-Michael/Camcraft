//! Pinning tests for #1988: painted ribbon cells, workspace tabs, and
//! dropdown rows expose AccessKit nodes (`Button`, `MenuItem`) by label.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use camcraft_app::recent::RecentKind;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;

use super::*;

/// A harness of `width` points on `tab` (#5500: each tab shows its own cells).
fn on_tab(width: f32, tab: crate::ribbon_tabs::WorkTab, sh: ShellUi) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(Vec2::new(width, 720.0)).build_ui_state(frame, sh);
    h.run();
    panes::select_tab(&mut h.state_mut().state, tab);
    h.run_steps(2);
    h
}

#[test]
fn ribbon_cells_and_tabs_expose_button_accesskit_nodes() {
    use crate::ribbon_tabs::WorkTab;
    use camcraft_app::operation::Section;
    // Each tab's cells, as buttons (#5500).
    let tabs: [(WorkTab, &[&str]); 4] = [
        (
            WorkTab::Setup,
            &["New", "Model", "Open", "Save", "Save As", "Setups", "Stock", "Origin", "Tools", "Undo", "Redo", "Panels", "Theme"],
        ),
        (WorkTab::Ops(Section::Mill2D), &["Face", "Pocket", panes::GENERATE_NAME, "Delete", "Frame", "Paths", "Simulate", "Post"]),
        (WorkTab::Simulate, &["Simulate", "Deviate", "Paths", "Frame"]),
        (WorkTab::Post, &["Post", "Save", "Save As"]),
    ];
    for (tab, cells) in tabs {
        let h = on_tab(1366.0, tab, ShellUi::seeded());
        for label in cells {
            h.get_by_role_and_label(Role::Button, label);
        }
    }
    let mut h = on_tab(1280.0, WorkTab::Setup, ShellUi::seeded());
    assert!(
        h.get_by_role_and_label(Role::Button, "Redo").accesskit_node().is_disabled(),
        "Redo starts disabled with nothing undone"
    );
    panes::select_tab(&mut h.state_mut().state, WorkTab::Post);
    h.run_steps(2);
    assert!(
        !h.get_by_role_and_label(Role::Button, "Post").accesskit_node().is_disabled(),
        "Post starts enabled on seeded document"
    );
    panes::select_tab(&mut h.state_mut().state, WorkTab::Simulate);
    h.run_steps(2);
    let sim = h.get_by_role_and_label(Role::Button, "Simulate");
    assert_eq!(sim.accesskit_node().toggled(), Some(Toggled::False));
    sim.click();
    h.run_steps(2);
    assert_eq!(
        h.get_by_role_and_label(Role::Button, "Simulate").accesskit_node().toggled(),
        Some(Toggled::True)
    );
    // The workflow tabs are AccessKit tabs; the selected one says so.
    for tab in ["Setup", "2D", "3D", "Drill", "Probe", "Multi-axis", "Simulate", "Post"] {
        h.get_by_role_and_label(Role::Tab, tab);
    }
    assert_eq!(h.get_by_role_and_label(Role::Tab, "Simulate").accesskit_node().is_selected(), Some(true));
    assert_eq!(h.get_by_role_and_label(Role::Tab, "2D").accesskit_node().is_selected(), Some(false));
    // The machine mode is one button that names the running mode.
    h.get_by_role_and_label(Role::Button, &format!("{}: Milling", panes::MODE_NAME));
}

#[test]
fn section_dropdown_rows_expose_menu_items() {
    // #5889: on a 2D tab too narrow for its kinds, the Create group's
    // label opens the list of all of them.
    let mut h = on_tab(600.0, crate::ribbon_tabs::WorkTab::Ops(camcraft_app::operation::Section::Mill2D), ShellUi::seeded());
    h.get_by_role_and_label(Role::Button, &panes::group_name(panes::CREATE)).click();
    h.run_steps(2);
    let pocket = h.get_by_role_and_label(Role::MenuItem, "2D Pocket");
    assert!(!pocket.accesskit_node().is_disabled());
    pocket.click();
    h.run_steps(2);
    assert!(model::find_by_name(&h.state().state.world, "2D Pocket1").is_some());
}

#[test]
fn multiaxis_dropdown_lists_and_creates_rotary_flow() {
    let mut h = on_tab(1024.0, crate::ribbon_tabs::WorkTab::Ops(camcraft_app::operation::Section::MultiAxis), ShellUi::seeded());
    // The flow band cuts with a ball (#2826): seed one so the Create
    // cell is not dark - the tool law's own gate.
    let ball = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "BN-0600")
        .map(|(_, t)| t)
        .expect("the catalog's ball-nose entry");
    let st = h.state_mut();
    st.state
        .history
        .execute(&st.state.world, camcraft_app::commands::AddTool::new(&st.state.world, "BN-0600", ball).expect("tool"));
    h.run();
    h.get_by_role_and_label(Role::Button, &panes::group_name(panes::CREATE)).click();
    h.run_steps(2);
    let flow = h.get_by_role_and_label(Role::MenuItem, "Rotary Flow");
    assert!(!flow.accesskit_node().is_disabled(), "the Multi-axis group lists Rotary Flow enabled");
    flow.click();
    h.run_steps(2);
    assert!(model::find_by_name(&h.state().state.world, "Rotary Flow1").is_some());
}

#[test]
fn view_dropdown_rows_expose_menu_items() {
    let mut h = shell_harness();
    h.run();
    h.get_by_role_and_label(Role::Button, "Panels").click();
    h.run_steps(2);
    assert!(
        h.get_by_role_and_label(Role::MenuItem, "Viewport").accesskit_node().is_disabled(),
        "Viewport row is inert/disabled"
    );
    let browser = h.get_by_role_and_label(Role::MenuItem, "Browser");
    assert!(!browser.accesskit_node().is_disabled());
    assert_eq!(browser.accesskit_node().toggled(), Some(Toggled::True));
    h.get_by_role_and_label(Role::MenuItem, "Properties");
    assert!(h.query_by_role_and_label(Role::MenuItem, "Machines").is_none(), "#6570: no View row for the Machines window");
    h.get_by_role_and_label(Role::MenuItem, "AI Chat");
    h.get_by_role_and_label(Role::MenuItem, "Reset layout");
}

#[test]
fn theme_dropdown_rows_expose_their_state() {
    let mut h = shell_harness();
    h.run();
    h.get_by_role_and_label(Role::Button, "Theme").click();
    assert!(super::menu_acts::run_until(&mut h, |h| h.query_by_role_and_label(Role::CheckBox, "Dark").is_some()));
    // #5957: the kit's rows are check boxes (the current one on); the
    // door's "(current)" text is the check now.
    assert_eq!(h.get_by_role_and_label(Role::CheckBox, "Dark").accesskit_node().toggled(), Some(Toggled::True));
    assert_eq!(h.get_by_role_and_label(Role::CheckBox, "Light").accesskit_node().toggled(), Some(Toggled::False));
    h.get_by_role_and_label(Role::CheckBox, "Deuteranopia");
    h.get_by_role_and_label(Role::Button, "Browse\u{2026}");
}

#[test]
fn recent_dropdown_rows_expose_menu_items() {
    let d = std::env::temp_dir().join(format!("camcraft-ak-recent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::create_dir_all(&d);
    let p = d.join("kept.camproj");
    let mut other = State::new();
    world::seed(&mut other);
    other.save_project_path(p.clone());
    let mut h = shell_harness();
    h.state_mut().state.recent.add(RecentKind::Project, &p);
    h.run();
    h.get_by_role_and_label(Role::Button, "Open").click();
    h.run_steps(2);
    // #5959: the list is the kit's menu popup; its rows are kit menu rows
    // (AccessKit role Button).
    h.get_by_role_and_label(Role::Button, "kept.camproj");
    h.get_by_role_and_label(Role::Button, "Clear recent");
    h.get_by_role_and_label(Role::Button, "Browse…");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn workspace_tabs_expose_button_accesskit_nodes_and_switch() {
    let mut h = shell_harness();
    h.run();
    h.get_by_role_and_label(Role::Button, &format!("{}: Milling", panes::MODE_NAME)).click();
    h.run_steps(2);
    assert_eq!(h.get_by_role_and_label(Role::MenuItem, "Milling").accesskit_node().toggled(), Some(Toggled::True));
    h.get_by_role_and_label(Role::MenuItem, "Turning").click();
    h.run_steps(2);
    // #5489: the seeded Contour1 exists, so the tab asks first.
    assert_eq!(camcraft_app::machine::kind_of(&h.state().state.world), camcraft_app::machine::Kind::Mill);
    h.get_by_label("Switch machine mode");
    h.get_by_label("1 operation does not fit this machine: Contour1");
    h.get_by_label("Switch").click();
    h.run_steps(2);
    assert!(h.query_by_label("Switch machine mode").is_none(), "the prompt closes on its answer");
    assert_eq!(
        camcraft_app::machine::kind_of(&h.state().state.world),
        camcraft_app::machine::Kind::Lathe
    );
    h.get_by_role_and_label(Role::Button, &format!("{}: Turning", panes::MODE_NAME));
    assert!(h.query_all_by_role(Role::MenuItem).next().is_none(), "the list closes after a pick");
}
