//! #5942: an operation whose current path skipped edge stretches reads
//! "Incomplete" with the count on every surface that reads the one
//! operation state; the same path without skipped stretches reads "Up to
//! date". The post gate's own verdict stays `OpStatus::Ok`.
//! Provenance: our own tests of the Prime Directive's "incomplete" mark.
//!
//! Gate map (#5942, #7072): covers ui::operation_state, app::operation (skipped_of, lost_of).

use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::Toolpath;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_ui::operation_state::{OperationState, Word};
use camcraft_ui::state::{CommandKind, State};

fn face_params() -> OpParams {
    OpParams::Face { floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None,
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
    }
}

/// A generated Face1 on a box stock: a current path with no warning.
fn generated() -> State {
    let mut state = State::new();
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog tool");
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.pending.push_back(CommandKind::AddTool { name: "EM-0400-2FL".into(), tool });
    state.pending.push_back(CommandKind::CreateOperation {
        name: "Face1".into(),
        tool: "EM-0400-2FL".into(),
        src: SrcRef::Stock,
        params: face_params(),
    });
    state.pending.push_back(CommandKind::GenerateOperation("Face1".into()));
    state.drain_actions();
    state
}

#[test]
fn a_current_path_with_skipped_stretches_reads_incomplete_with_the_count() {
    let state = generated();
    let e = model::find_by_name(&state.world, "Face1").expect("operation entity");
    let whole = OperationState::of(&state.world, &e);
    assert_eq!((whole.word, whole.skipped), (Word::UpToDate, 0), "{whole:?}");
    assert_eq!(whole.incomplete_line(), None);

    // The same path, as a generator that skipped 3 stretches stores it.
    let tp = model::toolpath_of(&state.world, &e).expect("a generated path");
    let mut path = tp.path.clone();
    path.skipped = 3;
    e.entity_view(&state.world).set(Toolpath::new(path, tp.warnings.clone()));

    assert_eq!(camcraft_app::operation::status_of(&state.world, &e), OpStatus::Ok, "the gate verdict stays Ok");
    let st = OperationState::of(&state.world, &e);
    assert_eq!((st.word, st.skipped), (Word::Incomplete, 3), "{st:?}");
    assert_eq!(st.headline(), "Incomplete");
    assert_eq!(st.incomplete_line().as_deref(), Some("Incomplete: 3 edge stretches skipped"));
}

/// #7072: a current path with a lost-coverage note reads "Incomplete" with
/// that note (what was not cut and where); a note of kind information
/// alone keeps the path "Up to date" or "Review" by its own rule.
#[test]
fn a_current_path_with_a_lost_coverage_note_reads_incomplete_with_the_note() {
    let state = generated();
    let e = model::find_by_name(&state.world, "Face1").expect("operation entity");
    let tp = model::toolpath_of(&state.world, &e).expect("a generated path");

    let mut info = tp.path.clone();
    info.notes.push("an information note".to_owned());
    e.entity_view(&state.world).set(Toolpath::new(info, tp.warnings.clone()));
    let st = OperationState::of(&state.world, &e);
    assert_ne!(st.word, Word::Incomplete, "{st:?}");
    assert!(st.lost.is_empty());

    let lost = "rings: 14 ring entries refused - what hides there stands as rest, reported not cut";
    let mut path = tp.path.clone();
    path.notes.push(lost.to_owned());
    path.lost.push(lost.to_owned());
    e.entity_view(&state.world).set(Toolpath::new(path.clone(), tp.warnings.clone()));
    assert_eq!(camcraft_app::operation::status_of(&state.world, &e), OpStatus::Ok, "the gate verdict stays Ok");
    let st = OperationState::of(&state.world, &e);
    assert_eq!((st.word, st.skipped, st.lost.len()), (Word::Incomplete, 0, 1), "{st:?}");
    assert_eq!(st.headline(), "Incomplete");
    // #6176: the op page names the count; the note text is for the Issues card.
    assert_eq!(st.incomplete_line().as_deref(), Some("Incomplete: 1 lost-coverage note - see Issues"));
    assert_eq!(st.incomplete_detail(), Some(format!("Incomplete: {lost}")));

    // Skipped stretches and a lost note: the line says both.
    path.skipped = 1;
    e.entity_view(&state.world).set(Toolpath::new(path, tp.warnings.clone()));
    let st = OperationState::of(&state.world, &e);
    assert_eq!(st.incomplete_line().as_deref(), Some("Incomplete: 1 edge stretch skipped; 1 lost-coverage note - see Issues"));
    assert_eq!(st.incomplete_detail(), Some(format!("Incomplete: 1 edge stretch skipped; {lost}")));
}
