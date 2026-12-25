//! #7372: a picked CLOSED chain reaches Rotary Flow as a closed ring.
//! The maintainer's stadium bar: each end loop is ONE feature chain
//! (the flats meet the round ends tangent, so nothing splits it), and
//! the model reports it `closed`. `chain_points` drops a closed
//! chain's closing vertex, and the flow kernel tells a ring from an
//! arc by its ends - so each end loop read as an open arc short of
//! its closing edge, the closure read named it "does not close", and
//! the band between the ends was cut over that arc only: on the real
//! part a strip about 100 degrees wide, twisting along the bar, never
//! touched.
//!
//! What each pin holds:
//! - the stadium's two whole end loops, one pick each, close for the
//!   full wrap (no closure refusal) and EVERY azimuth about the axis
//!   is machined at every station along the bar;
//! - a helix is never `closed`: the screw bar's corner helices,
//!   picked as the sides, still read their own fraction-past-a-turn
//!   winding - the resolver does not make a ring of a run whose ends
//!   merely share an azimuth.
//!
//! The coverage probe reads the tip ALONG each straight cutting move,
//! not only at its end (#7344): the flat-face law crosses a flat as
//! one chord under one frozen pose, so a whole flat has cut points at
//! its two edges only, and an end-point probe reads a machined flat as
//! a gap. A sample counts where it rides the part's skin, and none may
//! dip under it - a chord that cut through the bar would not pass.
//!
//! Provenance: our own fixtures over our own commands; the stadium is
//! a plain arc-and-tangent-straight section, the screw bar the Rotary
//! Guided suite's own (#6462). Nothing of vendor binaries.
//!
//! Gate map: covers app::operation (selection_chains' closing vertex,
//! side_chains), camcraft-motion (rotary_flow_pair closed_ring,
//! closure_notes), app::model (features, toolpath).

mod common;

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{feature, Mesh, Point3, Triangle, IDENTITY_Q};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use common::twisted_bar;

const TAU: f64 = std::f64::consts::TAU;
/// The stadium's half length along X.
const HALF_L: f64 = 16.0;
/// The round ends' radius and the flats' half length (the flats span
/// about 106 degrees of azimuth each, like the real part's).
const R: f64 = 6.0;
const A: f64 = 8.0;
/// Segments per round end: 7.5 degrees a facet, well under the crease
/// angle, so the whole loop walks as one chain.
const ARC_N: usize = 24;

/// The stadium section (y, z), counterclockwise: the right round end,
/// the top flat as ONE edge, the left round end, the bottom flat.
fn stadium() -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for (cy, a0) in [(A, -TAU / 4.0), (-A, TAU / 4.0)] {
        for i in 0..=ARC_N {
            let a = a0 + std::f64::consts::PI * i as f64 / ARC_N as f64;
            out.push([cy + R * a.cos(), R * a.sin()]);
        }
    }
    out
}

/// The stadium prism along X, square ends; facets wound outward.
fn stadium_bar() -> Vec<Triangle> {
    let s = stadium();
    let m = s.len();
    let at = |x: f64, j: usize| Point3::new(x, s[j % m][0], s[j % m][1]);
    let (lo, hi) = (Point3::new(-HALF_L, 0.0, 0.0), Point3::new(HALF_L, 0.0, 0.0));
    let mut f = Vec::new();
    for j in 0..m {
        let (a, b, c, d) = (at(-HALF_L, j), at(HALF_L, j), at(HALF_L, j + 1), at(-HALF_L, j + 1));
        f.push(Triangle::new(a, c, b));
        f.push(Triangle::new(a, d, c));
        f.push(Triangle::new(lo, at(-HALF_L, j + 1), at(-HALF_L, j)));
        f.push(Triangle::new(hi, at(HALF_L, j), at(HALF_L, j + 1)));
    }
    f
}

fn flow(stepover: f64) -> OpParams {
    OpParams::RotaryFlow {
        tolerance: 0.1,
        stepover: Some(stepover),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: camcraft_app::multiaxis::RotaryLinkStyle::Lift,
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

/// How far the tip `q` stands off the stadium's skin (negative: in
/// the bar): the section is the segment `|y| <= A` grown by `R`.
fn skin(q: Point3) -> f64 {
    (q.y.abs() - A).max(0.0).hypot(q.z) - R
}

/// Probe points on each straight cutting move, its end excluded.
const SAMPLES: usize = 32;
/// A sample this near the skin is a cut (the op's tolerance is 0.1);
/// a feed in the air above the part is not.
const ON_SKIN: f64 = 0.25;

/// The cut's reach and its deepest dip under the skin. Each cutting
/// move's end counts, as it always has; a straight one also counts
/// where its tip rides the skin on the way (#7344: one chord a flat).
fn reach(moves: &[Move]) -> (Vec<Point3>, f64) {
    let (mut cuts, mut deepest) = (Vec::new(), f64::INFINITY);
    for m in moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        cuts.push(m.to);
        if m.arc.is_some() {
            continue;
        }
        for k in 1..SAMPLES {
            let t = k as f64 / SAMPLES as f64;
            let at = |a: f64, b: f64| a + t * (b - a);
            let q = Point3::new(at(m.from.x, m.to.x), at(m.from.y, m.to.y), at(m.from.z, m.to.z));
            let off = skin(q);
            deepest = deepest.min(off);
            if off <= ON_SKIN {
                cuts.push(q);
            }
        }
    }
    (cuts, deepest)
}

fn azimuth(q: Point3) -> f64 {
    q.z.atan2(q.y).rem_euclid(TAU)
}

/// The stadium end loop at `x`: the one CLOSED feature chain whose
/// points all stand on that end's rim.
fn end_loop(world: &World, x: f64) -> (GeoSel, Vec<[f64; 3]>) {
    let e = model::find_by_name(world, "stadium").expect("stadium");
    let f = model::features_of(world, &e).expect("features");
    let on = |p: &[f64; 3]| (p[0] - x).abs() < 1e-6 && (p[1] != 0.0 || p[2] != 0.0);
    let mut found: Vec<_> = feature::chains(&f)
        .into_iter()
        .filter(|c| c.closed && feature::chain_points(&f, c).iter().all(on))
        .map(|c| (GeoSel { entity: "stadium".into(), feature: FeatureSel::Chain(c.id) }, feature::chain_points(&f, &c)))
        .collect();
    assert_eq!(found.len(), 1, "the end at x = {x} is one closed chain");
    found.remove(0)
}

fn run(world: &World, name: &str, picks: Vec<GeoSel>, params: OpParams) -> (Vec<String>, Vec<Move>) {
    let mut h = History::default();
    h.execute(world, CreateOperation::new(world, name, "BN-0600", SrcRef::Selection(picks), params).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    let tp = model::toolpath_of(world, &e).expect("a cached path").path;
    (tp.notes, tp.moves)
}

#[test]
fn closed_end_loops_without_a_repeated_vertex_cover_the_whole_wrap() {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let stock = StockShape::Cylinder { diameter: 2.0 * (A + R) + 2.0, height: 2.0 * HALF_L + 2.0 };
    let loc = Location { pos: Point3::new(-HALF_L - 1.0, 0.0, 0.0), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, stock, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("stadium", Mesh::from_facets(stadium_bar())));
    let (a, a_pts) = end_loop(&world, -HALF_L);
    let (b, _) = end_loop(&world, HALF_L);
    // The report's precondition: the closed chain's point list does
    // not repeat its first vertex, so its closing edge is unwalked.
    assert_ne!(a_pts.first(), a_pts.last(), "the fixture must not repeat the closing vertex");
    let (notes, moves) = run(&world, "OP", vec![a, b], flow(1.0));
    assert!(
        !notes.iter().any(|n| n.contains("does not close")),
        "a closed end loop was read as an open arc: {notes:?}"
    );
    let (cuts, deepest) = reach(&moves);
    assert!(deepest >= -0.1, "a cutting move dips {deepest} mm under the bar's skin (tolerance 0.1)");
    // Every 2 mm station along the bar: no 10-degree azimuth bin
    // without a cut point. Before the fix the stations missed a
    // strip of 1-9 bins, twisting along the bar, where the dropped
    // closing edge (a whole flat) left the band short.
    let mut empty = Vec::new();
    let mut x = -HALF_L + 2.0;
    while x < HALF_L - 2.0 {
        let mut bins = [false; 36];
        for q in cuts.iter().filter(|q| (q.x - x).abs() <= 1.0) {
            bins[((azimuth(*q) / TAU * 36.0) as usize).min(35)] = true;
        }
        let miss: Vec<usize> = (0..36).filter(|&i| !bins[i]).map(|i| i * 10).collect();
        if !miss.is_empty() {
            empty.push(format!("x {x:.0}: {miss:?}"));
        }
        x += 2.0;
    }
    assert!(empty.is_empty(), "azimuths left unmachined along the bar: {empty:?}");
}

#[test]
fn a_helix_side_is_never_closed_into_a_ring() {
    // The screw bar's corners wind about 1.2 turns end to end; they are
    // open chains (never `closed`). Read as rings - the first vertex
    // appended - each would wind a whole turn and pass for a closed
    // side. The closure read still names each one's own winding.
    let world = twisted_bar::world(0, twisted_bar::screw, twisted_bar::guided(0.0, None), |_, _| {});
    let mut picks = twisted_bar::corner_picks(&world, 0, twisted_bar::screw, 0);
    picks.extend(twisted_bar::corner_picks(&world, 0, twisted_bar::screw, 3));
    let e = model::find_by_name(&world, "bar").expect("bar");
    let f = model::features_of(&world, &e).expect("features");
    for g in &picks {
        let FeatureSel::Chain(id) = g.feature else { unreachable!() };
        assert!(!model::resolve_chain(&f, id).expect("chain").closed, "a helix corner is an open chain");
    }
    let (notes, _) = run(&world, "FLOW", picks, flow(1.0));
    for side in ["Side A", "Side B"] {
        let turns: f64 = notes
            .iter()
            .find(|n| n.contains(side) && n.contains("does not close"))
            .and_then(|n| n.split("winds ").nth(1)?.split(" turns").next()?.parse().ok())
            .unwrap_or_else(|| panic!("{side}'s helix was read as a closed ring: {notes:?}"));
        assert!((1.1..1.35).contains(&turns.abs()), "{side} winds {turns}, not the helix's own 1.2 turns");
    }
}
