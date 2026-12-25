//! #8063: a 3D Finish with an include boundary is stamped with the #8063
//! salt, so a path that the old clip chorded into the part's corners reads
//! Stale after load and never posts. No other operation's stamp moves.
//! Provenance: our own staleness design (see `stamp`), the #5998 salt
//! pattern (`stamp_5998_tests`).

use super::*;

use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel};
use crate::geometry::{Point3, cube};
use crate::operation::{AreaControls, Containment, ExtraBoundary, OpStatus, OpType, status_of};
use crate::tools::catalog;

const BALL: &str = "BN-0600";

fn before_8063(world: &World, op: &Operation) -> Option<GenStamp> {
    op_stamp_salted(world, op, "F", GENERATOR_OUTPUT_VERSION, true, true, false)
}

fn extra(mode: BoundaryMode) -> AreaControls {
    AreaControls { extra: vec![ExtraBoundary { mode, shape: BoundaryShape::Silhouette }], ..Default::default() }
}

/// A 20 x 20 x 8 block and a Finish on it.
fn scene() -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 8.0))));
    let tool = catalog().into_iter().find(|(n, _)| *n == BALL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, BALL, tool).expect("tool"));
    let mut params = crate::operation::seed_params(OpType::Finish3D.ordinal());
    if let OpParams::Finish3D { top_z, bottom_z, clearance_z, retract_z, .. } = &mut params {
        (*top_z, *bottom_z, *clearance_z, *retract_z) = (Height::fixed(8.0), Height::fixed(4.0), Height::fixed(30.0), None);
    }
    h.execute(&world, CreateOperation::new(&world, "F", BALL, SrcRef::Entity("part".into()), params).expect("create"));
    (world, h)
}

#[test]
fn only_a_3d_finish_with_an_include_takes_the_8063_salt() {
    let (world, _) = scene();
    let e = model::find_by_name(&world, "F").expect("the op");
    let mut op = model::operation_of(&world, &e).expect("op");
    let mut case = |params: &OpParams, area: AreaControls| {
        (op.params, op.area) = (params.clone(), area);
        let (old, now) = (before_8063(&world, &op), op_stamp(&world, &op, "F"));
        assert!(old.is_some() && now.is_some(), "both laws digest");
        old != now
    };
    let finish = model::operation_of(&world, &e).expect("op").params;
    let pocket = crate::operation::seed_params(OpType::Pocket.ordinal());
    assert!(case(&finish, extra(BoundaryMode::Include)), "the cache of the clipped path reads stale");
    for (what, params, area) in [
        ("no area control", &finish, AreaControls::default()),
        ("an exclude", &finish, extra(BoundaryMode::Exclude)),
        ("a containment", &finish, AreaControls { containment: Some(Containment::Inside), ..Default::default() }),
        ("a 2D Pocket with an include", &pocket, extra(BoundaryMode::Include)),
    ] {
        assert!(!case(params, area), "{what}: the stamp is the one it had");
    }
}

#[test]
fn a_project_saved_with_an_include_on_a_finish_opens_reads_stale_and_generates_the_whole_path() {
    let (world, mut h) = scene();
    h.execute(&world, GenerateOperation::new(&world, "F").expect("generate"));
    let e = model::find_by_name(&world, "F").expect("the op");
    let whole = model::toolpath_of(&world, &e).expect("path").path;
    let mut op = model::operation_of(&world, &e).expect("op");
    op.area = extra(BoundaryMode::Include);
    op.stamp = before_8063(&world, &op);
    e.entity_view(&world).set(op.clone());

    let path = std::env::temp_dir().join(format!("camcraft-8063-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("a project with such an include opens");
    let _ = std::fs::remove_file(&path);
    let e = model::find_by_name(&back, "F").expect("the op loads");
    assert_eq!(model::operation_of(&back, &e).expect("op").area, op.area, "the include is kept");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the old clipped cache reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("F: inputs moved since generation"), "{err}");
    History::default().execute(&back, GenerateOperation::new(&back, "F").expect("it generates again"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok);
    assert_eq!(model::toolpath_of(&back, &e).expect("path").path.moves, whole.moves, "the path without the include");
}
