//! Pinning tests for #1988: ribbon cells, the machine type list, and
//! dropdown rows expose AccessKit nodes (`Button`, `MenuItem`) by label.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use camcraft_app::recent::RecentKind;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;

use super::*;

/// A harness `width` points wide.
fn wide(width: f32, sh: ShellUi) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(Vec2::new(width, 720.0)).build_ui_state(frame, sh);
    h.run();
    h
}

#[test]
fn ribbon_cells_expose_button_accesskit_nodes() {
    let mut h = wide(1366.0, ShellUi::seeded());
    let cells = [
        "Setup", "Tools", "Face", "Contour", "Pocket", "Drill", "Bore", "Thread", "3D Pocket", "3D Finish", "Probe", "More 2D operations",
        panes::GENERATE_NAME, panes::GENERATE_MENU_NAME, "Simulate", "Post",
    ];
    for label in cells {
        h.get_by_role_and_label(Role::Button, label);
    }
    for group in ["Setup", "2D", "Drill", "3D", "Probe", "Run"] {
        h.get_by_role_and_label(Role::Button, &panes::group_name(group));
    }
    assert!(!h.get_by_role_and_label(Role::Button, "Post").accesskit_node().is_disabled(), "Post starts enabled on seeded document");
    let sim = h.get_by_role_and_label(Role::Button, "Simulate");
    assert_eq!(sim.accesskit_node().toggled(), Some(Toggled::False));
    sim.click();
    h.run_steps(2);
    assert_eq!(h.get_by_role_and_label(Role::Button, "Simulate").accesskit_node().toggled(), Some(Toggled::True));
    // The ribbon has no tabs (flow slice 21).
    for tab in ["Setup", "2D", "3D", "Drill", "Simulate", "Post"] {
        assert!(h.query_by_role_and_label(Role::Tab, tab).is_none(), "no {tab} tab");
    }
}

#[test]
fn section_dropdown_rows_expose_menu_items() {
    // #5889: the group's label opens the list of all of its kinds.
    let mut h = wide(600.0, ShellUi::seeded());
    h.get_by_role_and_label(Role::Button, &panes::group_name("2D")).click();
    h.run_steps(2);
    let pocket = h.get_by_role_and_label(Role::MenuItem, "2D Pocket");
    assert!(!pocket.accesskit_node().is_disabled());
    pocket.click();
    h.run_steps(2);
    assert!(model::find_by_name(&h.state().state.world, "2D Pocket1").is_some());
}

#[test]
fn multiaxis_dropdown_lists_and_creates_rotary_flow() {
    let mut h = wide(1024.0, ShellUi::seeded());
    // The family stands on the ribbon of a machine with a rotary axis.
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine("Tilt-head 5-axis".to_owned()));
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
    h.get_by_role_and_label(Role::Button, &panes::group_name("Multi-axis")).click();
    h.run_steps(2);
    let flow = h.get_by_role_and_label(Role::MenuItem, "Rotary Flow");
    assert!(!flow.accesskit_node().is_disabled(), "the Multi-axis group lists Rotary Flow enabled");
    flow.click();
    h.run_steps(2);
    assert!(model::find_by_name(&h.state().state.world, "Rotary Flow1").is_some());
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
    // #5959: the list is the kit's menu popup; its rows are kit menu rows
    // (AccessKit role Button).
    super::menu_acts::open_flyout(&mut h, "File", crate::egui_app::recent_drop::OPEN_RECENT, (Role::Button, "Clear recent"));
    h.get_by_role_and_label(Role::Button, "kept.camproj");
    h.get_by_role_and_label(Role::Button, "Clear recent");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_machine_type_list_exposes_accesskit_nodes_and_switches() {
    let mut h = shell_harness();
    h.state_mut().state.session_prefs.library.show_machine_type = true; // 43c: the button is a preference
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
