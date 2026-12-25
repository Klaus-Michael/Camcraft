//! #7382: the Tools and import page's "DEBUGGING V2 PATHS" row. Its label,
//! role and state; Cancel puts it back; OK keeps it in `prefs.json` (never
//! in the project), a restart reads it back, Restore page defaults turns it
//! off; and a generate with it on refuses by name what V2 does not plan - no
//! silent v1 - while off generates as before, with no restart between.
//! Provenance: our own tests over our own row; no vendor material.

use camcraft_app::operation::{OpStatus, planner_choice};

use super::*;
use crate::egui_app::settings_planner::{self as planner, DEBUG_V2_PATHS};

#[test]
fn the_v2_paths_row_is_a_check_box_that_is_off_and_live() {
    assert_eq!(planner_choice::planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it for this pin");
    let dir = temp_dir("planner-row");
    let h = open_on(&dir, Section::Tools);
    assert!(h.query_by_label(DEBUG_V2_PATHS).is_some(), "the exact label shows");
    let check = super::row_check(&h, DEBUG_V2_PATHS);
    let node = check.accesskit_node();
    assert_eq!(node.role(), Role::CheckBox);
    assert_eq!(node.toggled(), Some(Toggled::False), "off = v1, the default");
    assert!(!node.is_disabled(), "no override: the person's control");
}

#[test]
fn the_v2_paths_row_flips_and_cancel_restores_it() {
    let dir = temp_dir("planner-row-cancel");
    let mut h = open_on(&dir, Section::Tools);
    super::row_check(&h, DEBUG_V2_PATHS).click_accesskit();
    h.run_steps(3);
    assert!(h.state().state.debug_v2_paths, "on at once");
    assert!(planner_choice::planner_choice(&h.state().state.world), "the next generate reads v2");
    super::press(&mut h, settings::CANCEL);
    assert!(!h.state().state.debug_v2_paths, "Cancel puts it back");
    assert!(!planner_choice::planner_choice(&h.state().state.world), "and the world follows");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
}

#[test]
fn the_v2_paths_row_is_kept_on_ok_never_in_the_project_and_reset_turns_it_off() {
    let dir = temp_dir("planner-row-ok");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Tools);
    let project = camcraft_app::project::save_text(&h.state().state.world).expect("project text");
    super::row_check(&h, DEBUG_V2_PATHS).click_accesskit();
    h.run_steps(3);
    assert!(!prefs::load(&file).0.debug_v2_paths, "held until OK");
    super::press(&mut h, settings::OK);
    assert!(prefs::load(&file).0.debug_v2_paths, "OK keeps it in prefs.json");
    let now = camcraft_app::project::save_text(&h.state().state.world).expect("project text");
    assert_eq!(now, project, "the project file does not hold it");
    let mut h = open_on(&dir, Section::Tools);
    assert!(h.state().state.debug_v2_paths, "read back at the next start");
    super::press(&mut h, settings::RESET);
    assert!(!h.state().state.debug_v2_paths, "the page default is off (v1)");
    super::press(&mut h, settings::OK);
    assert!(!prefs::load(&file).0.debug_v2_paths);
}

#[test]
fn a_generate_with_v2_on_refuses_by_name_and_off_generates_again() {
    let mut shell = ShellUi::seeded();
    let st = &mut shell.state;
    st.gen_jobs.background = false;
    planner::set_debug_v2_paths(st, true);
    st.generate_now_or_queue("Contour1".into());
    let (_, why) = st.feedback.clone().expect("the refusal shows in the diagnostics");
    // #7785: V2 plans 2D Contour, outside too (#7775) and with the Linear
    // lead of the seeded op (#8182). No operation ahead of it roughs the
    // wall, so V2 refuses it by name and with the switch to turn off.
    assert!(why.contains("V2 contour needs the wall roughed first") && why.contains(DEBUG_V2_PATHS), "{why}");
    assert_eq!(status(st), OpStatus::Failed, "no path from v1 in silence");
    planner::set_debug_v2_paths(st, false);
    st.generate_now_or_queue("Contour1".into());
    assert_eq!(status(st), OpStatus::Ok, "v1 again at the next generate, no restart");
}

fn status(st: &crate::state::State) -> OpStatus {
    let e = camcraft_app::model::find_by_name(&st.world, "Contour1").expect("seed operation");
    camcraft_app::operation::status_of(&st.world, &e)
}

#[test]
fn the_op_graph_row_is_off_by_default_cancel_restores_it_and_ok_keeps_it() {
    use crate::egui_app::settings_planner::DEBUG_OP_GRAPH;
    let dir = temp_dir("op-graph-row");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Tools);
    let node = super::row_check(&h, DEBUG_OP_GRAPH);
    assert_eq!(node.accesskit_node().role(), Role::CheckBox);
    assert_eq!(node.accesskit_node().toggled(), Some(Toggled::False), "off by default");
    super::row_check(&h, DEBUG_OP_GRAPH).click_accesskit();
    h.run_steps(3);
    assert!(h.state().state.debug_op_graph);
    super::press(&mut h, settings::CANCEL);
    assert!(!h.state().state.debug_op_graph, "Cancel puts it back");
    let mut h = open_on(&dir, Section::Tools);
    super::row_check(&h, DEBUG_OP_GRAPH).click_accesskit();
    h.run_steps(3);
    super::press(&mut h, settings::OK);
    assert!(prefs::load(&file).0.debug_op_graph, "OK keeps it in prefs.json");
}
