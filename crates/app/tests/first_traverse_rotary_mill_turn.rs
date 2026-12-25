//! #3096: a rotary kind on a mill-turn turns the bar on the spindle C
//! under a radial live tool. Its path states C, so only the lathe post
//! writes it: C turns to the first point with the turret at its index
//! position, then X and Z go in one rapid. The first rapid answers to
//! #3077's live-tool law. A steady on the station line out beyond the
//! first point refuses the contour by name; the same steady opposite
//! the station (the machine frame's -X) stays clear, as fixed steel is
//! read where it stands, not revolved.
//!
//! #3123 pins the two arms the first tests left bare (existing
//! behaviour, nothing here changes what is cut): a chuck (steel that
//! turns with the part) in the swept band refuses the Rotary Contour
//! by name, and the Rotary Offset arm refuses a steady on the station
//! and stays clear of one opposite it. At generation the order is:
//! the Rotary Offset arm's own axis and letter gates, the path made and
//! stamped with C, then `rotary_traverse::judge_about` over the work
//! (the part, kept and neighbour parts, stock, then the steel that
//! turns: the chuck), then the fixed steel on the station.
//!
//! Provenance: our own fixtures (c_axis_live's standing bar); the shop
//! rule "never traverse through uncut stock or steel" (machine-tool
//! handbooks). No vendor material.
//!
//! Gate map (#3096): covers app::operation (rotary_traverse, rotary_gate,
//! generate, stamp), sim::verify (live_traverse).
//! Lane shape: all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, History, ImportModel, LoadMachine, SetFixtureFixed, SetStock, TagFixture};
use camcraft_app::geometry::{cube, IDENTITY_Q, Mesh, Point3, Triangle};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

const TAU: f64 = std::f64::consts::TAU;

fn mill_turn() -> Machine {
    Machine {
        model: "TestBench mill-turn".into(),
        kind: Some("mill-turn".into()),
        axes: vec![
            AxisLimits { name: "X".into(), feed: Some(4000.0), ..Default::default() },
            AxisLimits { name: "Y".into(), feed: Some(4000.0), ..Default::default() },
            AxisLimits { name: "Z".into(), feed: Some(4000.0), ..Default::default() },
            AxisLimits { name: "C".into(), rotary: true, axis: Some([0.0, 0.0, 1.0]), feed: Some(6000.0), rapid: Some(12000.0), ..Default::default() },
        ],
        ..Default::default()
    }
}

/// The turned bar standing on the spindle (c_axis_live's): wall r6,
/// shoulder, neck r5.
fn bar() -> Vec<Triangle> {
    const MERIDIAN: [(f64, f64); 6] = [(0.0, -16.0), (6.0, -16.0), (6.0, -2.0), (5.0, 2.0), (5.0, 16.0), (0.0, 16.0)];
    let pt = |rho: f64, s: f64, j: usize| {
        let th = TAU * j as f64 / 16.0;
        Point3::new(rho * th.cos(), rho * th.sin(), s)
    };
    let mut f = Vec::new();
    for w in MERIDIAN.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..16 {
            let k = (j + 1) % 16;
            let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
            if ra <= 1e-12 {
                f.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                f.push(Triangle::new(a1, a2, b2));
            } else {
                f.push(Triangle::new(a1, a2, b2));
                f.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    f
}

/// The bar in a Ø12.4 bar stock on the mill-turn, with a ball mill.
fn world() -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let loc = Location { pos: Point3::new(0.0, 0.0, -16.0), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 12.4, height: 32.0 }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar())));
    h.execute(&world, LoadMachine::new(&world, "millturn.mch".into(), Some(mill_turn())).expect("machine"));
    assert_eq!(camcraft_app::machine::kind_of_setup(&world, None), camcraft_app::machine::Kind::MillTurn);
    (world, h)
}

fn contour() -> Operation {
    Operation {
        tool: "BN-0600".into(),
        spindle_rpm: None,
        src: SrcRef::Entity("bar".into()),
        params: OpParams::RotaryContour {
            pass_lead: Default::default(),
            tolerance: 0.05,
            chord_tolerance: None,
            clearance_z: Height::fixed(25.0),
            retract_z: None,
            top_z: Height::fixed(6.0),
            bottom_z: Height::fixed(-8.0),
            clearance_r: None,
            retract_r: None,
            top_r: None,
            bottom_r: None,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            lead_deg: 0.0,
            lag_deg: 0.0,
            max_tilt_deg: 60.0,
            stated_axis: None,
            picks: Default::default(),
        },
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
    }
}

/// A fixed steady, a 4 mm cube about `at` (the machine frame).
fn steady(world: &World, h: &mut History, at: Point3) {
    let e = model::spawn(world, "Steady1");
    let (lo, hi) = (Point3::new(at.x - 2.0, at.y - 2.0, at.z - 2.0), Point3::new(at.x + 2.0, at.y + 2.0, at.z + 2.0));
    model::set_facets(world, &e, cube(lo, hi).facets.to_vec().into());
    model::set_rev(world, &e, 1);
    h.execute(world, TagFixture::new(world, "Steady1", None).expect("tagged"));
    h.execute(world, SetFixtureFixed::new(world, "Steady1", true).expect("declared fixed"));
}

/// The bare contour: it posts the first rapid clear, and the radius and
/// the height of the point that rapid goes to.
fn first_point() -> (Toolpath, f64, f64) {
    let (world, _) = world();
    let (path, _) = operation::generate(&world, &contour(), "C wrap").unwrap_or_else(|e| panic!("the bare contour is clear: {e}"));
    let m = path.moves[0];
    assert!(m.rotary.is_some(), "the path states the spindle C: {m:?}");
    (path, m.to.x.hypot(m.to.y), m.to.z)
}

#[test]
fn a_steady_on_the_station_line_refuses_the_rotary_contour_by_name() {
    let (_, r, z) = first_point();
    let (world, mut h) = world();
    // On the +X station, 150 mm out past the first point, at its height:
    // the rapid from the turret's index position passes through it.
    steady(&world, &mut h, Point3::new(r + 150.0, 0.0, z));
    let err = operation::generate(&world, &contour(), "C wrap").map(|_| ()).expect_err("the steady holds the contour");
    let err = err.to_string();
    for text in ["Rotary Contour: the first rapid comes from the turret's index position", "a fixed fixture", "raise the clearance height"] {
        assert!(err.contains(text), "{text}: {err}");
    }
}

#[test]
fn the_same_steady_opposite_the_station_stays_clear() {
    let (bare, r, z) = first_point();
    let (world, mut h) = world();
    // Fixed steel never turns: at -X it stands off the +X station at
    // every C (read revolved, it would refuse).
    steady(&world, &mut h, Point3::new(-(r + 150.0), 0.0, z));
    let (path, _) = operation::generate(&world, &contour(), "C wrap").unwrap_or_else(|e| panic!("off the station the rapid is clear: {e}"));
    assert_eq!(path.moves, bare.moves, "the steady changes no move");
}

// #3123: the chuck (steel that turns with the part) and the Rotary Offset arm.

/// A chuck: a 4 mm cube about `at`, tagged as a fixture that is NOT
/// declared fixed, so it turns with the part.
fn chuck(world: &World, h: &mut History, at: Point3) {
    let e = model::spawn(world, "Chuck1");
    let (lo, hi) = (Point3::new(at.x - 2.0, at.y - 2.0, at.z - 2.0), Point3::new(at.x + 2.0, at.y + 2.0, at.z + 2.0));
    model::set_facets(world, &e, cube(lo, hi).facets.to_vec().into());
    model::set_rev(world, &e, 1);
    h.execute(world, TagFixture::new(world, "Chuck1", None).expect("tagged"));
}

/// The Rotary Offset twin of [`contour`]: same bar, ball mill and heights.
fn offset() -> Operation {
    let params = OpParams::RotaryOffset {
        links: camcraft_app::links::Links::ROUGH3D,
        tolerance: 0.1,
        stepover: 3.5,
        stock_to_leave: 0.5,
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(6.0),
        bottom_z: Height::fixed(-8.0),
        clearance_r: None,
        top_r: None,
        stepdown: 4.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: camcraft_app::machining2d::PocketStrategy::Auto,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        picks: Default::default(),
    };
    Operation { params, ..contour() }
}

/// The bare op's first rapid: its path, and the radius and height it goes to.
fn first_point_of(op: &Operation) -> (Toolpath, f64, f64) {
    let (world, _) = world();
    let (path, _) = operation::generate(&world, op, "C wrap").unwrap_or_else(|e| panic!("the bare op is clear: {e}"));
    let m = path.moves[0];
    assert!(m.rotary.is_some(), "the path states the spindle C: {m:?}");
    (path, m.to.x.hypot(m.to.y), m.to.z)
}

/// The refusal text of the live-tool first-traverse law for `kind`.
fn assert_refused_by(err: &str, kind: &str, what: &str) {
    let lead = format!("{kind}: the first rapid comes from the turret's index position");
    for text in [lead.as_str(), what, "raise the clearance height"] {
        assert!(err.contains(text), "{text}: {err}");
    }
}

#[test]
fn a_chuck_in_the_band_refuses_the_rotary_contour_by_name() {
    let (bare, r, z) = first_point_of(&contour());
    let (world, mut h) = world();
    // Out past the first point along its own radial line, at its height:
    // the band the rapid sweeps from the index position. The chuck turns
    // with C, so it is read in the part frame, where the first point stands.
    let to = bare.moves[0].to;
    chuck(&world, &mut h, Point3::new(to.x * (r + 150.0) / r, to.y * (r + 150.0) / r, z));
    let err = operation::generate(&world, &contour(), "C wrap").map(|_| ()).expect_err("the chuck holds the contour");
    assert_refused_by(&err.to_string(), "Rotary Contour", "a fixture that turns with the part (a chuck)");
}

#[test]
fn the_same_chuck_below_the_band_stays_clear() {
    let (bare, r, z) = first_point_of(&contour());
    let (world, mut h) = world();
    // The same radial spot, 60 mm under the first point: below the band,
    // which runs from the tool's lowest point up.
    let to = bare.moves[0].to;
    chuck(&world, &mut h, Point3::new(to.x * (r + 150.0) / r, to.y * (r + 150.0) / r, z - 60.0));
    let (path, _) = operation::generate(&world, &contour(), "C wrap").unwrap_or_else(|e| panic!("below the band the rapid is clear: {e}"));
    assert_eq!(path.moves, bare.moves, "the chuck changes no move");
}

#[test]
fn a_steady_on_the_station_line_refuses_the_rotary_offset_by_name() {
    let (_, r, z) = first_point_of(&offset());
    let (world, mut h) = world();
    steady(&world, &mut h, Point3::new(r + 150.0, 0.0, z));
    let err = operation::generate(&world, &offset(), "C wrap").map(|_| ()).expect_err("the steady holds the offset");
    assert_refused_by(&err.to_string(), "Rotary Offset", "a fixed fixture");
}

#[test]
fn the_same_steady_opposite_the_station_leaves_the_rotary_offset_clear() {
    let (bare, r, z) = first_point_of(&offset());
    let (world, mut h) = world();
    steady(&world, &mut h, Point3::new(-(r + 150.0), 0.0, z));
    let (path, _) = operation::generate(&world, &offset(), "C wrap").unwrap_or_else(|e| panic!("off the station the rapid is clear: {e}"));
    assert_eq!(path.moves, bare.moves, "the steady changes no move");
}
