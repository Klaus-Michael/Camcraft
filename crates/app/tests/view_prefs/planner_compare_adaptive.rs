//! #7798: 2D Adaptive (Spiral) on the V2 path planner, read against its wall
//! (no gouge), its floor (no uncut stock), its load on a stock and the old
//! planner; the Trochoidal method and each other feature that V2 does not
//! plan is refused by name and leaves no path.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map (#7798): covers app::operation (generate/v2, generate/v2/pocket),
//! app::posting (posting_review).

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, SetWcsOrigin};
use camcraft_app::geometry::Point3;
use camcraft_app::links::Link;
use camcraft_app::machining2d::{AdaptiveMethod, PassStart};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, Height, OpParams, OpType};
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::quality::{QualitySpec, measure, stock_for};
use flecs_ecs::prelude::World;

use super::{FACETS, FLOOR, OP, POCKET_R, TOOL, cached, floor_pick, wall_point};
use super::pocket::{R, TOP, block, check_cut, planned, wall_turn};

/// The optimal load of the job, ae/D.
const LOAD: f64 = 0.3;

/// The picked round pocket as a 2D Adaptive, after `edit` of its defaults.
fn job(island: f64, stock_top: f64, edit: impl FnOnce(&mut OpParams)) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", block(island)));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: stock_top }, at).expect("stock"));
    let mut p = operation::seed_params(OpType::Adaptive2D.ordinal());
    if let OpParams::Adaptive2D { clearance_z, top_z, bottom_z, stepdown, helix_radius, optimal_load, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(TOP), Height::fixed(FLOOR));
        (*stepdown, *helix_radius, *optimal_load) = (2.5, 1.5, LOAD);
    }
    edit(&mut p);
    let create = CreateOperation::new(&world, OP, TOOL, floor_pick(&world), p).expect("adaptive");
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

/// The largest load (ae/D) of the feeds of `path` on a solid stock inside
/// the wall of the pocket.
fn load(path: &Toolpath) -> f64 {
    let wall = (0..FACETS)
        .map(|i| {
            let p = wall_point(POCKET_R, i, 0.0);
            Point2::new(p.x, p.y)
        })
        .collect();
    let region = Region::new(vec![Loop::new(wall).expect("wall")]).expect("region");
    let spec = QualitySpec::new(2.0 * R);
    let mut stock = stock_for(&region, TOP, FLOOR, 2.0 * R, &spec).expect("stock");
    measure(path, &mut stock, &spec).expect("measure").max_load()
}

#[test]
fn v2_adaptive_of_a_round_pocket_neither_gouges_nor_leaves_stock_nor_overloads() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |_| {});
    let path = v2(&world, &mut h).expect("v2 generates");
    check_cut(&path, &[5.5, FLOOR]);
    let most = load(&path);
    assert!(most > 0.0 && most <= LOAD * 1.1, "load {most} above the optimal load {LOAD}");
    // #7894 review: the first estimate overloads this pocket; the step that
    // holds the load is the smaller one, and the note says so.
    let smaller = "the spiral step is 0.690 mm, below the first estimate 0.862 mm, to hold the optimal load";
    assert!(path.notes.iter().any(|n| n.contains(smaller)), "{:?}", path.notes);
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
fn v2_adaptive_refuses_each_feature_it_does_not_plan_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    type Edit = fn(&mut OpParams);
    macro_rules! set {
        ($field:ident, $value:expr) => {
            |p: &mut OpParams| {
                if let OpParams::Adaptive2D { $field, .. } = p {
                    *$field = $value;
                }
            }
        };
    }
    let cases: [(Edit, &str); 10] = [
        (set!(method, AdaptiveMethod::Trochoidal), "does not plan the Trochoidal method"),
        (set!(entry, Entry3D::Plunge), "enters by a helix only"),
        (set!(entry, Entry3D::Ramp), "enters by a helix only"),
        (set!(climb, false), "conventional milling"),
        (set!(stock_to_leave, 0.2), "stock to leave"),
        (set!(blend_turns, true), "turning-point blends"),
        (set!(pass_start, PassStart::Inside), "pass start"),
        (
            |p| {
                if let OpParams::Adaptive2D { links, .. } = p {
                    links.helix_pitch = 0.5;
                }
            },
            "helix pitch",
        ),
        (
            |p| {
                if let OpParams::Adaptive2D { links, .. } = p {
                    links.level = Link::KeepDown;
                }
            },
            "keep-down link between levels",
        ),
        (
            |p| {
                if let OpParams::Adaptive2D { links, .. } = p {
                    links.pass = Link::KeepDown;
                }
            },
            "keep-down link between passes",
        ),
    ];
    for (edit, want) in cases {
        let (world, mut h) = job(0.0, TOP, edit);
        let e = v2(&world, &mut h).expect_err(want);
        assert!(e.contains("V2 adaptive") && e.contains(want), "{want}: {e}");
        // #8181: no V2 path of it can exist, so its v1 path stays current.
        assert!(!planned(&world), "{want}: the stamp does not wait for a V2 path");
    }
    assert!(planned(&job(0.0, TOP, |_| {}).0), "the Adaptive that V2 plans is stamped by the choice");
    // An island is refused, never cut into.
    let (world, mut h) = job(4.0, TOP, |_| {});
    let e = v2(&world, &mut h).expect_err("an island");
    assert!(e.contains("does not plan islands yet"), "{e}");
    // Stock above Top of Part is never assumed cleared.
    let (world, mut h) = job(0.0, TOP + 2.0, |_| {});
    let e = v2(&world, &mut h).expect_err("stock above the top");
    assert!(e.contains("stock above Top of Part"), "{e}");
}

/// #7894 review: V2 2D Adaptive refuses Boundary settings by name.
#[test]
fn v2_adaptive_refuses_boundary_settings_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    super::pocket::refuses_boundary_settings(|| job(0.0, TOP, |_| {}), "V2 adaptive");
}

/// #7894 review: V2 2D Adaptive refuses a DXF sketch source by name.
#[test]
fn v2_adaptive_refuses_a_dxf_sketch_source_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let mut p = operation::seed_params(OpType::Adaptive2D.ordinal());
    if let OpParams::Adaptive2D { clearance_z, top_z, bottom_z, stepdown, helix_radius, optimal_load, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(TOP), Height::fixed(FLOOR));
        (*stepdown, *helix_radius, *optimal_load) = (2.5, 1.5, LOAD);
    }
    super::pocket::refuses_a_dxf_sketch_source(p, "V2 adaptive");
}

/// #7797 review: a rotated WCS is refused by name. 2D Pocket plans one since
/// #7796; 2D Adaptive does not yet (#7802).
#[test]
fn v2_adaptive_refuses_a_rotated_wcs_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |_| {});
    let half = 15.0_f64.to_radians();
    let at = Location { pos: Point3::new(10.0, 5.0, 0.0), rot: [0.0, 0.0, half.sin(), half.cos()] };
    h.execute(&world, SetWcsOrigin::new(&world, at).expect("wcs"));
    let e = v2(&world, &mut h).expect_err("a rotated WCS");
    assert!(e.contains("V2 adaptive") && e.contains("does not plan a rotated WCS"), "{e}");
}
