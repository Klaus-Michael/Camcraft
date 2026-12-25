//! Unit tests pinning #8435: record streams are never built before or
//! during `verification_report_by` in single-program, per-op, or
//! multi-mount posts.

use std::path::PathBuf;

use flecs_ecs::prelude::World;

use super::trace::{self, Event};
use crate::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SelectPost,
    SetSetupPost, SetStock,
};
use crate::geometry::{cube, Point3};
use crate::operation::{Height, OpParams, SrcRef};
use crate::posting;
use crate::schema::PostRef;
use crate::stock::StockShape;
use crate::tools::catalog;
use crate::world::new_world;

fn face_params(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn two_face_world(gouge: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default())
            .expect("stock"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .map(|(_, t)| t)
        .expect("tool");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("add tool"));
    if gouge {
        h.execute(
            &world,
            ImportModel::from_mesh(
                "part",
                cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0)),
            ),
        );
    }
    for name in ["Face1", "Face2"] {
        h.execute(
            &world,
            CreateOperation::new(&world, name, "EM-0400-2FL", SrcRef::Stock, face_params(19.5))
                .expect("create op"),
        );
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate op"));
    }
    world
}

fn two_mount_world(gouge: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default())
            .expect("stock"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .map(|(_, t)| t)
        .expect("tool");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("add tool"));
    if gouge {
        h.execute(
            &world,
            ImportModel::from_mesh(
                "part",
                cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0)),
            ),
        );
    }
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup1"));
    h.execute(
        &world,
        SelectPost::new(&world, PostRef::Named("Fanuc".into())).expect("select Fanuc"),
    );
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(19.5))
            .expect("create Face1"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate Face1"));

    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("setup2"));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default())
            .expect("stock2"),
    );
    h.execute(
        &world,
        SetSetupPost::new(&world, "Setup2", Some(PostRef::Named("Grbl 1.1".into()))).expect("set Grbl"),
    );
    h.execute(
        &world,
        CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, face_params(19.5))
            .expect("create Face2"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate Face2"));
    world
}

fn scratch_dir(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("camcraft-8435-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("mkdir");
    p
}

#[test]
fn single_program_post_builds_record_streams_only_after_gate_passes() {
    let world = two_face_world(false);
    let dir = scratch_dir("single-ok");
    let path = dir.join("job.nc");

    let (res, events) = trace::capture(|| posting::post_setup(&world, &path));
    res.expect("single-program post succeeds");
    assert_eq!(
        events,
        vec![
            Event::GateFinished,
            Event::StreamBuilt("Face1".into()),
            Event::StreamBuilt("Face2".into()),
        ],
        "record streams must be built only after the verification gate finishes"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn per_op_post_builds_record_streams_only_after_gate_passes() {
    let world = two_face_world(false);
    let dir = scratch_dir("per-op-ok");

    let (res, events) = trace::capture(|| posting::post_per_op(&world, &dir, "job"));
    let files = res.expect("per-op post succeeds");
    assert_eq!(files.len(), 2);
    assert_eq!(
        events,
        vec![
            Event::GateFinished,
            Event::StreamBuilt("Face1".into()),
            Event::StreamBuilt("Face2".into()),
        ],
        "per-op record streams must be built only after the verification gate finishes"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn blocked_single_and_per_op_posts_build_zero_record_streams() {
    let world = two_face_world(true);
    let dir = scratch_dir("blocked");
    let path = dir.join("job.nc");

    let (single, single_events) = trace::capture(|| posting::post_setup(&world, &path));
    let err = single.expect_err("gouge must block single-program post");
    assert!(err.contains("post blocked") && err.contains("gouge:"), "{err}");
    assert_eq!(
        single_events,
        vec![Event::GateFinished],
        "a blocked single-program post must build zero record streams"
    );
    assert!(!path.exists(), "blocked single-program post writes no file");

    let (per_op, per_op_events) = trace::capture(|| posting::post_per_op(&world, &dir, "job"));
    let err = per_op.expect_err("gouge must block per-op post");
    assert!(err.contains("post blocked") && err.contains("gouge:"), "{err}");
    assert_eq!(
        per_op_events,
        vec![Event::GateFinished],
        "a blocked per-op post must build zero record streams"
    );
    assert!(std::fs::read_dir(&dir).expect("read_dir").next().is_none(), "no per-op files written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multi_mount_post_builds_record_streams_only_after_gate_passes() {
    let ok_world = two_mount_world(false);
    let dir = scratch_dir("mounts-ok");
    let path = dir.join("job.nc");

    let (res, events) = trace::capture(|| posting::post_mounts(&ok_world, &path));
    let files = res.expect("multi-mount post succeeds");
    assert_eq!(files.len(), 2);
    assert_eq!(
        events,
        vec![
            Event::GateFinished,
            Event::StreamBuilt("Face1".into()),
            Event::StreamBuilt("Face2".into()),
        ],
        "multi-mount record streams must be built only after the verification gate finishes"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let bad_world = two_mount_world(true);
    let dir = scratch_dir("mounts-blocked");
    let path = dir.join("job.nc");

    let (res, events) = trace::capture(|| posting::post_mounts(&bad_world, &path));
    let err = res.expect_err("gouge must block multi-mount post");
    assert!(err.contains("post blocked") && err.contains("gouge:"), "{err}");
    assert_eq!(
        events,
        vec![Event::GateFinished],
        "a blocked multi-mount post must build zero record streams"
    );
    assert!(std::fs::read_dir(&dir).expect("read_dir").next().is_none(), "no mount files written");
    let _ = std::fs::remove_dir_all(&dir);
}
