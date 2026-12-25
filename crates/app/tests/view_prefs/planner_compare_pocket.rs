//! #7786: 2D Pocket on the V2 path planner, read against its wall (no
//! gouge), its floor (no uncut stock) and the old planner; each feature that V2 does not plan is refused by name and leaves no path.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map (#7786): covers app::operation (generate/v2, generate/v2/pocket,
//! generate/v2/contour), app::posting (posting_review).

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, DxfOptions, EditOperationParams, GenerateOperation, History, ImportDxf, ImportModel, SetOperationDoNotTouch, SetStock};
use camcraft_app::links::Compensation;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining2d::{PassStart, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{Planner, planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, AreaControls, Containment, DoNotTouch, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::{FACETS, FLOOR, OP, POCKET_R, TOOL, cached, floor_pick, wall_point};

/// The radius of the tool, the top of the part and the stock.
pub(super) const R: f64 = 3.0;
pub(super) const TOP: f64 = 8.0;
const ISLE_X: f64 = 3.0;

/// A 40x40x8 block with one blind round pocket down to [`FLOOR`], with a
/// round island of radius `island` at X [`ISLE_X`] standing to the top when
/// it is above 0.
pub(super) fn block(island: f64) -> Mesh {
    let outer = |i: usize, z: f64| {
        let p = wall_point(1.0, i, z);
        let s = p.x.abs().max(p.y.abs());
        Point3::new(p.x * 20.0 / s, p.y * 20.0 / s, z)
    };
    let inner = |i: usize, z: f64| wall_point(POCKET_R, i, z);
    let isle = |i: usize, z: f64| {
        let p = wall_point(island, i, z);
        Point3::new(p.x + ISLE_X, p.y, z)
    };
    let mut f = Vec::new();
    for i in 0..FACETS {
        let j = i + 1;
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        };
        quad(inner(j, TOP), inner(i, TOP), outer(i, TOP), outer(j, TOP));
        quad(inner(i, TOP), inner(j, TOP), inner(j, FLOOR), inner(i, FLOOR));
        quad(outer(j, TOP), outer(i, TOP), outer(i, 0.0), outer(j, 0.0));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), outer(j, 0.0), outer(i, 0.0)));
        if island > 0.0 {
            f.push(Triangle::new(Point3::new(ISLE_X, 0.0, TOP), isle(i, TOP), isle(j, TOP)));
            let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
                f.push(Triangle::new(a, b, c));
                f.push(Triangle::new(a, c, d));
            };
            quad(isle(j, TOP), isle(i, TOP), isle(i, FLOOR), isle(j, FLOOR));
            quad(isle(j, FLOOR), isle(i, FLOOR), inner(i, FLOOR), inner(j, FLOOR));
        } else {
            f.push(Triangle::new(Point3::new(0.0, 0.0, FLOOR), inner(i, FLOOR), inner(j, FLOOR)));
        }
    }
    Mesh::from_facets(f)
}

/// The picked round pocket as a 2D Pocket, after `edit` of its defaults.
fn job(island: f64, stock_top: f64, edit: impl FnOnce(&mut OpParams)) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", block(island)));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: stock_top }, at).expect("stock"));
    let mut p = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, top_z, bottom_z, stepdown, stepover, helix_radius, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(TOP), Height::fixed(FLOOR));
        (*stepdown, *stepover, *helix_radius) = (2.5, 2.0, 1.5);
    }
    edit(&mut p);
    let create = CreateOperation::new(&world, OP, TOOL, floor_pick(&world), p).expect("pocket");
    h.execute(&world, create);
    (world, h)
}

fn v2(world: &World, h: &mut History) -> Result<Toolpath, String> {
    set_planner_choice(world, true);
    match GenerateOperation::new(world, OP) {
        Ok(cmd) => {
            h.execute(world, cmd);
            Ok(cached(world).expect("path"))
        }
        Err(e) => {
            assert!(cached(world).is_none(), "a refusal leaves no toolpath");
            Err(e.to_string())
        }
    }
}

/// The points of one move, at most 0.05 mm apart.
pub(super) fn sampled(m: &Move) -> Vec<Point3> {
    let at = |t: f64| {
        let z = m.from.z + (m.to.z - m.from.z) * t;
        match &m.arc {
            None => Point3::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t, z),
            Some(arc) => {
                let c = arc.center;
                let a0 = (m.from.y - c.y).atan2(m.from.x - c.x);
                let a1 = (m.to.y - c.y).atan2(m.to.x - c.x);
                let tau = std::f64::consts::TAU;
                let mut sweep = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
                if sweep.abs() < 1e-9 {
                    sweep = if arc.ccw { tau } else { -tau };
                }
                let r = (m.from.x - c.x).hypot(m.from.y - c.y);
                Point3::new(c.x + r * (a0 + sweep * t).cos(), c.y + r * (a0 + sweep * t).sin(), z)
            }
        }
    };
    let len = match &m.arc {
        None => (m.to.x - m.from.x).hypot(m.to.y - m.from.y),
        Some(arc) => std::f64::consts::TAU * (m.from.x - arc.center.x).hypot(m.from.y - arc.center.y),
    };
    let n = (len / 0.05).ceil().clamp(1.0, 1e5) as u32;
    (0..=n).map(|k| at(f64::from(k) / f64::from(n))).collect()
}

/// The laws of a V2 pocket path: no gouge of the wall, no
/// rapid under the stock top but straight up, and at each level no floor
/// point farther from the tool centre than its radius.
pub(super) fn check_cut(path: &Toolpath, levels: &[f64]) {
    // The walls are facets: their mid points are nearer the pocket centre
    // than their corners by the chord sag.
    let sag = (std::f64::consts::PI / FACETS as f64).cos();
    for m in &path.moves {
        if m.kind == MoveKind::Rapid {
            let up = m.to.z >= m.from.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-9;
            assert!(up || (m.from.z >= TOP && m.to.z >= TOP), "a rapid in the stock: {m:?}");
            continue;
        }
        for p in sampled(m).into_iter().filter(|p| p.z < TOP - 1e-9) {
            let rho = p.x.hypot(p.y);
            assert!(rho <= POCKET_R * sag - R + 0.005, "gouge of the wall: {rho} at Z{}", p.z);
        }
    }
    for &z in levels {
        let cuts: Vec<Point3> =
            path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9).flat_map(sampled).collect();
        assert!(!cuts.is_empty(), "a level at Z{z}");
        // Each floor point that a tool inside the walls can reach.
        let hi = POCKET_R * sag;
        for i in 0..=60 {
            let rho = (hi - 0.02) * f64::from(i) / 60.0;
            for k in 0..180 {
                let a = std::f64::consts::TAU * f64::from(k) / 180.0;
                let (x, y) = (rho * a.cos(), rho * a.sin());
                let near = cuts.iter().map(|p| (p.x - x).hypot(p.y - y)).fold(f64::INFINITY, f64::min);
                assert!(near <= R + 0.03, "uncut stock at Z{z}, radius {rho}, angle {a}: {near}");
            }
        }
    }
}

/// The turn (radians, counter-clockwise positive) of the floor feeds that
/// run near the wall.
pub(super) fn wall_turn(path: &Toolpath) -> f64 {
    let near = |p: &Point3| p.x.hypot(p.y) > POCKET_R - R - 0.1;
    let mut turn = 0.0;
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - FLOOR).abs() < 1e-9) {
        for w in sampled(m).windows(2).filter(|w| near(&w[0]) && near(&w[1])) {
            turn += (w[0].x * w[1].y - w[0].y * w[1].x).atan2(w[0].x * w[1].x + w[0].y * w[1].y);
        }
    }
    turn
}

#[test]
fn v2_pocket_of_a_round_pocket_neither_gouges_nor_leaves_stock() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |_| {});
    let path = v2(&world, &mut h).expect("v2 generates");
    check_cut(&path, &[5.5, FLOOR]);
    // Shown and simulated, never posted; the existing checks pass the path.
    let held = verification_gate(&world);
    assert!(held.iter().any(|p| p.contains("experimental (DEBUGGING V2 PATHS)") && p.contains(OP)), "{held:?}");
    let blocking: Vec<_> = held.iter().filter(|p| !p.contains("experimental")).collect();
    assert!(blocking.is_empty(), "the existing checks pass the V2 path: {blocking:?}");

    // The old planner does not change, and both cut the wall the same way round.
    set_planner_choice(&world, false);
    let e = model::find_by_name(&world, OP).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let (old, _) = operation::generate(&world, &op, OP).expect("v1 generates");
    assert!(old.notes.iter().all(|n| !n.contains("experimental")), "{:?}", old.notes);
    assert_ne!(old, path);
    let (a, b) = (wall_turn(&old), wall_turn(&path));
    assert!(a.abs() > 3.0 && b.abs() > 3.0 && a.signum() == b.signum(), "climb: old {a}, v2 {b}");
}

#[test]
fn v2_pocket_refuses_each_feature_it_does_not_plan_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    type Edit = fn(&mut OpParams);
    macro_rules! set {
        ($field:ident, $value:expr) => {
            |p: &mut OpParams| {
                if let OpParams::Pocket { $field, .. } = p {
                    *$field = $value;
                }
            }
        };
    }
    let cases: [(Edit, &str); 10] = [
        (set!(entry, Entry3D::Plunge), "enters by a helix only"),
        (set!(entry, Entry3D::Ramp), "enters by a helix only"),
        (set!(climb, false), "conventional milling"),
        (set!(strategy, PocketStrategy::Zigzag), "Zigzag rows"),
        (set!(blend_turns, true), "turning-point blends"),
        (set!(pass_start, PassStart::Inside), "pass start"),
        (
            |p| {
                if let OpParams::Pocket { links, .. } = p {
                    links.helix_pitch = 0.5;
                }
            },
            "helix pitch",
        ),
        // #7797 review: each link setting that V2 does not plan (`supported_approach`, `links::supported`).
        (
            |p| {
                if let OpParams::Pocket { links, .. } = p {
                    links.approach.compensation = Compensation::Control;
                }
            },
            "cutter compensation",
        ),
        (
            |p| {
                if let OpParams::Pocket { links, .. } = p {
                    links.transition = Some(Entry3D::Ramp);
                }
            },
            "level transition",
        ),
        (
            |p| {
                if let OpParams::Pocket { links, .. } = p {
                    links.approach.overlap = 1.0;
                }
            },
            "Lead in / Lead out approach settings",
        ),
    ];
    for (edit, want) in cases {
        let (world, mut h) = job(0.0, TOP, edit);
        let e = v2(&world, &mut h).expect_err(want);
        assert!(e.contains("V2 pocket") && e.contains(want), "{want}: {e}");
        // #8181: no V2 path of it can exist, so its v1 path stays current.
        assert!(!planned(&world), "{want}: the stamp does not wait for a V2 path");
    }
    assert!(planned(&job(0.0, TOP, |_| {}).0), "the pocket that V2 plans is stamped by the choice");
}

/// The stamp counts the pocket of `world` as planned by V2 (#8181).
pub(super) fn planned(world: &World) -> bool {
    let e = model::find_by_name(world, OP).expect("op");
    Planner { env: None, v2: true }.plans_v2(&model::operation_of(world, &e).expect("operation").params)
}

#[path = "planner_compare_pocket_frames.rs"]
mod frames;
#[path = "planner_compare_islands.rs"]
mod islands;
#[path = "planner_compare_pocket_stock.rs"]
mod stock;

/// The path of the old planner, after the V2 refusal: it plans the job, so
/// that the refusal is the refusal of the option and of nothing else.
fn v1(world: &World, h: &mut History) {
    set_planner_choice(world, false);
    h.execute(world, GenerateOperation::new(world, OP).expect("the old planner plans it"));
    assert!(cached(world).is_some_and(|p| !p.moves.is_empty()), "the old planner cuts");
}

/// #7797 review: a 'Do not touch' item is refused by name, never planned over.
#[test]
fn v2_pocket_refuses_a_do_not_touch_item_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |_| {});
    let part = model::find_by_name(&world, "part").expect("part");
    let face = model::features_of(&world, &part).expect("features").faces.first().expect("a face").id;
    let dnt = DoNotTouch { clearance: 1.0, picks: vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(face) }] };
    h.execute(&world, SetOperationDoNotTouch::new(&world, OP, dnt).expect("the Pocket takes the items"));
    let e = v2(&world, &mut h).expect_err("a 'Do not touch' item");
    assert!(e.contains("V2 pocket") && e.contains("'Do not touch'"), "{e}");
}

/// #7797 review: the Boundary settings are consumed by the region before
/// the V2 arm; V2 still refuses each one by name (`lead`), never plans it
/// silently. `job` makes the job that the old planner plans.
pub(super) fn refuses_boundary_settings(job: impl Fn() -> (World, History), lead: &str) {
    let controls = [
        AreaControls { offset: -1.0, ..Default::default() },
        AreaControls { containment: Some(Containment::Inside), ..Default::default() },
    ];
    for area in controls {
        let (world, mut h) = job();
        let e = model::find_by_name(&world, OP).expect("op");
        let params = model::operation_of(&world, &e).expect("operation").params;
        h.execute(&world, EditOperationParams::with_area(&world, OP, params, area.clone()).expect("area"));
        let e = v2(&world, &mut h).expect_err("Boundary settings");
        assert!(e.contains(lead) && e.contains("does not plan Boundary settings"), "{area:?}: {e}");
        v1(&world, &mut h);
    }
}

/// #7797 review: a DXF sketch source of an area kind resolves into the
/// region, not into the contour's sketch slot; V2 still refuses it by name
/// (`lead`). `p` is the operation on a picked layer of a round sketch.
pub(super) fn refuses_a_dxf_sketch_source(p: OpParams, lead: &str) {
    let dir = std::env::temp_dir().join(format!("camcraft-7797-sketch-{}-{}", p.kind(), std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let dxf = dir.join("ring.dxf");
    let text = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
                0\nCIRCLE\n8\ncut\n10\n0\n20\n0\n40\n15\n0\nENDSEC\n0\nEOF\n";
    std::fs::write(&dxf, text).expect("write dxf");
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP }, at).expect("stock"));
    h.execute(&world, ImportDxf::new(&world, None, &dxf, &DxfOptions::default()).expect("import dxf"));
    let layer = vec![GeoSel { entity: "ring".into(), feature: FeatureSel::SketchLayer("cut".into()) }];
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, SrcRef::Selection(layer), p).expect("create"));
    let e = v2(&world, &mut h).expect_err("a DXF sketch");
    assert!(e.contains(lead) && e.contains("does not plan a DXF sketch source"), "{e}");
    v1(&world, &mut h);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn v2_pocket_refuses_boundary_settings_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    refuses_boundary_settings(|| job(0.0, TOP, |_| {}), "V2 pocket");
}

#[test]
fn v2_pocket_refuses_a_dxf_sketch_source_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let mut p = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, top_z, bottom_z, stepdown, stepover, helix_radius, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(TOP), Height::fixed(FLOOR));
        (*stepdown, *stepover, *helix_radius) = (2.5, 2.0, 1.5);
    }
    refuses_a_dxf_sketch_source(p, "V2 pocket");
}

#[path = "planner_compare_pocket_stamp.rs"]
mod stamp;
#[path = "planner_compare_offset.rs"]
mod offset;
