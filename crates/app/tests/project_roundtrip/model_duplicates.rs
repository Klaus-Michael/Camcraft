//! #5127: duplicate ordinary-model rows round-trip as independent models.
//! Provenance: CamCraft's own project fixtures.

use camcraft_app::commands::{CreateModelGroup, DuplicateModel, History, ImportModel, MoveModel};
use camcraft_app::geometry::{Point3, cube, quat_from_yaw};
use camcraft_app::model;
use camcraft_app::model_group;
use camcraft_app::project;
use camcraft_app::schema::{Location, ModelSource};
use camcraft_app::world::new_world;

#[test]
fn duplicate_rows_keep_pose_links_fidelity_and_group_membership() {
    let world = new_world();
    let mut history = History::default();
    let source = ImportModel::from_mesh("Part", cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0)))
        .with_fidelity(Some(0.03))
        .with_file_tolerance(true)
        .with_source(Some(ModelSource {
            path: "models/part.stl".to_string(),
            sha256: "b".repeat(64),
            base: None,
        }));
    history.execute(&world, source);
    history.execute(
        &world,
        CreateModelGroup::new(&world, Some("Assembly parts"), &["Part".to_string()])
            .expect("group"),
    );
    for (new_name, pos, yaw) in [
        (None, Point3::new(10.0, 0.0, 1.0), 0.25),
        (Some("Second copy"), Point3::new(-4.0, 7.0, 2.0), -0.5),
    ] {
        let duplicate = DuplicateModel::new(&world, "Part", new_name).expect("duplicate");
        let name = duplicate.name().to_string();
        history.execute(&world, duplicate);
        history.execute(
            &world,
            MoveModel::new(
                &world,
                &name,
                Location {
                    pos,
                    rot: quat_from_yaw(yaw),
                },
            )
            .expect("move"),
        );
    }

    let copy_poses: Vec<_> = ["Part (2)", "Second copy"]
        .into_iter()
        .map(|name| {
            let entity = model::find_by_name(&world, name).expect(name);
            model::transform_of(&world, &entity).expect("pose")
        })
        .collect();
    let live_groups = model_group::groups(&world);
    let path = std::env::temp_dir().join(format!(
        "camcraft-duplicate-roundtrip-{}.camproj",
        std::process::id()
    ));
    project::save(&world, &path).expect("save");
    let loaded = new_world();
    project::load(&loaded, &path).expect("load");
    let _ = std::fs::remove_file(path);

    assert_eq!(model::model_entities(&loaded).len(), 3);
    for (name, pose) in ["Part (2)", "Second copy"].into_iter().zip(copy_poses) {
        let entity = model::find_by_name(&loaded, name).expect(name);
        let loaded_pose = model::transform_of(&loaded, &entity).expect("loaded pose");
        assert_eq!(loaded_pose.pos, pose.pos);
        for (actual, expected) in loaded_pose.rot.into_iter().zip(pose.rot) {
            assert!(
                (actual - expected).abs() < 1.0e-12,
                "{name}: {actual} differs from {expected}"
            );
        }
        assert_eq!(
            camcraft_app::model_fidelity::chord_of(&loaded, &entity),
            Some(0.03)
        );
        assert!(camcraft_app::model_fidelity::file_tolerance_of(
            &loaded, &entity
        ));
        assert_eq!(
            camcraft_app::model_source::of(&loaded, &entity),
            Some(ModelSource {
                path: "models/part.stl".to_string(),
                sha256: "b".repeat(64),
                base: None,
            })
        );
    }
    assert_eq!(model_group::groups(&loaded), live_groups);
    assert_eq!(
        model_group::group_members(&loaded, "ModelGroup1"),
        Some(vec!["Part".to_string()])
    );
    assert!(model_group::group_of_model(&loaded, "Part (2)").is_none());
    assert!(model_group::group_of_model(&loaded, "Second copy").is_none());
}
