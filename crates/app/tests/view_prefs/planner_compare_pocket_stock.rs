//! #7793: the V2 2D Pocket leaves the set stock on the walls and the floor,
//! and plans its levels from the true stock top, against the old planner on
//! the round pocket. Provenance: our own tests over the plane geometry of a
//! round pocket.

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{EditOperationParams, GenerateOperation, History, SetStock};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, Height, HeightReference, OpParams};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::geometry::Point3;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use flecs_ecs::prelude::World;

use super::super::{FACETS, FLOOR, OP, POCKET_R, TOOL, cached, floor_cuts, pocket_block, pocket_job, to_segment, wall_point};
use super::{R, TOP, job, sampled, v2};

/// The old planner plans the same job.
fn v1(world: &World, h: &mut History) -> Toolpath {
    set_planner_choice(world, false);
    h.execute(world, GenerateOperation::new(world, OP).expect("the old planner plans it"));
    cached(world).expect("path")
}

/// The flat cuts of `path` at `z`, each arc sampled.
fn level(path: &Toolpath, z: f64) -> Vec<camcraft_app::geometry::Point3> {
    let flat = |m: &&Move| m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9;
    path.moves.iter().filter(flat).flat_map(sampled).collect()
}

/// The wall leaves `leave` at each level of `levels`: no cut comes nearer,
/// and the cut comes to it all round (the floor too: no stock inside it).
/// No rapid goes under `stock_top` but straight up.
fn leaves(path: &Toolpath, levels: &[f64], leave: f64, stock_top: f64) {
    let sag = (std::f64::consts::PI / FACETS as f64).cos();
    for m in &path.moves {
        if m.kind == MoveKind::Rapid {
            let up = m.to.z >= m.from.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-9;
            assert!(up || (m.from.z >= stock_top && m.to.z >= stock_top), "a rapid in the stock: {m:?}");
            continue;
        }
        for p in sampled(m).into_iter().filter(|p| p.z < stock_top - 1e-9) {
            assert!(p.x.hypot(p.y) <= POCKET_R * sag - R - leave + 0.005, "into the stock to leave: {p:?}");
        }
    }
    for &z in levels {
        let cuts = level(path, z);
        assert!(!cuts.is_empty(), "a level at Z{z}");
        let reach = cuts.iter().map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
        assert!(reach >= POCKET_R * sag - R - leave - 0.01, "the wall at Z{z} leaves more than {leave}: {reach}");
        for i in 0..=40 {
            let rho = (POCKET_R * sag - leave - 0.02) * f64::from(i) / 40.0;
            for k in 0..120 {
                let a = std::f64::consts::TAU * f64::from(k) / 120.0;
                let near = cuts.iter().map(|p| (p.x - rho * a.cos()).hypot(p.y - rho * a.sin())).fold(f64::INFINITY, f64::min);
                assert!(near <= R + 0.03, "uncut stock at Z{z}, radius {rho}: {near}");
            }
        }
    }
}

/// With a stock to leave of 0.5 mm and a floor stock of 0.3 mm, V2 leaves
/// both, and the old planner plans the same job.
#[test]
fn v2_pocket_leaves_the_stock_to_leave_and_the_floor_stock() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |p| {
        if let OpParams::Pocket { stock_to_leave, floor_stock, .. } = p {
            (*stock_to_leave, *floor_stock) = (0.5, 0.3);
        }
    });
    let path = v2(&world, &mut h).expect("V2 plans the stock to leave");
    let lowest = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!((lowest - (FLOOR + 0.3)).abs() < 1e-9, "the floor stock stays: {lowest}");
    leaves(&path, &[FLOOR + 0.3], 0.5, TOP);
    assert!(!v1(&world, &mut h).moves.is_empty(), "the old planner plans it");
}

/// With the stock 2 mm over Top of Part, V2 starts its ladder at the stock
/// top: no level is deeper than one stepdown under it, no rapid goes under
/// it, and each level comes to the wall; the old planner plans the job.
#[test]
fn v2_pocket_plans_its_levels_from_the_true_stock_top() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let stock_top = TOP + 2.0;
    let (world, mut h) = job(0.0, stock_top, |_| {});
    let path = v2(&world, &mut h).expect("V2 plans stock over the top");
    let mut zs: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z).map(|m| m.to.z).collect();
    zs.sort_by(f64::total_cmp);
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let first = zs.last().copied().unwrap_or(f64::NAN);
    assert!(first >= stock_top - 2.5 - 1e-9 && first < stock_top, "the first level under the stock top: {zs:?}");
    for w in zs.windows(2) {
        assert!(w[1] - w[0] <= 2.5 + 1e-9, "one stepdown at a time: {zs:?}");
    }
    leaves(&path, &zs, 0.0, stock_top);
    assert!(!v1(&world, &mut h).moves.is_empty(), "the old planner plans it");
}

/// #7957 audit: a cut window that the stock turned upside down (the bottom
/// read from the stock top, the stock then raised over Top of Part) is
/// refused by both planners; it is not planned from the stock top.
#[test]
fn v2_pocket_refuses_a_window_upside_down_under_raised_stock() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |p| {
        if let OpParams::Pocket { bottom_z, .. } = p {
            *bottom_z = Height::of(HeightReference::TopOfStock, -1.0);
        }
    });
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP + 2.0 }, at).expect("stock"));
    let e = v2(&world, &mut h).expect_err("an upside-down window");
    assert!(e.contains("cut top below cut bottom"), "{e}");
    set_planner_choice(&world, false);
    let e = GenerateOperation::new(&world, OP).map(|_| ()).expect_err("the old planner refuses it").to_string();
    assert!(e.contains("cut top below cut bottom"), "{e}");
}

/// #7957 review: with the stock over Top of Part, a clearance or retract
/// plane under the stock top is refused by name.
#[test]
fn v2_pocket_refuses_a_plane_under_the_stock_top() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let stock_top = TOP + 2.0;
    let (world, mut h) = job(0.0, stock_top, |p| {
        if let OpParams::Pocket { clearance_z, .. } = p {
            *clearance_z = Height::fixed(stock_top - 0.5);
        }
    });
    let e = v2(&world, &mut h).expect_err("clearance in the stock");
    assert!(e.contains("clearance plane below the first cut level"), "{e}");
    let (world, mut h) = job(0.0, stock_top, |p| {
        if let OpParams::Pocket { retract_z, .. } = p {
            *retract_z = Some(Height::fixed(stock_top - 1.0));
        }
    });
    let e = v2(&world, &mut h).expect_err("retract in the stock");
    assert!(e.contains("retract plane sits inside the material"), "{e}");
}

/// #7793 with #8181: V2 plans the roughing that leaves 0.2 mm, so its v1
/// path reads Stale under V2, and the program with it is refused. Generated
/// again on V2, it makes a contour that was planned behind the old path Stale,
/// and it is the pass that the V2 Contour needs: the wall is cut to its line,
/// with no gouge and no rest.
#[test]
fn a_v2_roughing_with_stock_to_leave_carries_the_v2_contour_of_its_wall() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = pocket_job(Some(TOOL), pocket_block());
    let e = model::find_by_name(&world, "Op0").expect("the roughing");
    let mut p = model::operation_of(&world, &e).expect("operation").params.clone();
    if let OpParams::Pocket { climb, entry, helix_radius, stepdown, .. } = &mut p {
        (*climb, *entry, *helix_radius, *stepdown) = (true, Entry3D::Helix, 1.5, 2.5);
    }
    h.execute(&world, EditOperationParams::new(&world, "Op0", p).expect("edit"));
    h.execute(&world, GenerateOperation::new(&world, "Op0").expect("v1 roughs"));
    set_planner_choice(&world, true);
    assert_eq!(operation::status_of(&world, &e), operation::OpStatus::Stale, "the v1 path of a roughing that V2 plans");
    // A contour reads the path on record of the roughing. The Stale roughing
    // itself holds the program.
    h.execute(&world, GenerateOperation::new(&world, OP).expect("V2 contours behind the path on record"));
    let held = simulate_document(&world).map(|_| ()).expect_err("a Stale roughing holds the program");
    assert!(held.contains("Op0") && held.contains("regenerate before posting"), "{held}");
    h.execute(&world, GenerateOperation::new(&world, "Op0").expect("V2 roughs"));
    let contour = model::find_by_name(&world, OP).expect("the contour");
    assert_eq!(operation::status_of(&world, &contour), operation::OpStatus::Stale, "the contour behind the old roughing");
    h.execute(&world, GenerateOperation::new(&world, OP).expect("V2 contours behind it"));
    let cuts = floor_cuts(&cached(&world).expect("path"));
    let wall = |i: usize| (wall_point(POCKET_R, i, FLOOR), wall_point(POCKET_R, i + 1, FLOOR));
    for i in 0..FACETS {
        let (a, b) = wall(i);
        let near = cuts.iter().map(|&q| to_segment(q, a, b)).fold(f64::INFINITY, f64::min);
        assert!((R - 0.005..=R + 0.01).contains(&near), "facet {i}: the tool centre comes to {near}");
    }
    assert_eq!(simulate_document(&world).expect("the simulation").dev.gouge_cells, 0);
}
