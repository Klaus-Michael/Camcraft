//! #7910: a Face whose every cut runs at the stock top (the part
//! stands lower) removes nothing. Its note makes the word "Review" and
//! puts a row in the Issues card, so the pill does not say "No issues"
//! for it; a Face that cuts gets no row.
//! Gate map: covers ui::egui_app::approach_page (entry_status_lines),
//! ui::operation_state and ui::egui_app::issues_card (rows).
//! Provenance: our own tests; a self-made block (analytic cube part,
//! box stock 2 mm over it), no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, HeightReference, OpParams, OpType, SrcRef, seed_for_tool};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::egui_app::issues_card::rows;
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// The block of the report: part top Z 20, stock top Z 22, and a NEW
/// Face seeded as the ribbon seeds it (`Some` replaces its Cut Z),
/// generated.
fn block_with_face(cut_z: Option<Height>) -> State {
    let mut state = State::new();
    let w = &state.world;
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: 22.0 };
    state.history.execute(w, SetStock::new(w, stock, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    state.history.execute(w, AddTool::new(w, "mill", tool.clone()).expect("tool"));
    let part = cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 20.0));
    state.history.execute(w, ImportModel::from_mesh("part", part));
    let mut params = crate::operations::quick_params(OpType::Face.ordinal());
    seed_for_tool(w, &mut params, &tool);
    if let (Some(z), OpParams::Face { cut_z, .. }) = (cut_z, &mut params) {
        *cut_z = z;
    }
    state.history.execute(w, CreateOperation::new(w, "Face1", "mill", SrcRef::Stock, params).expect("face"));
    state.history.execute(w, GenerateOperation::new(w, "Face1").expect("face generation"));
    state
}

fn face_word_and_rows(state: &State) -> (Word, Vec<String>) {
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    let word = OperationState::of(&state.world, &e).word;
    let rows = rows::collect(state).into_iter().filter(|r| r.subject() == Some("Face1")).map(|r| r.cause).collect();
    (word, rows)
}

#[test]
fn an_all_air_face_reads_review_with_a_row_in_the_issues_card() {
    let state = block_with_face(Some(Height::of(HeightReference::TopOfStock, 0.0)));
    let (word, rows) = face_word_and_rows(&state);
    assert_eq!(word, Word::Review, "the all-air Face is not OK: {rows:?}");
    assert_eq!(rows.len(), 1, "one row for the Face: {rows:?}");
}

#[test]
fn a_face_that_cuts_gets_no_row() {
    // A new Face with nothing set cuts down to the part top.
    let state = block_with_face(None);
    let (word, rows) = face_word_and_rows(&state);
    assert!(rows.is_empty(), "{rows:?}");
    assert_ne!(word, Word::Review, "no note makes the word");
}
