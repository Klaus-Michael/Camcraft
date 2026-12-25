//! The spiral link's app doors (#5084): on a machine whose C travel
//! is limited, a Spiral Rotary Flow is refused by name at generate,
//! before a move is planned - the C unwind law rewinds only at clear
//! retract links (cl::unwind_c), and a spiral holds none inside a
//! band. The same operation with the Lift link generates. With the C
//! travel unstated the unstated-limit law checks nothing, and the
//! spiral generates too.
//!
//! The bar STANDS on the spindle's Z line - the line the machine's C
//! turns - so the letter gate answers C and the stamping law (whose
//! center needs the spindle's own line) applies to the Lift control.
//!
//! Gate map (M4.4): covers app::operation (the RotaryFlow arm and the
//! rotary gate's C travel read) on the rotary suite's own fixtures.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, feature};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

/// A mill-turn whose C states the limited travel the shipped
/// millturn.mch carries (-360..360 deg), with its rate.
fn mill_turn_with_c_travel() -> Machine {
    Machine {
        model: "TestBench mill-turn".into(),
        kind: Some("mill-turn".into()),
        axes: vec![
            AxisLimits {
                name: "X".into(),
                feed: Some(4000.0),
                ..Default::default()
            },
            AxisLimits {
                name: "Y".into(),
                feed: Some(4000.0),
                ..Default::default()
            },
            AxisLimits {
                name: "Z".into(),
                feed: Some(4000.0),
                ..Default::default()
            },
            AxisLimits {
                name: "C".into(),
                rotary: true,
                axis: Some([0.0, 0.0, 1.0]),
                travel: Some((-360.0, 360.0)),
                rapid: Some(6000.0),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// A mill-turn whose C states no travel - the unstated-limit law.
fn mill_turn_unlimited_c() -> Machine {
    let mut m = mill_turn_with_c_travel();
    if let Some(c) = m.axes.iter_mut().find(|a| a.name == "C") {
        c.travel = None;
    }
    m
}

/// The standing bar's meridian (rho, z), the rotary suite's own.
const MERIDIAN: [(f64, f64); 6] = [
    (0.0, -16.0),
    (6.0, -16.0),
    (6.0, -2.0),
    (5.0, 2.0),
    (5.0, 16.0),
    (0.0, 16.0),
];

fn revolve(n: usize) -> Vec<camcraft_app::geometry::Triangle> {
    let pt = |rho: f64, z: f64, j: usize| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        Point3::new(rho * th.cos(), rho * th.sin(), z)
    };
    let mut f = Vec::new();
    for w in MERIDIAN.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..n {
            let k = (j + 1) % n;
            let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
            if ra <= 1e-12 {
                f.push(camcraft_app::geometry::Triangle::new(a1, b2, b1));
            } else {
                f.push(camcraft_app::geometry::Triangle::new(a1, a2, b2));
                f.push(camcraft_app::geometry::Triangle::new(a1, b2, b1));
            }
        }
    }
    f
}

/// The standing bar's neck band rings: feature chains whose points
/// all stand at one of the band's two edge stations (z -2 and z 2) -
/// the closed pair the flow kernel blends between, in band order.
fn band_picks(world: &World) -> camcraft_app::operation::SrcRef {
    let e = model::find_by_name(world, "bar").expect("bar");
    let f = model::features_of(world, &e).expect("features");
    let mut items: Vec<([f64; 3], GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let at = |s: f64| pts.iter().all(|p| (p[2] - s).abs() < 1e-4);
            // The neck band's own rings (z -2 and z 2): both off the
            // axis line (a ring that runs onto the end cap reaches the
            // axis, and the kernel refuses an on-axis guide by name).
            let off_axis = pts.iter().all(|p| p[0].hypot(p[1]) > 1.0);
            let on_band = pts.len() >= 2 && off_axis && (at(-2.0) || at(2.0));
            let n = pts.len() as f64;
            let key = pts.iter().fold([0.0f64; 3], |a, p| {
                [a[0] + p[0] / n, a[1] + p[1] / n, a[2] + p[2] / n]
            });
            on_band.then(|| {
                (
                    key,
                    GeoSel {
                        entity: "bar".into(),
                        feature: FeatureSel::Chain(c.id),
                    },
                )
            })
        })
        .collect();
    items.sort_by(|a, b| a.0[2].total_cmp(&b.0[2]));
    assert!(
        items.len() >= 2,
        "the shoulder rings must exist, got {}",
        items.len()
    );
    camcraft_app::operation::SrcRef::Selection(items.into_iter().map(|(_, g)| g).collect())
}

/// The standing-bar world: the bar as stock and model, the ball on
/// the rack, the machine mounted - ready for a direct `generate`.
fn bar_world(machine: Machine) -> World {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "BN-0600")
        .map(|(_, t)| t)
        .expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let stock = SetStock::new(
        &world,
        StockShape::Cylinder {
            diameter: 12.4,
            height: 32.0,
        },
        Location::default(),
    );
    h.execute(&world, stock.expect("bar stock"));
    h.execute(
        &world,
        ImportModel::from_mesh("bar", Mesh::from_facets(revolve(72))),
    );
    h.execute(
        &world,
        LoadMachine::new(&world, "millturn.mch".into(), Some(machine)).expect("machine"),
    );
    world
}

fn generate(world: &World, style: camcraft_app::multiaxis::RotaryLinkStyle) -> Result<(), String> {
    generate_at(world, style, None)
}

fn generate_at(world: &World, style: camcraft_app::multiaxis::RotaryLinkStyle, stepdown: Option<f64>) -> Result<(), String> {
    let op = OpParams::RotaryFlow {
        tolerance: 0.05,
        stepover: Some(2.0),
        clearance_z: camcraft_app::operation::Height::fixed(25.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: style,
        lateral_shift: 0.0,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
        stated_axis: None,
        stock_to_leave: 0.0,
        stepdown,
        max_passes: None,
    };
    let op = Operation {
        tool: "BN-0600".into(),
        src: band_picks(world),
        params: op,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false, spindle_rpm: None,
    };
    camcraft_app::operation::generate(world, &op, "B")
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[test]
fn a_spiral_on_a_limited_c_travel_is_refused_by_name_at_generate() {
    let world = bar_world(mill_turn_with_c_travel());
    let style = camcraft_app::multiaxis::RotaryLinkStyle::Spiral;
    let why = generate(&world, style).expect_err("the limited C held the spiral");
    assert!(why.contains("spiral link"), "{why}");
    assert!(why.contains("-360.000") && why.contains("360.000"), "{why}");
    assert!(why.contains("Lift"), "{why}");
    // #5584: the lap+link spiral keeps the same law - it also holds no
    // clear retract link inside a band.
    let style = camcraft_app::multiaxis::RotaryLinkStyle::SpiralLap;
    let why = generate(&world, style).expect_err("the limited C held the lap spiral");
    assert!(why.contains("spiral link"), "{why}");
    // The control: the same operation with the Lift link generates
    // (its multi-lap C unwinds at the retract links, the law that a
    // spiral would starve).
    let style = camcraft_app::multiaxis::RotaryLinkStyle::Lift;
    generate(&world, style).expect("the Lift link generates on the same machine");
}

#[test]
fn a_spiral_with_an_unstated_c_travel_generates() {
    // The unstated-limit law: a machine file that states no C travel
    // checks nothing, so the spiral is not refused on its behalf.
    let world = bar_world(mill_turn_unlimited_c());
    let style = camcraft_app::multiaxis::RotaryLinkStyle::Spiral;
    generate(&world, style).expect("the spiral generates with the C travel unstated");
}

#[test]
fn a_spiral_stepdown_keeps_the_limited_c_door() {
    // #8033: a stepdown lifts between its levels, but a level is still a
    // whole spiral with no place to unwind the C at.
    let style = camcraft_app::multiaxis::RotaryLinkStyle::Spiral;
    let why = generate_at(&bar_world(mill_turn_with_c_travel()), style, Some(0.5)).expect_err("the limited C held the spiral");
    assert!(why.contains("spiral link") && why.contains("Lift"), "{why}");
    generate_at(&bar_world(mill_turn_unlimited_c()), style, Some(0.5)).expect("no stated C travel: the levels generate");
}
