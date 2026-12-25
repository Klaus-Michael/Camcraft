//! #7523 slice 2: Rotary Flow takes a flat end mill and a bull nose.
//! Between the two end rims of a turned bar (R 2.5, a taper to R 2, R 2)
//! and of a flatted bar (two flats between round ends), the program the
//! app generates is judged by the verifier on the REAL cutter (the posed
//! sweep of #7520) at a tolerance of 0.01 mm, which is also the deepest
//! gouge that law lets pass: no gouge, no "not judged", and the rest -
//! not measured yet for a flat tool - holds the post by name. The
//! settings the slice does not prove refuse by name through the app.
//!
//! Provenance: our own fixtures (a turned bar with a taper, a stadium bar).
//! Gate map (#7523): covers app::operation, sim::verify, motion::multiaxis.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CommandError, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{feature, quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLinkStyle;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const TAU: f64 = std::f64::consts::TAU;
const N: usize = 48;

/// The turned bar about x: R 2.5 over 0..4, a taper to R 2 over 4..5.5,
/// R 2 over 5.5..9, both ends capped.
fn turned_bar() -> Vec<Triangle> {
    let ring = |r: f64, x: f64, k: usize| {
        let a = TAU * (k % N) as f64 / N as f64;
        Point3::new(x, r * a.cos(), r * a.sin())
    };
    let mut t = Vec::new();
    for (x0, r0, x1, r1) in [(0.0, 2.5, 4.0, 2.5), (4.0, 2.5, 5.5, 2.0), (5.5, 2.0, 9.0, 2.0)] {
        for k in 0..N {
            let (a, b, c, d) = (ring(r0, x0, k), ring(r0, x0, k + 1), ring(r1, x1, k + 1), ring(r1, x1, k));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
        }
    }
    for k in 0..N {
        t.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), ring(2.5, 0.0, k + 1), ring(2.5, 0.0, k)));
        t.push(Triangle::new(Point3::new(9.0, 0.0, 0.0), ring(2.0, 9.0, k), ring(2.0, 9.0, k + 1)));
    }
    t
}

/// A stadium bar along x from 0 to 9: round ends of R 2 on centres 2.5 mm
/// either side of the axis, joined by two flats; both ends capped.
fn stadium_bar() -> Vec<Triangle> {
    const ARC: usize = 16;
    let mut s = Vec::new();
    for (cy, a0) in [(2.5, -TAU / 4.0), (-2.5, TAU / 4.0)] {
        for i in 0..=ARC {
            let a = a0 + 0.5 * TAU * i as f64 / ARC as f64;
            s.push((cy + 2.0 * a.cos(), 2.0 * a.sin()));
        }
    }
    let m = s.len();
    let at = |x: f64, j: usize| Point3::new(x, s[j % m].0, s[j % m].1);
    let mut f = Vec::new();
    for j in 0..m {
        f.push(Triangle::new(at(0.0, j), at(9.0, j + 1), at(9.0, j)));
        f.push(Triangle::new(at(0.0, j), at(0.0, j + 1), at(9.0, j + 1)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), at(0.0, j + 1), at(0.0, j)));
        f.push(Triangle::new(Point3::new(9.0, 0.0, 0.0), at(9.0, j), at(9.0, j + 1)));
    }
    f
}

fn flow() -> OpParams {
    OpParams::RotaryFlow {
        tolerance: 0.01,
        stepover: Some(1.0),
        clearance_z: Height::fixed(15.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
        stated_axis: Some([1.0, 0.0, 0.0]),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    }
}

/// The catalog tool at half its size (a 3 mm cutter).
fn half(name: &str) -> camcraft_app::tools::Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
    (t.diameter, t.corner_r, t.shank_d) = (0.5 * t.diameter, 0.5 * t.corner_r, 0.5 * t.shank_d);
    t
}

/// The bar's two end rims: the closed feature chains at x 0 and x 9.
fn end_rims(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "bar").expect("bar");
    let f = model::features_of(world, &e).expect("features");
    [0.0, 9.0]
        .iter()
        .map(|&x| {
            let on = |p: &[f64; 3]| (p[0] - x).abs() < 1e-6 && (p[1] != 0.0 || p[2] != 0.0);
            let c = feature::chains(&f).into_iter().find(|c| c.closed && feature::chain_points(&f, c).iter().all(on)).expect("an end rim");
            GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }
        })
        .collect()
}

/// A bar with `op` between its end rims, cut with the catalog `tool` at
/// half size, generated: the cached program, or the refusal's words.
fn run(tool: &str, op: OpParams, bar: Vec<Triangle>) -> Result<Toolpath, String> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, tool, half(tool)).expect("tool"));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    // A coaxial round blank a hair over the part, no longer than it.
    let rho = bar.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| p.y.hypot(p.z)).fold(0.0, f64::max);
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * rho + 0.2, height: 9.0 }, loc).expect("bar stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar)));
    let picks = end_rims(&world);
    h.execute(&world, CreateOperation::new(&world, "OP", tool, SrcRef::Selection(picks), op).expect("create"));
    match GenerateOperation::new(&world, "OP") {
        Ok(g) => h.execute(&world, g),
        Err(CommandError::Machining(msg)) => return Err(msg),
        Err(e) => panic!("{e:?}"),
    }
    let e = model::find_by_name(&world, "OP").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    let post = camcraft_app::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("a flat or bull-nose program is held");
    assert!(post.contains("flat or bull-nose rest unmeasured"), "{tool}: {post}");
    Ok(model::toolpath_of(&world, &e).expect("cached"))
}

/// The verifier judged the real cutter: no gouge, nothing "not judged",
/// and the only blocking finding is the rest it does not measure yet.
fn judged_clean_and_held(c: &Toolpath, tool: &str) {
    let gouge: Vec<_> = c.warnings.iter().filter(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. })).collect();
    assert!(gouge.is_empty(), "{tool}: the real cutter gouges: {gouge:?}");
    let unjudged: Vec<_> = c.warnings.iter().filter(|w| matches!(w, Warning::EnvelopeUnjudged { .. })).collect();
    assert!(unjudged.is_empty(), "{tool}: the program is read, not skipped: {unjudged:?}");
    assert!(c.warnings.iter().any(|w| matches!(w, Warning::RestUnjudged { .. }) && w.blocks_post()), "{tool}: the rest holds the post: {:?}", c.warnings);
    let other: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post() && !matches!(w, Warning::RestUnjudged { .. })).collect();
    assert!(other.is_empty(), "{tool}: no other blocking finding: {other:?}");
    assert!(c.path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count() > 100, "{tool}: the passes cut");
    assert!(c.path.notes.iter().any(|n| n.contains("Rotary Flow: cut with")), "{tool}: {:?}", c.path.notes);
}

#[test]
fn a_flat_end_mill_and_a_bull_nose_flow_the_turned_bar_judged_on_their_real_shape() {
    for tool in ["EM-0600-4FL", "BB-0600-R1"] {
        let c = run(tool, flow(), turned_bar()).unwrap_or_else(|e| panic!("{tool} generates: {e}"));
        judged_clean_and_held(&c, tool);
    }
}

#[test]
fn a_flat_end_mill_and_a_bull_nose_flow_the_flatted_bar_judged_on_their_real_shape() {
    for tool in ["EM-0600-4FL", "BB-0600-R1"] {
        let c = run(tool, flow(), stadium_bar()).unwrap_or_else(|e| panic!("{tool} generates: {e}"));
        judged_clean_and_held(&c, tool);
    }
}

fn refusal(tool: &str, op: OpParams) -> String {
    run(tool, op, turned_bar()).map(|c| c.path.moves.len()).expect_err("a refusal by name")
}

/// Each setting the seat does not prove, set on the app's own operation,
/// is refused by name.
#[test]
fn the_settings_the_seat_does_not_prove_are_refused_by_name_through_the_app() {
    let with = |f: &dyn Fn(&mut OpParams)| {
        let mut op = flow();
        f(&mut op);
        op
    };
    let leave = |o: &mut OpParams| if let OpParams::RotaryFlow { stock_to_leave, .. } = o { *stock_to_leave = 0.2 };
    let lead = |o: &mut OpParams| if let OpParams::RotaryFlow { lead_deg, .. } = o { *lead_deg = 5.0 };
    let shift = |o: &mut OpParams| if let OpParams::RotaryFlow { lateral_shift, .. } = o { *lateral_shift = 0.5 };
    let lap = |o: &mut OpParams| if let OpParams::RotaryFlow { link_style, .. } = o { *link_style = RotaryLinkStyle::SpiralLap };
    let down = |o: &mut OpParams| if let OpParams::RotaryFlow { stepdown, .. } = o { *stepdown = Some(0.5) };
    for (tool, op, want) in [
        ("EM-0600-4FL", with(&leave), "Rotary Flow with a flat end mill: a stock to leave"),
        ("BB-0600-R1", with(&lead), "Rotary Flow with a bull-nose tool: a lead or lag angle"),
        ("EM-0600-4FL", with(&shift), "Rotary Flow with a flat end mill: a lateral shift"),
        ("EM-0600-4FL", with(&lap), "Rotary Flow with a flat end mill: a spiral link style"),
        ("BB-0600-R1", with(&down), "Rotary Flow with a bull-nose tool: a stepdown"),
    ] {
        let msg = refusal(tool, op);
        assert!(msg.contains(want), "{want}: {msg}");
    }
}
