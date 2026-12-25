//! #5860: the GUI deletes refuse a model that an operation or a from-model
//! stock still uses, with the check of the MCP `delete_model`: the model
//! stays, no history step is made, and the status line names the user. A
//! model that nothing uses still deletes, and its undo restores it.
//! Provenance: CamCraft's own tests over its own UI state.
//!
//! Gate map: covers ui::state_delete, app::commands::delete_entity.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, OpType, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

/// A document with the models "part" and "spare", a box stock and a tool.
fn document() -> State {
    let mut state = State::new();
    for name in ["part", "spare"] {
        let mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 20.0, 10.0));
        state.history.execute(&state.world, ImportModel::from_mesh(name, mesh));
    }
    state.doc_version += 1;
    run(&mut state, CommandKind::SetStock { shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("catalog tool").1;
    run(&mut state, CommandKind::AddTool { name: TOOL.into(), tool });
    state
}

/// The Face operation "Face1" with `src`.
fn face(state: &mut State, src: SrcRef) {
    let params = operation::seed_params(OpType::Face.ordinal());
    run(state, CommandKind::CreateOperation { name: "Face1".into(), tool: TOOL.into(), src, params });
    assert!(has(state, "Face1"), "{}", *state.status);
}

fn top_of(state: &State, body: &str) -> GeoSel {
    let ent = model::find_by_name(&state.world, body).expect("body");
    let feats = model::features_of(&state.world, &ent).expect("features");
    let top = feats.faces.iter().find(|f| f.normal[2] > 0.99).expect("top face");
    GeoSel { entity: body.into(), feature: FeatureSel::Face(top.id) }
}

fn has(state: &State, name: &str) -> bool {
    model::find_by_name(&state.world, name).is_some()
}

/// Both GUI deletes of "part" are refused: it stays, the history and the
/// document version do not move, and each status line has `user`.
fn both_deletes_refuse(state: &mut State, user: &str) {
    let mark = (state.history.top_id(), state.history.can_redo(), state.doc_version);
    run(state, CommandKind::DeleteByName("part".into()));
    assert!(has(state, "part"), "delete by name keeps a used model: {}", *state.status);
    assert!(state.status.starts_with("delete failed: model 'part' is used by ") && state.status.contains(user), "{}", *state.status);
    assert!(state.status.ends_with("nothing deleted"), "{}", *state.status);
    assert!(state.feedback.is_some(), "the refusal is an alert");

    run(state, CommandKind::Select(Some("part".into())));
    run(state, CommandKind::DeleteSelected);
    assert!(has(state, "part"), "Delete Selected keeps a used model: {}", *state.status);
    assert_eq!(*state.status, format!("part is used by {user}: not deleted - see Issues"));
    let reason = state.issues_view.reasons.get("Delete").expect("the Issues card has the Delete row");
    assert!(reason.contains(user) && reason.ends_with("first; nothing deleted"), "{reason}");
    assert_eq!((state.history.top_id(), state.history.can_redo(), state.doc_version), mark, "a refusal makes no step");
}

#[test]
fn a_model_that_is_an_operation_source_is_not_deleted() {
    let mut state = document();
    face(&mut state, SrcRef::Entity("part".into()));
    both_deletes_refuse(&mut state, "operation 'Face1'");
}

#[test]
fn a_model_with_a_picked_face_is_not_deleted() {
    let mut state = document();
    let pick = top_of(&state, "part");
    face(&mut state, SrcRef::Selection(vec![pick]));
    both_deletes_refuse(&mut state, "operation 'Face1'");
}

#[test]
fn a_model_that_the_stock_is_made_from_is_not_deleted() {
    let mut state = document();
    run(&mut state, CommandKind::SetStock { shape: StockShape::FromModel { source: "part".into() }, pos: [0.0; 3], yaw_deg: 0.0 });
    both_deletes_refuse(&mut state, "stock 'Stock'");
}

#[test]
fn a_model_that_nothing_uses_is_deleted_and_undo_restores_it() {
    let mut state = document();
    face(&mut state, SrcRef::Entity("part".into()));
    run(&mut state, CommandKind::DeleteByName("spare".into()));
    assert!(!has(&state, "spare"), "{}", *state.status);
    assert_eq!(*state.status, "deleted spare");
    run(&mut state, CommandKind::Undo);
    assert!(has(&state, "spare"), "one undo restores it");

    run(&mut state, CommandKind::Select(Some("spare".into())));
    run(&mut state, CommandKind::DeleteSelected);
    assert!(!has(&state, "spare"), "{}", *state.status);
    assert_eq!(*state.status, "deleted 1 model(s)");
    run(&mut state, CommandKind::Undo);
    assert!(has(&state, "spare") && has(&state, "part") && has(&state, "Face1"));
}

#[test]
fn the_model_is_deleted_after_its_user_is_gone_and_the_issues_row_clears() {
    let mut state = document();
    face(&mut state, SrcRef::Entity("part".into()));
    both_deletes_refuse(&mut state, "operation 'Face1'");
    run(&mut state, CommandKind::DeleteByName("Face1".into()));
    assert!(!has(&state, "Face1"), "an operation has no user: {}", *state.status);
    run(&mut state, CommandKind::Select(Some("part".into())));
    run(&mut state, CommandKind::DeleteSelected);
    assert!(!has(&state, "part"), "{}", *state.status);
    assert!(state.issues_view.reasons.get("Delete").is_none(), "the Delete row goes when the delete works");
}

#[test]
fn an_unknown_name_is_still_refused_as_not_found() {
    let mut state = document();
    run(&mut state, CommandKind::DeleteByName("nobody".into()));
    assert_eq!(*state.status, "delete failed: no entity named 'nobody'");
}
