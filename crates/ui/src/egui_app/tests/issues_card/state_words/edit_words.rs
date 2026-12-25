//! #6387 slice 2: a stale operation row has its own message for each edit
//! state: a path to regenerate, an unresolved selection, and the typed
//! heights that a re-pick keeps. Each message is in the Issues card only,
//! and each is built once for each input change.
//! Gate map: covers ui::egui_app::issues_card (rows, edit_words, cache).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::{DeleteEntity, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::super::super::pane_fold::H;
use super::super::*;
use crate::state::State;

const FACE: &str = "Face1";
const TOOL: &str = "EM-0400-2FL";
const DEPTH: f64 = 8.0; // #7910: the part top, 1 mm under the stock top: the Face cuts

fn top_of(st: &State, body: &str) -> GeoSel {
    let ent = model::find_by_name(&st.world, body).expect("body");
    let feats = model::features_of(&st.world, &ent).expect("features");
    let top = feats.faces.iter().find(|f| f.normal[2] > 0.99).expect("top face");
    GeoSel { entity: body.into(), feature: FeatureSel::Face(top.id) }
}

/// A Face with a typed depth on the top of body "a", generated and current.
/// A second body "b" has the same bounds.
fn current_face() -> H {
    let mut h = super::super::super::pane_fold::harness();
    for body in ["a", "b"] {
        let mesh = cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 8.0));
        h.state_mut().state.land_import_for_test(format!("{body}.step").into(), ImportModel::from_mesh(body, mesh));
    }
    h.state_mut().state.pending.push_back(CommandKind::StockFit { margin: 1.0, shape: 0 });
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("tool").1;
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: TOOL.into(), tool: tool.clone() });
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: "Second".into(), tool });
    h.run_steps(3);
    let mut params = operation::seed_params(OpType::Face.ordinal());
    if let OpParams::Face { clearance_z, cut_z, .. } = &mut params {
        *clearance_z = Height::fixed(30.0);
        *cut_z = Height::fixed(DEPTH);
    }
    let src = SrcRef::Selection(vec![top_of(&h.state().state, "a")]);
    h.state_mut().state.pending.push_back(CommandKind::CreateOperation { name: FACE.into(), tool: TOOL.into(), src, params });
    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation(FACE.into()));
    h.run_steps(4);
    h
}

/// #5860: the GUI delete refuses a body that an operation uses. A missing
/// body is still a state that the card must word, so the test runs the
/// command itself, without the check.
fn drop_body(h: &mut H, body: &str) {
    let st = &mut h.state_mut().state;
    st.history.execute(&st.world, DeleteEntity::new(&st.world, body).expect("delete the body"));
    st.doc_version += 1;
    h.run_steps(3);
}

fn stale_row(h: &H) -> rows::IssueRow {
    rows_of(h).into_iter().find(|r| r.level == Level::Stale).expect("a stale row")
}

/// A current path with typed heights is no issue: the kept words need a cause.
#[test]
fn a_current_path_has_no_row_for_its_typed_heights() {
    let h = current_face();
    assert!(rows_of(&h).iter().all(|r| r.operation() != Some(FACE)), "{:?}", rows_of(&h));
}

/// A re-pick to a feature with the same bounds: the path is to regenerate,
/// and the typed depth shows as kept.
#[test]
fn a_re_pick_reads_regenerate_and_names_the_kept_depth() {
    let mut h = current_face();
    let items = vec![top_of(&h.state().state, "b")];
    h.state_mut().state.pending.push_back(CommandKind::SetOperationGeometry { name: FACE.into(), items });
    h.run_steps(3);
    let row = stale_row(&h);
    assert_eq!(row.fix, Fix::Regenerate(FACE.into()), "{row:?}");
    assert!(row.cause.contains("Generate it again"), "{}", row.cause);
    assert!(row.cause.contains("Typed heights stay as set: Z 30 mm, Z 8 mm"), "{}", row.cause);
    assert!(!row.cause.contains("Choose it again"), "{}", row.cause);
}

/// A stock edit and a tool change each read as a path to regenerate.
#[test]
fn a_stock_edit_and_a_tool_change_each_read_regenerate() {
    let mut h = current_face();
    h.state_mut().state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 30.0, dy: 30.0, dz: 12.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    h.run_steps(3);
    assert_eq!(stale_row(&h).fix, Fix::Regenerate(FACE.into()), "stock edit");
    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation(FACE.into()));
    h.run_steps(4);
    assert!(rows_of(&h).iter().all(|r| r.operation() != Some(FACE)), "generated again: {:?}", rows_of(&h));
    h.state_mut().state.pending.push_back(CommandKind::EditOperationLinks { name: FACE.into(), tool: Some("Second".into()), src: None });
    h.run_steps(3);
    let row = stale_row(&h);
    assert_eq!(row.fix, Fix::Regenerate(FACE.into()), "tool change: {row:?}");
    assert!(row.cause.contains("Typed heights stay as set"), "{}", row.cause);
}

/// The picked body is gone: regenerate is no fix. The row says to choose the
/// geometry again, and its button opens the operation.
#[test]
fn a_deleted_pick_reads_unresolved_and_its_fix_opens_the_operation() {
    let mut h = current_face();
    drop_body(&mut h, "a");
    let row = stale_row(&h);
    assert_eq!(row.fix, Fix::Reselect(FACE.into()), "{row:?}");
    assert_eq!(row.fix.label(), "Choose geometry");
    assert!(row.cause.contains("the geometry that you chose is gone"), "{}", row.cause);
    assert!(row.cause.contains("Choose it again"), "{}", row.cause);
    assert!(row.cause.contains("Typed heights stay as set"), "{}", row.cause);
    assert!(!row.cause.contains("Generate it again"), "{}", row.cause);
    assert_eq!(row.operation(), Some(FACE));
    crate::egui_app::issues_card::apply(&mut h.state_mut().state, row.fix);
    assert!(
        h.state().state.pending.iter().any(|c| matches!(c, CommandKind::Select(Some(n)) if n == FACE)),
        "the fix selects the operation"
    );
}

/// The words are built once for each input change: a still frame builds
/// nothing, and an edit builds them again.
#[test]
fn the_words_are_built_once_for_each_change() {
    let mut h = current_face();
    let items = vec![top_of(&h.state().state, "b")];
    h.state_mut().state.pending.push_back(CommandKind::SetOperationGeometry { name: FACE.into(), items });
    h.run_steps(3);
    let _ = rows_of(&h);
    let builds = |h: &H| h.state().state.checks_cache.stale_reasons.builds();
    let b0 = builds(&h);
    for _ in 0..5 {
        let _ = rows_of(&h);
    }
    assert_eq!(builds(&h), b0, "a still frame builds nothing");
    drop_body(&mut h, "b");
    let _ = rows_of(&h);
    assert!(builds(&h) > b0, "an edit builds the words again");
}
