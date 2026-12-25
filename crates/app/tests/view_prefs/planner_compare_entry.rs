//! #8183: the Ramp and the Helix entry of 2D Contour on the roughed round
//! pocket, on both planners. Each plans on v1, and on v2 it enters by a
//! descent across the cleared floor (never a plunge below the top of the
//! cut) and cuts without a gouge. Provenance: our own tests, specced from
//! the issue's acceptance checks.

use super::{FACETS, FLOOR, OP, POCKET_R, TOOL, floor_cuts, pocket_block, pocket_job, to_segment, wall_point};
use camcraft_app::cl::MoveKind;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, OpParams};

#[test]
fn the_ramp_and_the_helix_entry_plan_on_v1_and_on_v2_without_a_gouge() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h) = pocket_job(Some(TOOL), pocket_block());
    let e = model::find_by_name(&world, OP).expect("op");
    let base = model::operation_of(&world, &e).expect("operation");
    let wall = |i: usize| (wall_point(POCKET_R, i, FLOOR), wall_point(POCKET_R, i + 1, FLOOR));
    let to_wall = |p: (f64, f64)| (0..FACETS).map(|i| to_segment(p, wall(i).0, wall(i).1)).fold(f64::INFINITY, f64::min);
    for asked in [Entry3D::Ramp, Entry3D::Helix] {
        let mut op = base.clone();
        if let OpParams::Contour { entry, .. } = &mut op.params {
            *entry = asked;
        }
        set_planner_choice(&world, false);
        let v1 = operation::generate(&world, &op, OP);
        assert!(v1.is_ok(), "{asked:?}: the old planner plans it: {:?}", v1.err());
        set_planner_choice(&world, true);
        let (path, _) = operation::generate(&world, &op, OP).unwrap_or_else(|e| panic!("{asked:?}: V2 refuses: {e}"));
        assert!(path.notes.iter().any(|n| n.contains("DEBUGGING V2 PATHS")), "{asked:?}: a V2 path");
        let nearest = floor_cuts(&path).iter().map(|&p| to_wall(p)).fold(f64::INFINITY, f64::min);
        assert!(nearest >= 3.0 - 0.005, "{asked:?}: gouge on the floor: {nearest}");
        // The descent: moves that go down while they move across, each with
        // its whole tool disc off the wall.
        let down: Vec<_> = path
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9)
            .collect();
        assert!(!down.is_empty(), "{asked:?}: a ramp or a helix descent");
        for m in &down {
            assert!(to_wall((m.to.x, m.to.y)) >= 3.0 - 0.005, "{asked:?}: the descent gouges the wall: {m:?}");
        }
        let top = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.from.z).fold(f64::NEG_INFINITY, f64::max);
        for m in path.moves.iter().filter(|m| m.kind == MoveKind::Plunge) {
            assert!(m.to.z >= top - 1e-6, "{asked:?}: a plunge below the top of the cut: {m:?}");
        }
    }
}
