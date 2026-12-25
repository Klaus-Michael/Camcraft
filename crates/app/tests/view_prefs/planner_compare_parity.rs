//! #8186 (review of #8202): the 2D Adaptive `stepover` cell of the V2
//! parity table reads `no`, because no value of it changes the old path.
//! Provenance: our own tests over the plane geometry of a round pocket.

use super::super::v2_parity::old_cell;
#[path = "planner_compare_face.rs"] mod face; // #4885
#[path = "planner_compare_circular.rs"] mod circular; // #4888
use super::{FLOOR, TOOL, floor_pick, pocket_block};
use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpType};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

/// The old path of a 2D Adaptive of the round pocket with `stepover`.
fn adaptive_moves(stepover: f64) -> Vec<String> {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", pocket_block()));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
    let src = floor_pick(&world);
    let mut p = operation::seed_params(OpType::Adaptive2D.ordinal());
    if let OpParams::Adaptive2D { clearance_z, retract_z, top_z, bottom_z, stepdown, optimal_load, stepover: s, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
        *retract_z = Some(Height::fixed(10.0));
        (*stepdown, *optimal_load, *s) = (2.5, 0.5, stepover);
    }
    h.execute(&world, CreateOperation::new(&world, "A", TOOL, src, p).expect("adaptive"));
    let e = model::find_by_name(&world, "A").expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let (path, _) = operation::generate(&world, &op, "A").expect("the old planner generates");
    path.moves.iter().map(|m| format!("{m:?}")).collect()
}

#[test]
fn v2_parity_adaptive_stepover_changes_no_old_path() {
    let (a, b) = (adaptive_moves(0.5), adaptive_moves(3.0));
    assert!(!a.is_empty(), "the old 2D Adaptive cuts");
    let reads = a != b;
    assert_eq!(old_cell(OpType::Adaptive2D, "stepover"), if reads { "yes" } else { "no" }, "the old path {} with stepover", if reads { "changes" } else { "does not change" });
}
