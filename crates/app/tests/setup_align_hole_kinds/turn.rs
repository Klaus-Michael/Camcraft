//! #8412: Tracking the two holes of the analytic plate in the parent suite
//! through a change in how the part lies.
use super::*;

pub(super) fn upright_drill() -> (World, History) {
    let (p, tool) = params(OpType::Drill);
    let (world, mut h) = document(Case::Baked, tool);
    detected(&world, &mut h, "Cut", tool, &SrcRef::Entity("part".into()), p).expect("two upright holes");
    (world, h)
}

pub(super) fn drill_holes(world: &World) -> Vec<camcraft_app::drilling::Hole> {
    let entity = model::find_by_name(world, "Cut").unwrap();
    let op = model::operation_of(world, &entity).unwrap();
    let OpParams::Drill { holes, .. } = op.params else { panic!("expected Drill") };
    holes
}

#[test]
fn flip_or_setup_move_keeps_each_hole_even_when_centres_swap() {
    use camcraft_app::commands::{CreateSetup, SetOperationSetup};
    for across in [false, true] {
        let (world, mut h) = upright_drill();
        let before = drill_holes(&world);
        let target = if across {
            h.execute(&world, CreateSetup::new(&world, None, None).unwrap());
            "Setup2"
        } else {
            "Setup1"
        };
        h.execute(&world, AlignPartToSetup::preset(&world, target, setup_align::AlignPreset::FlipY).unwrap());
        if across {
            assert_eq!(drill_holes(&world), before, "the other setup has not moved");
            h.execute(&world, SetOperationSetup::new(&world, "Cut", Some(target)).unwrap());
        }
        let after = drill_holes(&world);
        assert_eq!(after.len(), 2);
        for (old, new) in before.iter().zip(&after) {
            assert!((old.xy.x + new.xy.x).abs() < 1e-6);
            assert!((old.radius - new.radius).abs() < 1e-6);
            assert!((new.entry_z - HALF_T).abs() < 1e-6 && (new.floor_z + HALF_T).abs() < 1e-6);
        }
        assert!(h.undo(&world));
        assert_eq!(drill_holes(&world), before);
        assert!(h.redo(&world));
        assert_eq!(drill_holes(&world), after);
    }
}

#[test]
fn model_translation_carries_the_drill_and_both_heights() {
    let (world, mut h) = upright_drill();
    let before = drill_holes(&world);
    let at = Location { pos: Point3::new(1.0, 3.0, -2.0), ..Default::default() };
    h.execute(&world, camcraft_app::commands::MoveModel::new(&world, "part", at).unwrap());
    let after = drill_holes(&world);
    assert_eq!(after.len(), 2);
    for (old, new) in before.iter().zip(&after) {
        assert!((new.xy.x - old.xy.x - 1.0).abs() < 1e-6 && (new.xy.y - old.xy.y - 3.0).abs() < 1e-6);
        assert!((new.entry_z - old.entry_z + 2.0).abs() < 1e-6 && (new.floor_z - old.floor_z + 2.0).abs() < 1e-6);
    }
    assert!(h.undo(&world));
    assert_eq!(drill_holes(&world), before);
}

fn requires_new_picks(world: &World) {
    let why = GenerateOperation::new(world, "Cut").err().expect("old places are unsafe").to_string();
    assert!(why.contains("Cut") && why.contains("pick them again"), "{why}");
    assert!(posting::post_setup_unwritten(world).is_err());
    assert!(camcraft_app::commands::MarkOperationReviewed::new(world, "Cut").is_err(), "review cannot clear a known wrong place");
}

#[test]
fn a_sideways_hole_is_refused_by_name() {
    let (world, mut h) = upright_drill();
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [90.0, 0.0, 0.0]).unwrap());
    requires_new_picks(&world);
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let path = dir.path().join("sideways.camproj");
    camcraft_app::project::save(&world, &path).unwrap();
    let reopened = new_world();
    camcraft_app::project::load(&reopened, &path).unwrap();
    requires_new_picks(&reopened);
    assert!(h.undo(&world));
    GenerateOperation::new(&world, "Cut").expect("undo removes the hold");
}

#[test]
fn an_unrecognised_place_needs_a_new_pick_after_turning() {
    let (world, mut h) = upright_drill();
    let entity = model::find_by_name(&world, "Cut").unwrap();
    let mut op = model::operation_of(&world, &entity).unwrap();
    let OpParams::Drill { holes, .. } = &mut op.params else { panic!("expected Drill") };
    holes[0].xy.x = 100.0;
    h.execute(&world, EditOperationParams::new(&world, "Cut", op.params.clone()).unwrap());
    GenerateOperation::new(&world, "Cut").expect("a typed hole is allowed as modelled");
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 180.0]).unwrap());
    requires_new_picks(&world);
    let found = operation::detect_holes(&world, "Cut", &op.params, Some("Setup1"), &op.src).unwrap();
    h.execute(&world, EditOperationParams::new(&world, "Cut", found.params).unwrap());
    GenerateOperation::new(&world, "Cut").expect("the new list generates");
    assert!(h.undo(&world));
    requires_new_picks(&world);
}

#[test]
fn bore_and_thread_keep_the_selected_hole_after_a_quarter_turn() {
    for kind in [OpType::Bore, OpType::Thread] {
        let (p, tool) = params(kind);
        let (world, mut h) = document(Case::Baked, tool);
        let src = SrcRef::Entity("part".into());
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, src.clone(), p.clone()).unwrap());
        let mut found = operation::detect_holes(&world, "Cut", &p, Some("Setup1"), &src).unwrap();
        let before = match &mut found.params {
            OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => {
                holes.truncate(1);
                holes[0]
            }
            _ => panic!("expected Bore or Thread"),
        };
        h.execute(&world, EditOperationParams::new(&world, "Cut", found.params).unwrap());
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).unwrap());
        let entity = model::find_by_name(&world, "Cut").unwrap();
        let op = model::operation_of(&world, &entity).unwrap();
        match op.params {
            OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => {
                assert_eq!(holes.len(), 1);
                assert!((holes[0].xy.x + before.xy.y).abs() < 1e-6);
                assert!((holes[0].xy.y - before.xy.x).abs() < 1e-6);
            }
            _ => panic!("expected Bore or Thread"),
        }
    }
}

#[test]
fn a_cached_legacy_drill_stays_held_until_an_edit_gives_new_places() {
    use camcraft_app::operation::OpStatus;
    use camcraft_app::project;

    // Reproduce an old save with the operation generated at the old places
    // after the setup moved. The stamp matches those wrong parameters.
    let (world, mut h) = upright_drill();
    let e = model::find_by_name(&world, "Cut").unwrap();
    let old = model::operation_of(&world, &e).unwrap().params;
    let at = Location { pos: Point3::new(100.0, 0.0, 0.0), rot: [0.0, 0.0, 1.0, 0.0] };
    h.execute(&world, AlignPartToSetup::new(&world, "Setup1", Some(at)).unwrap());
    h.execute(&world, EditOperationParams::new(&world, "Cut", old).unwrap());
    h.execute(&world, GenerateOperation::new(&world, "Cut").unwrap());
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    let reopened = new_world();
    project::open(&reopened, &older(&project::save_text(&world).unwrap())).unwrap();
    let cut = model::find_by_name(&reopened, "Cut").unwrap();
    let review = || operation::post_hold(&reopened, &cut).review;
    assert!(model::toolpath_of(&reopened, &cut).is_some());
    assert!(review() > 0);
    assert!(posting::post_setup_unwritten(&reopened).is_err());

    let op = model::operation_of(&reopened, &cut).unwrap();
    let found = operation::detect_holes(&reopened, "Cut", &op.params, op.setup.as_deref(), &op.src).unwrap();
    let edit = EditOperationParams::new(&reopened, "Cut", found.params).unwrap();
    assert!(review() > 0, "preview must leave the hold in place");
    assert_eq!(model::operation_of(&reopened, &cut).unwrap(), op);
    let mut edits = History::default();
    edits.execute(&reopened, edit);
    assert_eq!(review(), 0);
    let fresh = drill_holes(&reopened);
    assert_eq!(fresh.len(), 2);
    assert!(fresh.iter().all(|h| h.xy.x > 0.0));
    assert!(edits.undo(&reopened));
    assert!(review() > 0);
    assert_eq!(model::operation_of(&reopened, &cut).unwrap(), op);
}

/// The file as a version before #8412 wrote it: without the statement that
/// the stored places follow the part.
fn older(text: &str) -> String {
    let mut file: serde_json::Value = serde_json::from_str(text).unwrap();
    let mut found = 0;
    for e in file["entities"].as_array_mut().unwrap() {
        if let Some(op) = e.get_mut("operation").and_then(|o| o.as_object_mut()) {
            found += usize::from(op.remove("places_follow").is_some());
        }
    }
    assert_eq!(found, 1, "the save states it once");
    file.to_string()
}

fn reviews(world: &World) -> usize {
    operation::post_hold(world, &model::find_by_name(world, "Cut").unwrap()).review
}

/// #8412: the two holes are symmetric about the turn axis. After a half turn
/// in an older version each saved place is on the OTHER hole, so a check
/// against the model finds nothing. The operation waits for one review.
#[test]
fn an_older_turned_project_is_held_also_when_each_place_is_on_a_hole() {
    use camcraft_app::{commands::MarkOperationReviewed, project};
    let (world, mut h) = upright_drill();
    let before = drill_holes(&world);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 180.0]).unwrap());
    let after = drill_holes(&world);
    let near = |a: &camcraft_app::drilling::Hole, b: &camcraft_app::drilling::Hole| (a.xy.x - b.xy.x).hypot(a.xy.y - b.xy.y) < 1e-6;
    assert!(near(&before[0], &after[1]) && near(&before[1], &after[0]), "the fixture is symmetric: {before:?} {after:?}");
    let text = project::save_text(&world).unwrap();

    let own = new_world();
    project::open(&own, &text).unwrap();
    assert_eq!(reviews(&own), 0, "a save of this version needs no review");
    assert_eq!(drill_holes(&own), after);

    let old = new_world();
    project::open(&old, &older(&text)).unwrap();
    assert_eq!(reviews(&old), 1);
    assert!(posting::post_setup_unwritten(&old).is_err(), "it does not post in silence");
    // Still held after a save and a load without a review.
    let again = new_world();
    project::open(&again, &project::save_text(&old).unwrap()).unwrap();
    assert_eq!(reviews(&again), 1);
    // One review is enough, also after the next load.
    History::default().execute(&old, MarkOperationReviewed::new(&old, "Cut").unwrap());
    let done = new_world();
    project::open(&done, &project::save_text(&old).unwrap()).unwrap();
    assert_eq!(reviews(&done), 0);
}

/// #8412: a project whose part lies as modelled is not asked, and its file
/// has no new key.
#[test]
fn a_project_with_no_turn_is_not_held_and_keeps_its_file() {
    use camcraft_app::project;
    let (world, _) = upright_drill();
    let text = project::save_text(&world).unwrap();
    assert!(!text.contains("places_follow"));
    let reopened = new_world();
    project::open(&reopened, &text).unwrap();
    assert_eq!(reviews(&reopened), 0);
}
