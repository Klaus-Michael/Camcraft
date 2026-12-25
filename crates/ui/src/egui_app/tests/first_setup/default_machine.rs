//! Default machine selection through the existing setup action.
//! Provenance: our own setup and machine library behavior (#6570).

use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, SelectPost, SetStock,
};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::{model, posting, project, setup, setup_mount, tools};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::{blank_harness, CommandKind, State, UiTarget};
use crate::egui_app::issues_card;
use crate::state::SetupPage;

mod notice_lifecycle;

const MACHINE: &str = "grblHAL 3-axis";
const SKIP_STATUS: &str = "Setup1 created. It has operations, so the default machine was not set.";

fn create(state: &mut State) {
    state.run(CommandKind::CreateSetup { name: None, datum_from: None });
}

fn fresh_state() -> State {
    let mut state = State::new();
    state.machines_pane.user_dir = Some(None);
    state
}

#[test]
fn create_first_setup_shows_the_default_on_its_settings_page() {
    let mut h = blank_harness();
    let path = posting::builtin_path(MACHINE);
    h.state_mut().state.session_prefs.library.default_machine = Some(path.clone());
    h.state_mut().state.session_prefs.library.default_post = Some("Haas".into());
    h.run();
    h.get_by_role_and_label(Role::Button, "Setups").click();
    h.run_steps(2);
    h.get_by_label("Create first setup").click();
    h.run_steps(2);

    let world = &h.state().state.world;
    assert_eq!(setup::active(world).as_deref(), Some("Setup1"));
    assert_eq!(setup_mount::machine_of(world, Some("Setup1")).0, path);
    assert_eq!(setup_mount::post_of(world, Some("Setup1")), PostRef::Named("grblHAL".into()));

    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    h.run_steps(3);
    h.get_by_label("Change Machine");
    h.get_by_label(MACHINE);
}

#[test]
fn no_default_machine_keeps_the_legacy_project_bytes() {
    // The setup rows the pre-default create action wrote to a blank document.
    let expected = r#"{
  "version": 88,
  "active_setup": "Setup2",
  "entities": [
    {
      "name": "Setup1",
      "translation": [
        0.0,
        0.0,
        0.0
      ],
      "rotation": [
        0.0,
        0.0,
        0.0,
        1.0
      ],
      "kind": "setup",
      "setup": {
        "stock": "Stock",
        "wcs": "G54",
        "datum_from": "",
        "order": 0
      }
    },
    {
      "name": "Setup2",
      "translation": [
        0.0,
        0.0,
        0.0
      ],
      "rotation": [
        0.0,
        0.0,
        0.0,
        1.0
      ],
      "kind": "setup",
      "setup": {
        "stock": "Setup2/Stock",
        "wcs": "Setup2/WCS",
        "datum_from": "",
        "order": 1
      }
    }
  ]
}"#;
    let mut state = fresh_state();
    create(&mut state);
    create(&mut state);
    assert_eq!(project::save_text(&state.world).expect("save interactive project"), expected);
}

fn implicit_face(state: &mut State) {
    let world = &state.world;
    let stock = SetStock::new(world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    state.history.execute(world, stock.expect("stock"));
    let tool = "EM-0400-2FL";
    let cutter = tools::catalog().into_iter().find(|(name, _)| *name == tool).expect("catalog tool").1;
    state.history.execute(world, AddTool::new(world, tool, cutter).expect("add tool"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    let face = CreateOperation::new(world, "Face1", tool, SrcRef::Stock, params).expect("create Face1");
    state.history.execute(world, face);
    assert!(setup::names(world).is_empty(), "the operation uses the implicit setup");
}

#[test]
fn first_setup_keeps_the_machine_post_and_nc_of_generated_operations() {
    let mut state = fresh_state();
    implicit_face(&mut state);
    // This post does not write setup names into the program comments.
    let post = PostRef::Named("Centroid CNC12 Mill".into());
    let select = SelectPost::new(&state.world, post.clone()).expect("select the post");
    state.history.execute(&state.world, select);
    let face = GenerateOperation::new(&state.world, "Face1").expect("generate Face1");
    state.history.execute(&state.world, face);
    let machine = serde_json::to_vec(&setup_mount::machine_of(&state.world, None)).expect("serialize the machine");
    assert_eq!(setup_mount::post_of(&state.world, None), post);
    let before = posting::post_setup_unwritten(&state.world).expect("post the implicit setup");
    assert_eq!(before.ops, 1);

    state.session_prefs.library.default_machine = Some(posting::builtin_path(MACHINE));
    create(&mut state);
    let active = setup::active(&state.world);
    assert_eq!(active.as_deref(), Some("Setup1"));
    let after_machine = serde_json::to_vec(&setup_mount::machine_of(&state.world, active.as_deref()))
        .expect("serialize the machine after creation");
    assert_eq!(after_machine, machine);
    assert_eq!(setup_mount::post_of(&state.world, active.as_deref()), post);
    let after = posting::post_setup_unwritten(&state.world).expect("post the explicit setup");
    assert_eq!(after.program.as_bytes(), before.program.as_bytes());
    assert_eq!(state.status, SKIP_STATUS);
}

#[test]
fn a_suppressed_operation_also_keeps_the_default_off_the_first_setup() {
    let mut state = fresh_state();
    implicit_face(&mut state);
    let suppress = EditOperationParams::with_suppressed(&state.world, "Face1", true).expect("suppress Face1");
    state.history.execute(&state.world, suppress);
    let face = model::find_by_name(&state.world, "Face1").expect("Face1");
    assert!(model::operation_of(&state.world, &face).expect("operation").suppressed);

    state.session_prefs.library.default_machine = Some(posting::builtin_path(MACHINE));
    let before = state.status.serial();
    create(&mut state);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")), Default::default());
    assert_eq!(setup_mount::post_of(&state.world, Some("Setup1")), PostRef::Builtin);
    assert_eq!(state.status, SKIP_STATUS);
    assert_eq!(state.status.serial(), before + 1);
    assert!(state.feedback.is_none());

    create(&mut state);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup2")).0, posting::builtin_path(MACHINE));
}

#[test]
fn materializing_operations_only_announces_a_skip_when_a_default_could_apply() {
    for (has_default, has_machine) in [(false, false), (true, true)] {
        let mut state = fresh_state();
        implicit_face(&mut state);
        if has_default {
            state.session_prefs.library.default_machine = Some("missing-default.mch".into());
        }
        if has_machine {
            state.run(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
        }
        let machine = setup_mount::document_machine(&state.world);
        create(&mut state);
        assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")), machine);
        assert!(!state.status.contains("default machine"), "{}", state.status);
        assert!(assignment_rows(&state, "missing-default.mch").is_empty());
    }
}

#[test]
fn changing_the_default_does_not_change_live_redone_or_opened_setups() {
    let mut state = fresh_state();
    state.session_prefs.library.default_machine = Some(posting::builtin_path(MACHINE));
    create(&mut state);
    let saved = project::save_text(&state.world).expect("save mounted setup");
    let folder = super::super::machines_edit::user_dir("change-default");
    let path = folder.join("saved.camproj");
    std::fs::write(&path, &saved).expect("write project");

    let other = posting::builtin_path("VMC 3-axis");
    state.session_prefs.library.default_machine = Some(other.clone());
    assert_eq!(project::save_text(&state.world).expect("save after changing preference"), saved);
    state.run(CommandKind::Undo);
    assert!(setup::names(&state.world).is_empty());
    state.run(CommandKind::Redo);
    assert_eq!(project::save_text(&state.world).expect("save after redo"), saved);

    let mut reopened = fresh_state();
    reopened.session_prefs.library.default_machine = Some(other);
    reopened.run(CommandKind::OpenProjectFile(path.clone()));
    assert_eq!(reopened.project_path.as_ref(), Some(&path));
    assert_eq!(project::save_text(&reopened.world).expect("save reopened project"), saved);
    assert_eq!(std::fs::read_to_string(path).expect("saved project on disk"), saved);
    std::fs::remove_dir_all(folder).expect("remove project fixture");
}

fn assignment_rows(state: &State, identity: &str) -> Vec<String> {
    issues_card::rows::collect(state).into_iter()
        .map(|row| row.cause)
        .filter(|cause| cause.contains(identity))
        .collect()
}

fn assert_no_mount(state: &State, identity: &str, cause: &str) {
    assert_eq!(setup::active(&state.world).as_deref(), Some("Setup1"));
    assert_eq!(state.history.done_len(), 1);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")), Default::default());
    assert_eq!(setup_mount::post_of(&state.world, Some("Setup1")), PostRef::Builtin);
    assert!(state.feedback.is_none(), "the warning must not be repeated in Properties");
    let rows = assignment_rows(state, identity);
    assert_eq!(rows, [cause]);
    assert!(!state.status.contains(identity), "the warning must not be repeated in the status message");
}

#[test]
fn a_missing_default_keeps_the_setup_and_shows_one_warning() {
    let mut h = blank_harness();
    let id = "unlisted-6570.mch";
    h.state_mut().state.session_prefs.library.default_machine = Some(id.into());
    h.run();
    h.get_by_role_and_label(Role::Button, "Setups").click();
    h.run_steps(2);
    h.get_by_label("Create first setup").click();
    h.run_steps(2);
    let state = &h.state().state;
    assert_no_mount(state, id, "Setup1 has no machine: the default 'unlisted-6570.mch' is not in the library.");
}

#[test]
fn a_default_refusal_survives_running_import_progress_in_the_same_frame() {
    let mut h = blank_harness();
    let (_tx, rx) = std::sync::mpsc::channel();
    let state = &mut h.state_mut().state;
    state.import_with_for_test("bracket.step".into(), rx);
    state.age_import_for_test();
    let id = "missing-during-import.mch";
    state.session_prefs.library.default_machine = Some(id.into());
    state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(3);

    let state = &h.state().state;
    assert!(state.import_in_progress());
    assert!(state.status.starts_with("importing bracket…"), "{}", state.status);
    assert_no_mount(state, id, "Setup1 has no machine: the default 'missing-during-import.mch' is not in the library.");
}

#[test]
fn two_default_refusals_each_keep_one_issues_row() {
    let mut h = blank_harness();
    let id = "missing-twice.mch";
    let state = &mut h.state_mut().state;
    state.session_prefs.library.default_machine = Some(id.into());
    for _ in 0..2 {
        state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    }
    h.run_steps(3);

    let state = &h.state().state;
    assert_eq!(setup::names(&state.world), ["Setup1", "Setup2"]);
    let rows = assignment_rows(state, id);
    assert_eq!(rows.len(), 2, "one row for each refusal: {rows:?}");
    for name in ["Setup1", "Setup2"] {
        assert!(rows.contains(&format!("{name} has no machine: the default '{id}' is not in the library.")), "{rows:?}");
    }
    assert!(!state.status.contains(id));
    assert!(state.feedback.is_none());

    super::super::issues_card::open_card(&mut h);
    for cause in &rows {
        assert_eq!(h.query_all_by_label(cause.as_str()).count(), 1, "the Issues card shows {cause} once");
    }
    let first = issues_card::rows::collect(&h.state().state).into_iter()
        .find(|row| row.cause.contains(id) && row.cause.contains("Setup1"))
        .expect("the first refusal row");
    assert_eq!(first.fix.label(), "Dismiss");
    issues_card::apply(&mut h.state_mut().state, first.fix);
    h.run_steps(2);
    let remaining = assignment_rows(&h.state().state, id);
    assert_eq!(remaining.len(), 1, "{remaining:?}");
    assert!(remaining[0].contains("Setup2"), "{remaining:?}");
}

fn machine_fixture(model: &str, min_x: i32, post: Option<&str>) -> String {
    let mut machine = serde_json::json!({
        "general": { "model": model, "kind": "mill" },
        "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
            { "name": "X", "type": "linear", "travel": { "min": min_x, "max": 5 } },
            { "name": "Y", "type": "linear" },
            { "name": "Z", "type": "linear" }
        ] } }
    });
    if let Some(post) = post {
        machine["controller"] = serde_json::json!({ "post": post });
    }
    machine.to_string()
}

fn user_machine(model: &str, min_x: i32, post: Option<&str>) -> (State, std::path::PathBuf) {
    let folder = super::super::machines_edit::user_dir(model);
    let path = folder.join(format!("{model}.mch"));
    std::fs::write(&path, machine_fixture(model, min_x, post)).expect("write fixture");
    let mut state = fresh_state();
    state.machines_pane.user_dir = Some(Some(folder.clone()));
    state.session_prefs.library.default_machine = Some(path.display().to_string());
    (state, folder)
}

#[test]
fn a_refused_default_keeps_the_setup_and_names_the_validation_reason() {
    let model = "Travel fixture";
    let (mut state, folder) = user_machine(model, 10, None);
    let id = state.session_prefs.library.default_machine.clone().expect("fixture default");
    create(&mut state);
    std::fs::remove_dir_all(folder).expect("remove fixture folder");
    assert_no_mount(&state, &id, &format!("Setup1 has no machine: the default '{id}' was refused: {id} fails validation - X travel: min 10 must be below max 5."));
}

#[test]
fn a_default_with_an_unknown_post_keeps_the_setup_and_names_the_post() {
    let model = "Post fixture";
    let (mut state, folder) = user_machine(model, -10, Some("Unknown fixture post"));
    let id = state.session_prefs.library.default_machine.clone().expect("fixture default");
    create(&mut state);
    std::fs::remove_dir_all(folder).expect("remove fixture folder");
    assert_no_mount(&state, &id, &format!("Setup1 has no machine: the default '{id}' was refused: {id} fails validation - controller.post: Unknown fixture post is not a built-in post."));
}

#[test]
fn a_default_machine_without_its_own_post_does_not_take_the_preference_post() {
    let model = "Machine without a post";
    let (mut state, folder) = user_machine(model, -10, None);
    state.session_prefs.library.default_post = Some("grblHAL".into());
    create(&mut state);
    std::fs::remove_dir_all(folder).expect("remove fixture folder");
    let mount = setup_mount::machine_of(&state.world, Some("Setup1"));
    assert_eq!(mount.1.as_ref().map(|m| m.model.as_str()), Some(model));
    assert_eq!(setup_mount::post_of(&state.world, Some("Setup1")), PostRef::Builtin);
}

#[test]
fn a_default_machines_post_leaves_the_users_post_choice_in_place() {
    let mut state = fresh_state();
    let post = PostRef::Named("Haas".into());
    let pick = SelectPost::new(&state.world, post.clone()).expect("post choice");
    state.history.execute(&state.world, pick);
    let path = posting::builtin_path(MACHINE);
    state.session_prefs.library.default_machine = Some(path.clone());
    create(&mut state);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")).0, path);
    assert_eq!(setup_mount::post_of(&state.world, Some("Setup1")), post);
}
