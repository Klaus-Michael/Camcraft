//! #8129: the hidden-rest scan reads a column of overlapping closed bodies
//! as their union. Parity pairing of the crossings named solid part under
//! a roof as stock that another setup must cut; a winding count of the
//! facet orientations does not, and a column whose facets do not agree on
//! one orientation keeps the parity reading.
//!
//! Provenance: our own box fixtures, from the review finding of #7589;
//! no vendor material.
//!
//! Gate map: covers camcraft_sim::stock_sim (scan_hidden, scan_hidden_rows)
//! and camcraft_sim::solid_union.

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::stock_sim::{self, HiddenRest};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn feed(from: Point3, to: Point3) -> Move {
    Move { kind: MoveKind::Feed, from, to, feed: Some(500.0), arc: None, axis: None, rotary: None }
}

/// A closed box with outward facets: two triangles per face.
fn closed_box(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let (x0, y0, z0, x1, y1, z1) = (lo.x, lo.y, lo.z, hi.x, hi.y, hi.z);
    let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let mut f = Vec::new();
    f.extend(quad([p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)]));
    f.extend(quad([p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0)]));
    f.extend(quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)]));
    f.extend(quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)]));
    f.extend(quad([p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)]));
    f.extend(quad([p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)]));
    f
}

fn slab(z0: f64, z1: f64) -> Vec<Triangle> {
    closed_box(p(-6.0, -6.0, z0), p(6.0, 6.0, z1))
}

fn flipped(f: Vec<Triangle>) -> Vec<Triangle> {
    f.into_iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect()
}

/// Nine raster rows at tip height `z`, stepover 1.4 on the r = 3 ball.
fn raster(z: f64) -> Vec<Move> {
    (0..9).map(|k| feed(p(-8.0, -5.3 + 1.4 * k as f64, z), p(8.0, -5.3 + 1.4 * k as f64, z))).collect()
}

fn rest(f: &[Triangle], top: f64) -> f64 {
    let rep = stock_sim::envelope_scan(f, &raster(top), 3.0, 0.1).expect("scan");
    assert_eq!(rep.hidden, HiddenRest::Judged);
    rep.rest_mm
}

/// A slab 0..10 with a second body 2..6 inside it: the column through
/// both crosses at 0, 2, 6, 10. Parity pairs (0, 2) and (6, 10) and reads
/// a top at 2 hidden under a roof at 6 - solid part.
#[test]
fn a_body_inside_another_hides_no_rest() {
    let mut f = slab(0.0, 10.0);
    f.extend(closed_box(p(-3.0, -3.0, 2.0), p(3.0, 3.0, 6.0)));
    let one = rest(&slab(0.0, 10.0), 10.0);
    let both = rest(&f, 10.0);
    assert!(both <= one + 1e-9, "the inner body is solid part, not rest: {both} (one slab alone: {one})");
}

/// The review's case: two coincident bodies 0..4 and a third 4..6 on top.
/// The crossings 0, 0, 4, 4, 4, 6 pair as (0, 0), (4, 4), (4, 6): a top at
/// 0 under a roof at 4, all of it solid part.
#[test]
fn coincident_and_stacked_bodies_hide_no_rest() {
    let mut f = slab(0.0, 4.0);
    f.extend(slab(0.0, 4.0));
    f.extend(slab(4.0, 6.0));
    let one = rest(&slab(0.0, 6.0), 6.0);
    let all = rest(&f, 6.0);
    assert!(all <= one + 1e-9, "three bodies that fill 0..6 hide nothing: {all} (one slab: {one})");
}

/// Facets that all face inward give the same union.
#[test]
fn a_body_inside_another_hides_no_rest_with_every_facet_flipped() {
    let mut f = slab(0.0, 10.0);
    f.extend(closed_box(p(-3.0, -3.0, 2.0), p(3.0, 3.0, 6.0)));
    let both = rest(&flipped(f), 10.0);
    let one = rest(&slab(0.0, 10.0), 10.0);
    assert!(both <= one + 1e-9, "inward facets, the same union: {both} (one slab: {one})");
}

/// A real recess between two bodies is still rest, in each orientation:
/// the slab 0..2 under the plate 9..10 hides about 8 mm.
#[test]
fn a_recess_between_two_bodies_is_still_rest() {
    let mut f = slab(0.0, 2.0);
    f.extend(slab(9.0, 10.0));
    for (name, g) in [("outward", f.clone()), ("inward", flipped(f.clone()))] {
        let r = rest(&g, 10.0);
        assert!(r > 7.0 && r < 8.5, "{name}: the hidden slab reads ~8 mm, got {r}");
    }
    // One body flipped against the other: the facets disagree, and the
    // column keeps the parity reading.
    let mut mixed = slab(0.0, 2.0);
    mixed.extend(flipped(slab(9.0, 10.0)));
    let r = rest(&mixed, 10.0);
    assert!(r > 7.0 && r < 8.5, "mixed orientation keeps parity: {r}");
}

/// A body whose inner shell faces inward is a cavity: the floor of the
/// cavity is hidden under its roof and is rest, as parity reads it.
#[test]
fn an_inward_inner_shell_is_a_cavity_and_its_floor_is_rest() {
    let mut f = slab(0.0, 10.0);
    f.extend(flipped(closed_box(p(-5.0, -5.0, 2.0), p(5.0, 5.0, 6.0))));
    let r = rest(&f, 10.0);
    assert!(r > 3.0, "the cavity 2..6 under the roof is hidden: {r}");
}
