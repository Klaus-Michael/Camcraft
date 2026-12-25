//! #2658 pins for whole-model 2D Contour: given the stock solid, the ring
//! of an outline that grows below Top Z starts at the first level where the
//! stock stands in the area its pass can touch, not at Top Z (#2597's rule
//! without a stock). Where the stock stands over that area to Top Z the path
//! is the path without a stock, move for move. A lead that reaches stock
//! keeps the levels; the refusal of a ring that cannot be proven clear stays.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_whole_reach, contour_stock_start, contour_whole, contour_whole_finish, contour_avoid_whole).
//!
//! Provenance: our own extruded manifold test meshes; the 2.5D Z-level rule
//! of published machining practice. No vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle, cube, slice};
use camcraft_motion::machining2d::{
    ContourFinish, ContourParams, Lead, Side, StockSolid, contour_finish_whole, contour_whole_bodies,
};
use camcraft_motion::machining3d::Entry3D;

fn quad(f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

/// A centred `boss` half width square from `step` to `top` on a `base` half
/// width square from Z 0 to `step`: one closed, outward-wound shell.
fn stepped(base: f64, boss: f64, step: f64, top: f64) -> Vec<Triangle> {
    let sq = |h: f64| [(-h, -h), (h, -h), (h, h), (-h, h)];
    let p = |q: (f64, f64), z: f64| Point3::new(q.0, q.1, z);
    let (o, b) = (sq(base), sq(boss));
    let mut f = Vec::new();
    quad(&mut f, p(o[0], 0.0), p(o[3], 0.0), p(o[2], 0.0), p(o[1], 0.0));
    for k in 0..4 {
        let n = (k + 1) % 4;
        quad(&mut f, p(o[k], 0.0), p(o[n], 0.0), p(o[n], step), p(o[k], step));
        quad(&mut f, p(o[k], step), p(o[n], step), p(b[n], step), p(b[k], step));
        quad(&mut f, p(b[k], step), p(b[n], step), p(b[n], top), p(b[k], top));
    }
    quad(&mut f, p(b[0], top), p(b[1], top), p(b[2], top), p(b[3], top));
    f
}

const TOP: f64 = 15.0;
const STEP: f64 = 3.0;
const R: f64 = 3.0;

fn params(stock: Option<StockSolid>) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: TOP + 10.0,
        retract_z: TOP + 5.0,
        top_z: TOP,
        bottom_z: 0.0,
        stepdown: STEP,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: stock,
    }
}

/// The part: a 20 x 20 boss (Z 5..15) on a 60 x 60 base (Z 0..5).
fn part() -> Vec<Triangle> {
    stepped(30.0, 10.0, 5.0, TOP)
}

/// A near-net casting 2 mm round the part: a 24 x 24 boss on a 64 x 64 base
/// up to Z 7.
fn casting() -> Vec<Triangle> {
    stepped(32.0, 12.0, 7.0, TOP)
}

fn solid(facets: Vec<Triangle>) -> StockSolid {
    StockSolid::new(facets, 0.0).expect("stock solid")
}

fn run(p: &ContourParams) -> Toolpath {
    let f = part();
    let top = slice::slice(&f, TOP - 1e-3).expect("top slice");
    contour_whole_bodies(&top, &f, &[], p).expect("whole contour")
}

/// The Z of every level-plane feed pass on the ring one radius off the
/// square of half width `h`, descending.
fn ring_levels(path: &Toolpath, h: f64) -> Vec<f64> {
    let on = |x: f64, y: f64| (x.abs().max(y.abs()) - (h + R)).abs() < 1e-3;
    let mut zs: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9)
        .filter(|m| on(m.from.x, m.from.y) && on(m.to.x, m.to.y))
        .map(|m| m.to.z)
        .collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    zs
}

#[test]
fn the_base_ring_starts_at_the_first_level_where_the_casting_stands_in_its_reach() {
    let bare = run(&params(None));
    assert_eq!(ring_levels(&bare, 30.0), vec![12.0, 9.0, 6.0, 3.0, 0.0], "#2597: from Top Z without a stock");
    let cast = run(&params(Some(solid(casting()))));
    assert!(cast.all_finite() && cast.is_chained());
    // Over Z 7 only the casting's boss stands, 21 mm in from the base ring's
    // line; at Z 6 its base stands in the ring's sweep, 1 mm over the level.
    assert_eq!(ring_levels(&cast, 30.0), vec![6.0, 3.0, 0.0], "{:?}", cast.notes);
    assert_eq!(ring_levels(&cast, 10.0), ring_levels(&bare, 10.0), "the boss ring keeps its levels");
}

#[test]
fn a_stock_over_the_whole_reach_keeps_the_path_move_for_move() {
    // A block over the whole part to Top Z, and one to Z 13 (not the Top):
    // stock stands in the base ring's reach over each upper level.
    for (stock, what) in [
        (cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, TOP)).facets.to_vec(), "block to Top Z"),
        (cube(Point3::new(-35.0, -35.0, 0.0), Point3::new(35.0, 35.0, 13.0)).facets.to_vec(), "block to Z 13"),
    ] {
        for lead in [Lead::None, Lead::Arc { radius: 2.0 }] {
            let p = ContourParams { lead, ..params(None) };
            let bare = run(&p);
            let with = run(&ContourParams { stock_solid: Some(solid(stock.clone())), ..p });
            assert_eq!(with, bare, "{what}, {lead:?}");
        }
    }
}

#[test]
fn stock_within_the_reach_of_a_lead_keeps_the_levels_over_it() {
    // A post (x 46..50, y -2..2) stands to Top Z beside the casting: 13 mm
    // out from the base ring's line, past its sweep and the reach of a
    // plunge entry, within the reach of a 10 mm linear lead.
    let mut stock = casting();
    stock.extend(cube(Point3::new(46.0, -2.0, 0.0), Point3::new(50.0, 2.0, TOP)).facets.iter().copied());
    let plain = run(&params(Some(solid(stock.clone()))));
    assert_eq!(ring_levels(&plain, 30.0), vec![6.0, 3.0, 0.0], "{:?}", plain.notes);
    let p = ContourParams { lead: Lead::Linear { length: 10.0 }, ..params(Some(solid(stock))) };
    let led = run(&p);
    assert_eq!(ring_levels(&led, 30.0), vec![12.0, 9.0, 6.0, 3.0, 0.0], "{:?}", led.notes);
}

#[test]
fn the_finish_sequence_reads_the_stock_in_each_radial_band() {
    let f = part();
    let top = slice::slice(&f, TOP - 1e-3).expect("top slice");
    let finish = ContourFinish { allowance: 0.5, passes: 1, spring_passes: 0 };
    let p = ContourParams { stock_to_leave: 0.0, ..params(Some(solid(casting()))) };
    let (path, _) = contour_finish_whole(&top, &f, &[], &p, &finish, None, &mut Ok).expect("finish");
    assert!(path.all_finite() && path.is_chained());
    // The base's finish ring (on the wall) starts where the rough one does.
    assert_eq!(ring_levels(&path, 30.0), vec![6.0, 3.0, 0.0], "{:?}", path.notes);
}
