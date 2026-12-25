//! #8499: an open-chain 2D Contour with "Do not touch" items takes the
//! #8499 salt, so a path cached before the open-chain stepdown fix reads
//! Stale after load and never posts. No other operation's stamp moves.
//! Provenance: our own staleness design (see `stamp`), matching
//! `stamp_8397_tests`.

use flecs_ecs::prelude::World;

use super::SKIP_8499;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::model;
use crate::operation::{
    AreaControls, BoundaryMode, BoundaryShape, DoNotTouch, ExtraBoundary, FeatureSel, GenStamp, GeoSel, Height, OpParams,
    OpStatus, OpType, SrcRef, op_stamp, seed_params, status_of,
};
use crate::schema::Operation;
use crate::stock::StockShape;
use crate::tools::catalog;

const TOOL: &str = "EM-0600-4FL";

fn before_8499(world: &World, op: &Operation) -> Option<GenStamp> {
    SKIP_8499.with(|c| c.set(true));
    let s = op_stamp(world, op, "C");
    SKIP_8499.with(|c| c.set(false));
    s
}

fn beside_item(world: &World) -> AreaControls {
    let e = model::find_by_name(world, "item").expect("item");
    let features = model::features_of(world, &e).expect("features");
    let picks = features.faces.iter().map(|f| GeoSel { entity: "item".into(), feature: FeatureSel::Face(f.id) }).collect();
    AreaControls { do_not_touch: DoNotTouch { clearance: 1.0, picks }, ..Default::default() }
}

fn scene() -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 36.5))));
    h.execute(&world, ImportModel::from_mesh("item", cube(Point3::new(33.0, 10.0, 20.0), Point3::new(36.0, 16.0, 30.0))));
    let stock = StockShape::Box { dx: 100.0, dy: 100.0, dz: 36.5 };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut params = seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { top_z, bottom_z, stepdown, .. } = &mut params {
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(36.5), Height::fixed(24.0), 4.0);
    }
    h.execute(&world, CreateOperation::new(&world, "C", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
    (world, h)
}

#[test]
fn only_a_2d_contour_with_a_do_not_touch_item_takes_the_8499_salt() {
    let (world, _) = scene();
    let e = model::find_by_name(&world, "C").expect("the op");
    let mut op = model::operation_of(&world, &e).expect("op");
    let contour = op.params.clone();
    let pocket = seed_params(OpType::Pocket.ordinal());
    let mut moves = |params: &OpParams, area: AreaControls| {
        (op.params, op.area) = (params.clone(), area);
        let (old, now) = (before_8499(&world, &op), op_stamp(&world, &op, "C"));
        assert!(old.is_some() && now.is_some(), "both laws digest");
        old != now
    };
    assert!(moves(&contour, beside_item(&world)), "open-chain cache reads stale");
    let clearance_only = DoNotTouch { clearance: 1.0, picks: Vec::new() };
    let exclude = ExtraBoundary { mode: BoundaryMode::Exclude, shape: BoundaryShape::Stock };
    for (what, params, area) in [
        ("no area control", &contour, AreaControls::default()),
        ("a clearance and no item", &contour, AreaControls { do_not_touch: clearance_only, ..Default::default() }),
        ("an exclude boundary", &contour, AreaControls { extra: vec![exclude], ..Default::default() }),
        ("a 2D Pocket with the item", &pocket, beside_item(&world)),
    ] {
        assert!(!moves(params, area), "{what}: stamp unchanged");
    }
}

#[test]
fn a_project_saved_before_8499_reads_stale_never_posts_and_generates_again() {
    let (world, mut h) = scene();
    let e = model::find_by_name(&world, "C").expect("the op");
    let mut op = model::operation_of(&world, &e).expect("op");
    op.area = beside_item(&world);
    e.entity_view(&world).set(op);
    h.execute(&world, GenerateOperation::new(&world, "C").expect("generate"));
    assert_eq!(status_of(&world, &e), OpStatus::Ok, "fresh path is current");
    let mut op = model::operation_of(&world, &e).expect("op");
    op.stamp = before_8499(&world, &op);
    e.entity_view(&world).set(op);

    let path = std::env::temp_dir().join(format!("camcraft-8499-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("project opens");
    let _ = std::fs::remove_file(&path);
    let e = model::find_by_name(&back, "C").expect("op loads");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "old cache reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("stale cache never posts");
    assert!(err.contains("C: inputs moved since generation"), "{err}");
    History::default().execute(&back, GenerateOperation::new(&back, "C").expect("regenerates"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok);
}
