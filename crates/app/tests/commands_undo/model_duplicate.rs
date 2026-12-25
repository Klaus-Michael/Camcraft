//! #5127: DuplicateModel snapshots every ordinary-model record and lands
//! one independent entity under a bounded free name.
//! Provenance: CamCraft's own command and test fixtures.

use std::sync::Arc;

use camcraft_app::commands::{
    CreateModelGroup, DuplicateModel, History, ImportModel, MoveModel, SetStock, TagFixture,
    VouchModelFidelity,
};
use camcraft_app::geometry::source_faces::{FaceName, SourceFaces};
use camcraft_app::geometry::{Point3, cube, quat_from_yaw};
use camcraft_app::model;
use camcraft_app::model_group;
use camcraft_app::schema::{Location, ModelSource, STOCK_NAME};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

fn mesh() -> camcraft_app::geometry::Mesh {
    cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0))
}

fn face_record() -> Arc<SourceFaces> {
    Arc::new(
        SourceFaces::from_tri_face(
            &[0; 12],
            vec![FaceName {
                name: "F1".to_string(),
                verified: true,
                former: None,
            }],
        )
        .expect("record"),
    )
}

fn source_world() -> (flecs_ecs::prelude::World, History) {
    let world = new_world();
    let mut history = History::default();
    let faces = face_record();
    let import = ImportModel::from_mesh("Part", mesh())
        .with_fidelity(Some(0.03))
        .with_file_tolerance(true)
        .with_facet_budget(Some(camcraft_app::geometry::import::step_budget::MIN))
        .with_step_source(Some("ISO-10303-21;".to_string()))
        .with_source(Some(ModelSource {
            path: "parts/part.step".to_string(),
            sha256: "a".repeat(64),
            base: None,
        }))
        .with_source_faces(Some(Arc::clone(&faces)));
    history.execute(&world, import);
    let entity = model::find_by_name(&world, "Part").expect("part");
    model::set_transform(
        &world,
        &entity,
        Location {
            pos: Point3::new(5.0, -2.0, 8.0),
            rot: quat_from_yaw(0.75),
        },
    );
    camcraft_app::mesh_solids::set(&world, &entity, &[0..6, 6..12]);
    (world, history)
}

fn entity(world: &flecs_ecs::prelude::World, name: &str) -> flecs_ecs::prelude::Entity {
    model::find_by_name(world, name).expect(name)
}

#[test]
fn duplicate_copies_complete_model_state_and_shares_facets_for_one_undo_step() {
    let (world, mut history) = source_world();
    let source = entity(&world, "Part");
    let source_facets = model::facets_of(&world, &source).expect("facets");
    let command = DuplicateModel::new(&world, "Part", None).expect("duplicate");
    assert_eq!(command.name(), "Part (2)");
    history.execute(&world, command);

    let copy = entity(&world, "Part (2)");
    let copy_facets = model::facets_of(&world, &copy).expect("copy facets");
    assert!(Arc::ptr_eq(&source_facets, &copy_facets));
    assert_eq!(model::rev_of(&world, &copy), 1);
    assert_eq!(
        model::transform_of(&world, &copy),
        model::transform_of(&world, &source)
    );
    assert_eq!(
        camcraft_app::model_fidelity::chord_of(&world, &copy),
        Some(0.03)
    );
    assert!(camcraft_app::model_fidelity::file_tolerance_of(
        &world, &copy
    ));
    assert_eq!(
        camcraft_app::model_fidelity::budget_of(&world, &copy),
        Some(camcraft_app::geometry::import::step_budget::MIN)
    );
    assert_eq!(
        camcraft_app::step_source::of(&world, &copy).as_deref(),
        Some("ISO-10303-21;")
    );
    assert_eq!(
        camcraft_app::model_source::of(&world, &copy),
        camcraft_app::model_source::of(&world, &source)
    );
    assert_eq!(
        camcraft_app::mesh_solids::of(&world, &copy),
        vec![0..6, 6..12]
    );
    let source_faces = camcraft_app::source_faces::of(&world, &source).expect("source faces");
    let copy_faces = camcraft_app::source_faces::of(&world, &copy).expect("copy faces");
    assert!(Arc::ptr_eq(&source_faces, &copy_faces));

    assert!(history.undo(&world));
    assert!(model::find_by_name(&world, "Part (2)").is_none());
    assert!(history.redo(&world));
    let restored = entity(&world, "Part (2)");
    let restored_facets = model::facets_of(&world, &restored).expect("restored");
    assert!(Arc::ptr_eq(&source_facets, &restored_facets));
    assert_eq!(
        camcraft_app::model_source::of(&world, &restored),
        camcraft_app::model_source::of(&world, &source)
    );
}

#[test]
fn duplicate_preserves_the_stored_rotation_components_exactly() {
    let (world, mut history) = source_world();
    let source = entity(&world, "Part");
    model::set_transform(
        &world,
        &source,
        Location {
            pos: Point3::new(1.25, -3.5, 7.75),
            rot: quat_from_yaw(0.019),
        },
    );
    let stored = model::transform_of(&world, &source).expect("stored pose");
    history.execute(
        &world,
        DuplicateModel::new(&world, "Part", None).expect("duplicate"),
    );
    assert_eq!(
        model::transform_of(&world, &entity(&world, "Part (2)")),
        Some(stored),
        "the copy restores the stored quaternion without a second normalization"
    );
}

#[test]
fn duplicate_names_continue_from_the_numeric_stem_and_accept_free_explicit_names() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("Part", mesh()));
    history.execute(
        &world,
        DuplicateModel::new(&world, "Part", None).expect("first"),
    );
    assert!(model::find_by_name(&world, "Part (2)").is_some());
    let of_copy = DuplicateModel::new(&world, "Part (2)", None).expect("copy of copy");
    assert_eq!(of_copy.name(), "Part (3)");
    history.execute(&world, of_copy);
    assert_eq!(
        DuplicateModel::new(&world, "Part", Some("Bracket"))
            .expect("explicit")
            .name(),
        "Bracket"
    );
    assert_eq!(
        DuplicateModel::new(&world, "Part", None)
            .expect("next")
            .name(),
        "Part (4)"
    );
    assert!(DuplicateModel::new(&world, "Part", Some("Part (2)")).is_err());
    assert!(DuplicateModel::new(&world, "Part", Some("Stock")).is_err());
}

#[test]
fn a_grouped_source_stays_grouped_while_the_copy_is_ordinary_and_independent() {
    let (world, mut history) = source_world();
    let group = CreateModelGroup::new(&world, Some("Parts"), &["Part".to_string()]).expect("group");
    history.execute(&world, group);
    history.execute(
        &world,
        DuplicateModel::new(&world, "Part", None).expect("duplicate"),
    );
    assert!(model_group::group_of_model(&world, "Part").is_some());
    assert!(model_group::group_of_model(&world, "Part (2)").is_none());

    let old = model::transform_of(&world, &entity(&world, "Part")).expect("source pose");
    history.execute(
        &world,
        MoveModel::new(
            &world,
            "Part (2)",
            Location {
                pos: Point3::new(20.0, 21.0, 22.0),
                rot: quat_from_yaw(-0.5),
            },
        )
        .expect("move copy"),
    );
    assert_eq!(
        model::transform_of(&world, &entity(&world, "Part")),
        Some(old),
        "moving the copy does not move the source"
    );
}

#[test]
fn duplicate_refuses_non_models_fixtures_and_unknown_sources_without_a_write() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("Part", mesh()));
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 10.0,
                dy: 10.0,
                dz: 5.0,
            },
            Location::default(),
        )
        .expect("stock"),
    );
    let before = history.done_len();
    assert!(DuplicateModel::new(&world, "Missing", None).is_err());
    assert!(DuplicateModel::new(&world, STOCK_NAME, None).is_err());
    let group = CreateModelGroup::new(&world, None, &[]).expect("group");
    let group_name = group.name().to_string();
    history.execute(&world, group);
    assert!(DuplicateModel::new(&world, &group_name, None).is_err());
    history.execute(
        &world,
        TagFixture::new(&world, "Part", None).expect("fixture"),
    );
    assert!(DuplicateModel::new(&world, "Part", None).is_err());
    assert_eq!(
        history.done_len(),
        before + 2,
        "the refused constructors add no history entries"
    );
}

#[test]
fn duplicate_rebases_a_live_vouch_and_keeps_an_incomplete_hole() {
    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        ImportModel::from_mesh("Vouched", mesh())
            .with_fidelity(Some(camcraft_app::model_fidelity::UNKNOWN_MM)),
    );
    history.execute(
        &world,
        VouchModelFidelity::new(&world, "Vouched", "M. Kinney").expect("vouch"),
    );
    history.execute(
        &world,
        DuplicateModel::new(&world, "Vouched", None).expect("copy vouch"),
    );
    let vouched = entity(&world, "Vouched (2)");
    assert_eq!(
        camcraft_app::model_vouch::by_of(&world, &vouched).as_deref(),
        Some("M. Kinney")
    );
    assert_eq!(
        camcraft_app::model_vouch::record_of(&world, &vouched).map(|record| record.rev),
        Some(1)
    );

    history.execute(
        &world,
        ImportModel::from_mesh("Open", mesh())
            .with_fidelity(Some(camcraft_app::model_fidelity::UNKNOWN_MM)),
    );
    let open = entity(&world, "Open");
    camcraft_app::mesh_open::set(&world, &open, Some("top wall is absent"));
    history.execute(
        &world,
        DuplicateModel::new(&world, "Open", None).expect("copy hole"),
    );
    let copy = entity(&world, "Open (2)");
    assert_eq!(
        camcraft_app::mesh_open::hole_of(&world, &copy).as_deref(),
        Some("top wall is absent")
    );
    assert!(
        camcraft_app::model_fidelity::chord_of(&world, &copy)
            .is_some_and(camcraft_app::model_fidelity::is_unknown)
    );
}

// #6594: the B-rep face table rides the model commands.
#[path = "model_brep.rs"]
mod model_brep;
