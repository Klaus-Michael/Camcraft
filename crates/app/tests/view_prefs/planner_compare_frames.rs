//! #7781: the V2 2D Contour under a rotated WCS and with each level link,
//! against the old planner on the roughed round pocket. Provenance: our
//! own tests over the plane geometry of a round pocket.

use super::{FACETS, FLOOR, OP, POCKET_R, TOOL, floor_cuts, pocket_block, pocket_job, to_segment, wall_point};
use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::SetWcsOrigin;
use camcraft_app::geometry::Point3;
use camcraft_app::links::Link;
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, OpParams};
use camcraft_app::schema::Location;
use flecs_ecs::prelude::World;

/// The path of the contour on the old planner and on V2 after `edit`.
fn both(world: &World, edit: impl Fn(&mut OpParams)) -> (Toolpath, Toolpath) {
    let e = model::find_by_name(world, OP).expect("op");
    let mut op = model::operation_of(world, &e).expect("operation");
    edit(&mut op.params);
    let run = |v2| {
        set_planner_choice(world, v2);
        operation::generate(world, &op, OP).unwrap_or_else(|e| panic!("V2 {v2}: {e}")).0
    };
    (run(false), run(true))
}

/// No gouge and no rest on the floor level, in the setup frame.
fn to_the_wall(path: &Toolpath) {
    let cuts = floor_cuts(path);
    let wall = |i: usize| (wall_point(POCKET_R, i, FLOOR), wall_point(POCKET_R, i + 1, FLOOR));
    let nearest = cuts.iter().map(|&p| (0..FACETS).map(|i| to_segment(p, wall(i).0, wall(i).1)).fold(f64::INFINITY, f64::min)).fold(f64::INFINITY, f64::min);
    assert!(nearest >= 3.0 - 0.005, "gouge: {nearest}");
    for i in 0..FACETS {
        let w = wall_point(POCKET_R, i, FLOOR);
        let near = cuts.iter().map(|p| (p.0 - w.x).hypot(p.1 - w.y)).fold(f64::INFINITY, f64::min);
        assert!(near <= 3.0 + 0.01, "rest at {w:?}: {near}");
    }
}

/// Under a WCS turned 30 deg about a point off the pocket, V2 reads the
/// earlier passes in the frame of the walls: its path in the setup frame
/// comes to the wall all round, and neither planner refuses.
#[test]
fn v2_contour_under_a_rotated_wcs_comes_to_the_wall_in_the_setup_frame() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = pocket_job(Some(TOOL), pocket_block());
    let half = 15.0_f64.to_radians();
    let at = Location { pos: Point3::new(10.0, 5.0, 0.0), rot: [0.0, 0.0, half.sin(), half.cos()] };
    h.execute(&world, SetWcsOrigin::new(&world, at).expect("wcs"));
    let (old, new) = both(&world, |_| {});
    to_the_wall(&old);
    to_the_wall(&new);
    assert!(new.notes.iter().any(|n| n.contains("DEBUGGING V2 PATHS")), "{:?}", new.notes);
}

/// With two levels, the retract-plane level link crosses at the retract
/// plane and the keep-down level link stays down between the levels, on
/// both planners; V2 comes to the wall all round.
#[test]
fn v2_contour_plans_each_level_link_of_the_old_planner() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h) = pocket_job(Some(TOOL), pocket_block());
    for link in [Link::Retract, Link::KeepDown] {
        let (old, new) = both(&world, |p| {
            if let OpParams::Contour { stepdown, links, .. } = p {
                (*stepdown, links.level) = (2.5, link);
            }
        });
        assert!(!old.moves.is_empty(), "{link:?}: the old planner plans it");
        to_the_wall(&new);
        let highest_rapid = |path: &Toolpath| {
            let first = path.moves.iter().position(|m| m.kind == MoveKind::Feed).unwrap_or(0);
            let last = path.moves.iter().rposition(|m| m.kind == MoveKind::Feed).unwrap_or(0);
            path.moves[first..last].iter().filter(|m| m.kind == MoveKind::Rapid).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max)
        };
        let top = highest_rapid(&new);
        match link {
            Link::Retract => assert!((top - 10.0).abs() < 1e-9, "V2 crosses at the retract plane: {top}"),
            _ => assert_eq!(top, f64::NEG_INFINITY, "V2 stays down between the levels: {:?}", new.notes),
        }
    }
}
