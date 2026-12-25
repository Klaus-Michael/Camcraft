//! #4987: atomic Move and Rotate over every persistent group member.
//!
//! Provenance: CamCraft's own command and rigid-pose laws.
//! Gate map (M4.4): covers app::commands::model_group_transform,
//! app::commands::move_model, app::model_group, app::setup_align.

use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

use camcraft_app::commands::{
    AlignPartToSetup, CreateModelGroup, CreateSetup, EditOperationLinks, GenerateOperation,
    History, ImportModel, ModelGroupTransformPlan, MoveModel, MoveModelGroup,
    RotateModelGroup, SetModelGroupMembers, SetStock, TagFixture,
};
use camcraft_app::geometry::{Point3, Triangle, cube, quat_from_euler};
use camcraft_app::model;
use camcraft_app::operation::{OpStatus, SrcRef};
use camcraft_app::schema::{Location, STOCK_NAME, StockDef};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

fn point(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn loc(world: &flecs_ecs::prelude::World, name: &str) -> Location {
    let entity = model::find_by_name(world, name).expect("named entity");
    model::transform_of(world, &entity).unwrap_or_default()
}

fn pose(world: &flecs_ecs::prelude::World, name: &str) -> Location {
    loc(world, name)
}

fn near(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
    a.iter().zip(b).all(|(left, right)| (left - right).abs() <= tolerance)
}

fn document() -> (flecs_ecs::prelude::World, History, String) {
    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        ImportModel::from_mesh("Left", cube(point(0.0, 0.0, 0.0), point(10.0, 10.0, 10.0))),
    );
    history.execute(
        &world,
        ImportModel::from_mesh("Right", cube(point(0.0, 0.0, 0.0), point(10.0, 10.0, 10.0))),
    );
    history.execute(
        &world,
        MoveModel::new(
            &world,
            "Right",
            Location {
                pos: point(20.0, 0.0, 0.0),
                ..Location::default()
            },
        )
        .expect("place right"),
    );
    let create = CreateModelGroup::new(
        &world,
        Some("Sheet parts"),
        &["Left".to_owned(), "Right".to_owned()],
    )
    .expect("group");
    let key = create.name().to_owned();
    history.execute(&world, create);
    (world, history, key)
}

fn shown(world: &flecs_ecs::prelude::World, name: &str) -> Location {
    let entity = model::find_by_name(world, name).expect("model");
    camcraft_app::setup_align::view_pose(world, &entity).unwrap_or_default()
}

#[test]
fn group_move_uses_one_setup_translation_and_roundtrips_exactly() {
    let (world, mut history, key) = document();
    history.execute(
        &world,
        MoveModel::new(
            &world,
            "Left",
            Location {
                pos: point(3.0, 4.0, 5.0),
                rot: quat_from_euler(0.0, 0.0, 17.0_f64.to_radians()),
            },
        )
        .expect("turn left"),
    );
    history.execute(
        &world,
        CreateSetup::new(&world, None, None).expect("setup"),
    );
    history.execute(
        &world,
        AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("align"),
    );
    let before = [pose(&world, "Left"), pose(&world, "Right")];
    let view_before = [shown(&world, "Left"), shown(&world, "Right")];
    history.mark_clean();

    history.execute(
        &world,
        MoveModelGroup::new(&world, &key, Some("Setup1"), 0, 12.0).expect("move group"),
    );
    let after = [pose(&world, "Left"), pose(&world, "Right")];
    let view_after = [shown(&world, "Left"), shown(&world, "Right")];
    for index in 0..2 {
        assert_eq!(
            after[index].rot.map(f64::to_bits),
            before[index].rot.map(f64::to_bits),
            "group translation keeps every exact member rotation"
        );
        assert!(
            near(
                [
                    view_after[index].pos.x - view_before[index].pos.x,
                    view_after[index].pos.y - view_before[index].pos.y,
                    view_after[index].pos.z - view_before[index].pos.z,
                ],
                [12.0, 0.0, 0.0],
                1e-9,
            ),
            "setup-frame X translation"
        );
    }
    assert!(history.undo(&world));
    assert_eq!([pose(&world, "Left"), pose(&world, "Right")], before);
    assert!(!history.is_dirty(), "one undo restores the whole group move");
    assert!(history.redo(&world));
    assert_eq!([pose(&world, "Left"), pose(&world, "Right")], after);
}

#[test]
fn group_rotation_uses_the_shared_bounds_centre_and_preserves_relative_pose() {
    let (world, mut history, key) = document();
    let plan = ModelGroupTransformPlan::new(&world, &key, None).expect("plan");
    assert_eq!(
        [plan.pivot().x, plan.pivot().y, plan.pivot().z],
        [15.0, 5.0, 5.0],
        "hidden and visible membership do not alter the combined bounds centre"
    );
    let before = [pose(&world, "Left"), pose(&world, "Right")];
    history.mark_clean();
    let command =
        RotateModelGroup::new(&world, &key, None, 2, FRAC_PI_2).expect("rotate group");
    history.execute(&world, command);
    let after = [pose(&world, "Left"), pose(&world, "Right")];
    assert!(near(
        [
            after[0].pos.x - after[1].pos.x,
            after[0].pos.y - after[1].pos.y,
            after[0].pos.z - after[1].pos.z,
        ],
        [0.0, -20.0, 0.0],
        1e-9,
    ));
    for location in after {
        assert!(location.rot[2].abs() > 0.7, "every member receives the same Z turn");
    }
    assert!(history.undo(&world));
    assert_eq!([pose(&world, "Left"), pose(&world, "Right")], before);
    assert!(!history.is_dirty(), "one undo restores both exact poses");
    assert!(history.redo(&world));
    assert_eq!([pose(&world, "Left"), pose(&world, "Right")], after);
}

#[test]
fn stale_membership_and_any_invalid_member_refuse_before_a_write() {
    let (world, mut history, key) = document();
    let plan = ModelGroupTransformPlan::new(&world, &key, None).expect("plan");
    history.execute(
        &world,
        SetModelGroupMembers::new(&world, &key, &["Left".to_owned()]).expect("membership"),
    );
    let before = [pose(&world, "Left"), pose(&world, "Right")];
    let stale = MoveModelGroup::from_plan(&world, &plan, 0, 5.0)
        .err()
        .expect("stale membership");
    assert!(stale.to_string().contains("changed membership"), "{stale}");
    assert_eq!([pose(&world, "Left"), pose(&world, "Right")], before);

    history.execute(
        &world,
        SetModelGroupMembers::new(
            &world,
            &key,
            &["Left".to_owned(), "Right".to_owned()],
        )
        .expect("restore membership"),
    );
    let bad = Triangle::new(
        point(f64::NAN, 0.0, 0.0),
        point(1.0, 0.0, 0.0),
        point(0.0, 1.0, 0.0),
    );
    let right = model::find_by_name(&world, "Right").expect("right");
    model::set_facets(&world, &right, Arc::from([bad]));
    let before = [pose(&world, "Left"), pose(&world, "Right")];
    let invalid = RotateModelGroup::new(&world, &key, None, 1, FRAC_PI_2)
        .err()
        .expect("all invalid members are refused");
    assert!(invalid.to_string().contains("Right"), "{invalid}");
    assert_eq!([pose(&world, "Left"), pose(&world, "Right")], before);
}

#[test]
fn stock_follow_and_fixture_warnings_match_each_inner_move() {
    let (world, mut history, key) = document();
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 40.0,
                dy: 20.0,
                dz: 20.0,
            },
            Location::default(),
        )
        .expect("shared stock"),
    );
    let stock = model::find_by_name(&world, STOCK_NAME).expect("stock");
    let stock_before = model::transform_of(&world, &stock);
    let shared =
        MoveModelGroup::new(&world, &key, None, 0, 4.0).expect("shared stock stays fixed");
    assert_eq!(shared.following_stock().count(), 0);
    history.execute(&world, shared);
    assert_eq!(model::transform_of(&world, &stock), stock_before);
    history.undo(&world);

    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::FromModel {
                source: "Left".into(),
            },
            Location::default(),
        )
        .expect("copied stock"),
    );
    let copied = MoveModelGroup::new(&world, &key, None, 1, 7.0).expect("copied stock follows");
    assert_eq!(copied.following_stock().collect::<Vec<_>>(), [STOCK_NAME]);
    let stock_before = loc(&world, STOCK_NAME);
    history.execute(&world, copied);
    let stock_after = loc(&world, STOCK_NAME);
    assert!((loc(&world, STOCK_NAME).pos.y - loc(&world, "Left").pos.y).abs() < 1e-9);
    assert!(history.undo(&world));
    assert_eq!(loc(&world, STOCK_NAME), stock_before);
    assert!(history.redo(&world));
    assert_eq!(loc(&world, STOCK_NAME), stock_after);
    assert!(history.undo(&world));

    history.execute(
        &world,
        ImportModel::from_mesh(
            "Fixture",
            cube(point(-20.0, -20.0, -5.0), point(50.0, 40.0, 0.0)),
        ),
    );
    history.execute(
        &world,
        TagFixture::new(&world, "Fixture", None).expect("fixture"),
    );
    let warned =
        MoveModelGroup::new(&world, &key, None, 2, -3.0).expect("warning is not refusal");
    let warnings: Vec<String> = warned.warnings().map(str::to_owned).collect();
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("'Left'") || warning.contains("'Right'")),
        "{warnings:?}"
    );
}

#[test]
fn a_stock_claimed_twice_refuses_the_complete_group_command() {
    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        ImportModel::from_mesh("Only", cube(point(0.0, 0.0, 0.0), point(10.0, 10.0, 10.0))),
    );
    let create =
        CreateModelGroup::new(&world, None, &["Only".to_owned()]).expect("one member group");
    let key = create.name().to_owned();
    history.execute(&world, create);
    for _ in 0..2 {
        let stock = model::spawn(&world, "SameStock");
        stock.entity_view(&world).set(StockDef {
            shape: StockShape::FromModel {
                source: "Only".into(),
            },
        });
        model::set_facets(
            &world,
            &stock,
            cube(point(0.0, 0.0, 0.0), point(10.0, 10.0, 10.0)).facets,
        );
    }
    let before = pose(&world, "Only");
    let error = MoveModelGroup::new(&world, &key, None, 0, 2.0)
        .err()
        .expect("duplicate stock claim");
    assert!(error.to_string().contains("more than once"), "{error}");
    assert_eq!(pose(&world, "Only"), before);
}

#[test]
fn one_group_move_makes_a_member_operation_stale_and_undo_clears_it() {
    let (world, mut history, _pick) = super::selection_fixture();
    history.execute(
        &world,
        ImportModel::from_mesh("Other", cube(point(20.0, 0.0, 0.0), point(30.0, 10.0, 5.0))),
    );
    history.execute(
        &world,
        CreateModelGroup::new(
            &world,
            None,
            &["part".to_owned(), "Other".to_owned()],
        )
        .expect("group"),
    );
    history.execute(
        &world,
        EditOperationLinks::new(
            &world,
            "G1",
            None,
            Some(SrcRef::Entity("part".to_owned())),
        )
        .expect("source part"),
    );
    history.execute(
        &world,
        GenerateOperation::new(&world, "G1").expect("generate"),
    );
    let operation = model::find_by_name(&world, "G1").expect("operation");
    assert_eq!(camcraft_app::operation::status_of(&world, &operation), OpStatus::Ok);
    history.execute(
        &world,
        MoveModelGroup::new(&world, "ModelGroup1", None, 0, 6.0).expect("move"),
    );
    assert_eq!(camcraft_app::operation::status_of(&world, &operation), OpStatus::Stale);
    history.undo(&world);
    assert_eq!(camcraft_app::operation::status_of(&world, &operation), OpStatus::Ok);
}

/// #8412 for a group: each member carries the places of its own operations,
/// and an operation with places on two members refuses the complete turn.
#[test]
fn a_group_turn_carries_the_places_of_each_member_operation() {
    use camcraft_app::commands::{AddTool, CreateOperation, SetOperationGeometry};
    use camcraft_app::geo2d::Point2;
    use camcraft_app::operation::{GeoSel, OpParams, OpType, seed_params};

    let (world, mut history, key) = document();
    let tool = "EM-0600-4FL";
    history.execute(&world, AddTool::new(&world, tool, super::cat_tool(tool)).expect("tool"));
    for (name, part, at) in [("CutL", "Left", (3.0, 4.0)), ("CutR", "Right", (25.0, 6.0))] {
        let mut params = seed_params(OpType::Circular.ordinal());
        let OpParams::Circular { center, .. } = &mut params else { panic!("circular") };
        *center = Point2::new(at.0, at.1);
        let src = SrcRef::Entity(part.to_owned());
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).expect("operation"));
    }
    let op = |name: &str| {
        let entity = model::find_by_name(&world, name).expect("operation");
        model::operation_of(&world, &entity).expect("parameters")
    };
    let is_at = |name: &str, x: f64, y: f64| {
        let OpParams::Circular { center, .. } = op(name).params else { panic!("circular") };
        assert!((center.x - x).abs() < 1e-9 && (center.y - y).abs() < 1e-9, "{name}: {center:?}");
    };
    let before = (op("CutL"), op("CutR"));
    // A quarter turn about the shared centre (15, 5).
    history.execute(&world, RotateModelGroup::new(&world, &key, None, 2, FRAC_PI_2).expect("turn"));
    is_at("CutL", 16.0, -7.0);
    is_at("CutR", 14.0, 15.0);
    let after = (op("CutL"), op("CutR"));
    assert!(history.undo(&world));
    assert_eq!((op("CutL"), op("CutR")), before, "one undo puts both places back");
    assert!(history.redo(&world));
    assert_eq!((op("CutL"), op("CutR")), after);
    assert!(history.undo(&world));

    let picks = ["Left", "Right"]
        .map(|part| GeoSel { entity: part.to_owned(), feature: super::top_face(&world, part) });
    history.execute(&world, SetOperationGeometry::new(&world, "CutL", picks.to_vec()).expect("two parts"));
    let poses = [pose(&world, "Left"), pose(&world, "Right")];
    let error = RotateModelGroup::new(&world, &key, None, 2, FRAC_PI_2).err().expect("places on two parts");
    assert!(error.to_string().contains("CutL") && error.to_string().contains("more than one part"), "{error}");
    assert_eq!([pose(&world, "Left"), pose(&world, "Right")], poses, "nothing is written");
}
