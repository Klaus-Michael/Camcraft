//! #7796: the V2 2D Pocket under a rotated WCS and with each level and
//! pass link, against the old planner on the round pocket. Provenance: our
//! own tests over the plane geometry of a round pocket.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{GenerateOperation, History, SetWcsOrigin};
use camcraft_app::geometry::Point3;
use camcraft_app::links::Link;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::schema::Location;
use flecs_ecs::prelude::World;

use super::super::{FLOOR, OP, cached};
use super::{TOP, check_cut, job, v2};

/// The old planner plans the same job.
fn v1(world: &World, h: &mut History) -> Toolpath {
    set_planner_choice(world, false);
    h.execute(world, GenerateOperation::new(world, OP).expect("the old planner plans it"));
    cached(world).expect("path")
}

/// The highest rapid between the first and the last flat cut.
fn highest_hop(path: &Toolpath) -> f64 {
    let flat = |m: &&camcraft_app::cl::Move| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9;
    let first = path.moves.iter().position(|m| flat(&m)).unwrap_or(0);
    let last = path.moves.iter().rposition(|m| flat(&m)).unwrap_or(0);
    path.moves[first..last].iter().filter(|m| m.kind == MoveKind::Rapid).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max)
}

/// Under a WCS turned 30 deg about a point off the pocket, V2 plans the
/// pocket in the frame of its walls: in the setup frame it neither gouges
/// nor leaves stock, and every rapid stays over the stock. The old planner
/// plans the same job (it rapids into the column that its first level
/// cleared, which this rapid law of V2 does not allow).
#[test]
fn v2_pocket_under_a_rotated_wcs_neither_gouges_nor_leaves_stock() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |_| {});
    let half = 15.0_f64.to_radians();
    let at = Location { pos: Point3::new(10.0, 5.0, 0.0), rot: [0.0, 0.0, half.sin(), half.cos()] };
    h.execute(&world, SetWcsOrigin::new(&world, at).expect("wcs"));
    let path = v2(&world, &mut h).expect("V2 plans a rotated WCS");
    check_cut(&path, &[5.5, FLOOR]);
    assert!(!v1(&world, &mut h).moves.is_empty(), "the old planner plans it");
}

/// With the retract-plane and the keep-down links between levels and
/// passes, V2 plans the pocket, neither gouges nor leaves stock, crosses at
/// the retract plane or stays down where proved; the old planner plans the
/// same job.
#[test]
fn v2_pocket_plans_the_retract_and_keep_down_links() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let hops = |path: &Toolpath| path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z > m.from.z).count();
    let (world, mut h) = job(0.0, TOP, |p| {
        if let OpParams::Pocket { retract_z, .. } = p {
            *retract_z = Some(Height::fixed(TOP + 1.0));
        }
    });
    let clear = v2(&world, &mut h).expect("clearance");
    for link in [Link::Retract, Link::KeepDown] {
        let (world, mut h) = job(0.0, TOP, |p| {
            if let OpParams::Pocket { retract_z, links, .. } = p {
                *retract_z = Some(Height::fixed(TOP + 1.0));
                (links.level, links.pass) = (link, link);
            }
        });
        let path = v2(&world, &mut h).unwrap_or_else(|e| panic!("{link:?}: {e}"));
        check_cut(&path, &[5.5, FLOOR]);
        match link {
            Link::Retract => assert!(highest_hop(&path) <= TOP + 1.0 + 1e-9 && highest_hop(&clear) > TOP + 1.0, "{link:?}: {}", highest_hop(&path)),
            _ => assert!(hops(&path) < hops(&clear), "{link:?}: it stays down where proved: {:?}", path.notes),
        }
        assert!(!v1(&world, &mut h).moves.is_empty(), "{link:?}: the old planner plans it");
    }
}
