//! A 3D Finish with a ball over a block with a closed cross bore: the
//! block stock filling the bore is beyond the reach of the upright ball
//! (its body would cut the part above the bore first), so it does not hold
//! the post; it is named as an advisory where it stands. Before the fix the
//! finish envelope read the bore's height (the stock in it) as the pass's
//! rest and blocked the post: "finish envelope: 5.99 mm rest left at X.. Y..".
//! The stock a pose can reach still holds the post (`rest_credit`'s
//! `cross_bore_reach`: a lean, a narrow shank, a cavity taller than the body).
//!
//! Provenance: our own block-with-a-bore fixture (a 16-gon tunnel); no
//! vendor material.
//!
//! Gate map: covers sim::stock_sim (scan, scan_hidden, scan_reach),
//! sim::verify (finish, upright_reach, warning), app::operation (generate).

use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
use camcraft_app::finishing3d::{FinishPattern, GapLink};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TOOL: &str = "T1 BALL D6";
/// The block: X -20..20, Y -15..15, Z 0..20; the bore along X, radius 3
/// about Y 0, Z 8, with 9 mm of part over it.
const X: f64 = 20.0;
const Y: f64 = 15.0;
const TOP: f64 = 20.0;
const BORE_R: f64 = 3.0;
const BORE_Z: f64 = 8.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn quad(f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

/// The block with its bore: a closed shell, the bore a 16-gon tunnel open
/// at both X faces; each X face is four strips round the bore's square and
/// a fan from each corner of that square to the bore's quarter.
fn cross_bore_block() -> Mesh {
    const N: usize = 16;
    let ring = |k: usize| {
        let a = std::f64::consts::TAU * k as f64 / N as f64;
        (BORE_R * a.cos(), BORE_Z + BORE_R * a.sin())
    };
    let mut f = Vec::new();
    quad(&mut f, p(-X, -Y, TOP), p(X, -Y, TOP), p(X, Y, TOP), p(-X, Y, TOP));
    quad(&mut f, p(-X, -Y, 0.0), p(-X, Y, 0.0), p(X, Y, 0.0), p(X, -Y, 0.0));
    quad(&mut f, p(-X, -Y, 0.0), p(X, -Y, 0.0), p(X, -Y, TOP), p(-X, -Y, TOP));
    quad(&mut f, p(X, Y, 0.0), p(-X, Y, 0.0), p(-X, Y, TOP), p(X, Y, TOP));
    for k in 0..N {
        let ((ya, za), (yb, zb)) = (ring(k), ring(k + 1));
        quad(&mut f, p(-X, ya, za), p(-X, yb, zb), p(X, yb, zb), p(X, ya, za));
    }
    let (lo, hi) = (BORE_Z - BORE_R, BORE_Z + BORE_R);
    for x in [-X, X] {
        let w = |y: f64, z: f64| p(x, y, z);
        quad(&mut f, w(-Y, 0.0), w(Y, 0.0), w(Y, lo), w(-Y, lo));
        quad(&mut f, w(-Y, hi), w(Y, hi), w(Y, TOP), w(-Y, TOP));
        quad(&mut f, w(-Y, lo), w(-BORE_R, lo), w(-BORE_R, hi), w(-Y, hi));
        quad(&mut f, w(BORE_R, lo), w(Y, lo), w(Y, hi), w(BORE_R, hi));
        for k in 0..N {
            let (sy, sz) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][k / (N / 4)];
            let ((ya, za), (yb, zb)) = (ring(k), ring(k + 1));
            f.push(Triangle::new(w(sy * BORE_R, BORE_Z + sz * BORE_R), w(ya, za), w(yb, zb)));
        }
    }
    Mesh::from_facets(f)
}

/// Runs a 3D Finish Parallel with a 6 mm ball on a full shank over the
/// whole block, in a block of stock 0.5 mm over its top, the bore full.
fn run_finish() -> Vec<Warning> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", cross_bore_block()));
    h.execute(&world, ImportModel::from_mesh("STK", cube(p(-X, -Y, 0.0), p(X, Y, TOP + 0.5))));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::FromModel { source: "STK".into() }, Location::default()).expect("stock from model"),
    );
    let base = catalog().into_iter().next().map(|(_, t)| t).expect("catalog tool");
    let ball = Tool {
        kind: ToolKind::BallNose,
        diameter: 6.0,
        flutes: Some(2),
        flute_len: 12.0,
        shank_d: 6.0,
        shank_len: 30.0,
        holder_d: 30.0,
        holder_len: 35.0,
        corner_r: 0.0,
        nose_radius: 0.0,
        tip_angle: 0.0,
        ..base
    };
    h.execute(&world, AddTool::new(&world, TOOL, ball).expect("ball tool"));
    let params = OpParams::Finish3D {
        pattern: FinishPattern::Parallel,
        direction_angle: 0.0,
        stepover: Some(0.6),
        tolerance: 0.01,
        chord_tolerance: None, stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: Some(Height::fixed(25.0)),
        top_z: Height::fixed(TOP + 0.5),
        bottom_z: Height::fixed(TOP - 1.0),
        feed: 1500.0,
        plunge_feed: 400.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        fill_openings: None,
        gap_link: GapLink::Jump,
        waterlines: true,
        stepdown: None,
        pass_start: Default::default(),
        holder_tilt: None,
        picks: Default::default(),
        boundary_pass: false,
        boundary_feed: None,
    };
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Entity("PART".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        spindle_rpm: None,
        after: Default::default(),
        suppressed: false,
    };
    let (_path, warns) = operation::generate(&world, &op, "Top finish").expect("generate 3D Finish");
    warns
}

#[test]
fn finish3d_ball_over_a_closed_cross_bore_posts_and_names_the_stock_in_the_bore() {
    let warns = run_finish();
    let blocking: Vec<&Warning> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "the bore's stock is no rest of a top-down ball: {blocking:?}");
    let beyond = warns.iter().find_map(|w| match w {
        Warning::BeyondReach { mm, y, .. } => Some((*mm, *y)),
        _ => None,
    });
    let Some((mm, y)) = beyond else {
        panic!("the stock in the bore is named beyond reach: {warns:?}");
    };
    assert!(mm > 5.0 && mm <= 2.0 * BORE_R + 0.01, "the bore's height of stock, got {mm}");
    assert!(y.abs() < BORE_R, "named in the bore, got Y{y}");
}
