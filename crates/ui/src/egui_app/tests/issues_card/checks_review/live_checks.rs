//! Provenance: CamCraft test fixtures for the live first-traverse Checks verdict.

use super::*;

/// #6123: a block (40 x 40 x 10, centred on (60, 40)) with a face whose
/// clearance plane is `clear`, and, with `clamp`, a clamp of that height far
/// off every move. The first traverse is judged live, as the post does.
fn first_traverse_job(clear: f64, clamp: Option<f64>) -> State {
    use camcraft_app::commands::TagFixture;
    use camcraft_app::geometry::{IDENTITY_Q, cube};
    let mut state = State::new();
    let (w, hist) = (&state.world, &mut state.history);
    let at = Location { pos: Point3::new(60.0, 40.0, 0.0), rot: IDENTITY_Q };
    hist.execute(w, SetStock::new(w, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, at).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    hist.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    // A mill, so the Fixture check runs (without a machine it does not).
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    hist.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("document machine"));
    if let Some(top) = clamp {
        let block = cube(Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, top)).facets;
        let e = camcraft_app::testkit::model_with(w, "Clamp1", block.to_vec().into());
        camcraft_app::testkit::pin_rev(w, &e, 1);
        hist.execute(w, TagFixture::new(w, "Clamp1", None).expect("tag"));
    }
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(clear),
        cut_z: Height::fixed(9.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    hist.execute(w, CreateOperation::new(w, "Face1", TOOL, SrcRef::Stock, face).expect("create"));
    hist.execute(w, GenerateOperation::new(w, "Face1").expect("generate"));
    state
}

/// (Collision verdict, Fixture verdict, the op's word) of `first_traverse_job`.
fn verdicts(state: &State) -> (Verdict, Verdict, Word) {
    let rows = checks::collect(state);
    let of = |c: checks::Check| rows.iter().find(|r| r.check == c).map(|r| r.verdict).expect("the row");
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    (of(checks::Check::Collision), of(checks::Check::Fixture), OperationState::read(state, &e).word)
}

/// The review's case: a first traverse low into the stock (not a fixture).
/// The clearance plane Z9.5 is under the stock top Z10 (and over the cut at
/// Z9: Face refuses a clearance at or under its first cut, #6549): Collision fails and
/// the post holds the op. Above it (Z30), both checks pass.
#[test]
fn a_low_first_traverse_into_the_stock_fails_collision() {
    assert_eq!(verdicts(&first_traverse_job(9.5, None)).0, Verdict::Failed);
    assert_eq!(verdicts(&first_traverse_job(9.5, None)).2, Word::PostRefused);
    let (collision, fixture, word) = verdicts(&first_traverse_job(30.0, None));
    assert_eq!((collision, fixture), (Verdict::Passed, Verdict::Passed));
    assert_ne!(word, Word::PostRefused);
}

/// #6123: a clamp (Z50) over the clearance plane (Z30) fails the Fixture
/// check live; lowered under it (Z10) without a new generation, the cached
/// finding stays on the path, but the live check drops it: Fixture passes
/// and the op is not held, as the post reads it.
#[test]
fn a_live_fixture_first_traverse_fails_the_fixture_check_and_a_lowered_clamp_passes() {
    use camcraft_app::commands::MoveFixture;
    use camcraft_app::geometry::IDENTITY_Q;
    let mut state = first_traverse_job(30.0, Some(50.0));
    let (_, fixture, word) = verdicts(&state);
    assert_eq!((fixture, word), (Verdict::Failed, Word::PostRefused));
    let lowered = Location { pos: Point3::new(0.0, 0.0, -40.0), rot: IDENTITY_Q };
    let (w, hist) = (&state.world, &mut state.history);
    hist.execute(w, MoveFixture::new(w, "Clamp1", lowered).expect("lower the clamp"));
    state.doc_version += 1;
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    let cached = model::toolpath_of(&state.world, &e).expect("path").warnings;
    assert!(cached.iter().any(|x| matches!(x, camcraft_app::verify::Warning::FirstTraverseLow { fixture: true, .. })), "{cached:?}");
    // The move asks for a check of the face (#8605); the user confirms it.
    assert_eq!(model::operation_meta_of(&state.world, &e).needs_review, [camcraft_app::commands::turn_places::LOOSE]);
    let confirm = camcraft_app::commands::MarkOperationReviewed::new(&state.world, "Face1").expect("a review waits");
    state.history.execute(&state.world, confirm);
    state.doc_version += 1;
    let (_, fixture, word) = verdicts(&state);
    assert_eq!(fixture, Verdict::Passed);
    assert_ne!(word, Word::PostRefused);
}

#[test]
fn a_suppressed_incomplete_path_still_fails_live_collision() {
    let mut state = first_traverse_job(9.5, None);
    let w = &state.world;
    let e = model::find_by_name(w, "Face1").expect("op");
    let mut path = model::toolpath_of(w, &e).expect("generated").path;
    path.skipped = 1;
    // Remove the generation findings so the collision can only come from the live check.
    e.entity_view(w).set(Toolpath::new(path, Vec::new()));
    let suppress = camcraft_app::commands::EditOperationParams::with_suppressed(w, "Face1", true).expect("suppress");
    state.history.execute(w, suppress);

    let (collision, _, word) = verdicts(&state);
    assert_eq!(word, Word::Incomplete, "the suppressed path remains current");
    assert_eq!(collision, Verdict::Failed, "the live collision remains visible");
}

/// A switch of the document's post moves the hold's key and the live
/// verdict, with no edit revision bump (a direct world edit): the Klartext
/// post traverses at the axis top (safe), the built-in one does not.
#[test]
fn a_switch_of_the_document_post_moves_the_hold_key_and_the_live_hold() {
    use camcraft_app::schema::PostRef;
    let state = first_traverse_job(30.0, Some(50.0));
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    state.world.set(PostRef::Named("Heidenhain Klartext".into()));
    let (safe_key, safe_hold) = (camcraft_app::operation::hold_inputs(&state.world, &e), camcraft_app::operation::post_hold(&state.world, &e));
    state.world.set(PostRef::Builtin);
    let (key, hold) = (camcraft_app::operation::hold_inputs(&state.world, &e), camcraft_app::operation::post_hold(&state.world, &e));
    assert_ne!(safe_key.first_traverse_revision, key.first_traverse_revision, "the post is part of the key");
    assert!(hold.blocking > safe_hold.blocking, "{safe_hold:?} then {hold:?}");
}
