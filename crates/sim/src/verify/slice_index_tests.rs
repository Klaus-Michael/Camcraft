//! Tests of `slice_index` (#3615, #7515): the Y-bucket index answers exactly
//! `Region::contains`, stays small, and refuses what it cannot number; our
//! own fixtures, a self-made relief among them.

use super::{IndexedSlice, SliceIndex};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle};

fn ring(tag: &str, pts: &[(f64, f64)]) -> Loop {
    match Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()) {
        Ok(l) => l,
        Err(e) => panic!("{tag}: {e:?}"),
    }
}

fn region(tag: &str, loops: Vec<Vec<(f64, f64)>>) -> Region {
    match Region::new(loops.iter().map(|l| ring(tag, l)).collect()) {
        Ok(r) => r,
        Err(e) => panic!("{tag}: {e:?}"),
    }
}

fn index(tag: &str, r: &Region) -> SliceIndex {
    match SliceIndex::new(r) {
        Some(i) => i,
        None => panic!("{tag}: no index"),
    }
}

/// The Y values a query must read at: every vertex Y and the floats next to
/// it, and every bucket border and the floats next to it.
fn hard_ys(r: &Region, ix: &SliceIndex) -> Vec<f64> {
    let mut ys = Vec::new();
    for l in r.loops() {
        for p in l.points() {
            ys.extend([p.y.next_down(), p.y, p.y.next_up()]);
        }
    }
    if ix.scale > 0.0 {
        for k in 0..=ix.buckets {
            let y = ix.y0 + k as f64 / ix.scale;
            ys.extend([y.next_down(), y, y.next_up()]);
        }
    }
    ys.sort_by(f64::total_cmp);
    ys.dedup();
    ys
}

/// Index and source agree at every hard Y crossed with `xs`, and at every
/// vertex and its eight float neighbours: with the shipped grid and with
/// grids of one, two and four edges to a bucket, so small regions read many
/// buckets too.
fn agree(tag: &str, r: &Region, xs: &[f64]) {
    agree_with(tag, r, xs, &index(tag, r));
    for per in [1, 2, 4] {
        match SliceIndex::within(r, u32::MAX as usize, per) {
            Some(ix) => agree_with(&format!("{tag}, {per} edges a bucket"), r, xs, &ix),
            None => panic!("{tag}: no index at {per} edges a bucket"),
        }
    }
}

fn agree_with(tag: &str, r: &Region, xs: &[f64], ix: &SliceIndex) {
    let same = |q: Point2| {
        assert_eq!(
            ix.contains(r, q),
            r.contains(q),
            "{tag}: point ({:e}, {:e})",
            q.x,
            q.y
        )
    };
    for &y in &hard_ys(r, ix) {
        for &x in xs {
            same(Point2::new(x, y));
        }
    }
    for l in r.loops() {
        for p in l.points() {
            for x in [p.x.next_down(), p.x, p.x.next_up()] {
                for y in [p.y.next_down(), p.y, p.y.next_up()] {
                    same(Point2::new(x, y));
                }
            }
        }
    }
}

fn steps(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    (0..=n)
        .map(|k| lo + (hi - lo) * k as f64 / n as f64)
        .collect()
}

#[test]
fn the_index_equals_region_contains_bit_for_bit() {
    let xs = steps(-1.0, 11.0, 48);
    let u = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 10.0),
        (7.0, 10.0),
        (7.0, 5.0),
        (3.0, 5.0),
        (3.0, 10.0),
        (0.0, 10.0),
    ];
    agree("u", &region("u", vec![u.to_vec()]), &xs);
    // A staircase: one X wall per Y band, horizontal edges at every step.
    let step = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 3.0),
        (7.0, 3.0),
        (7.0, 6.0),
        (4.0, 6.0),
        (4.0, 9.0),
        (0.0, 9.0),
    ];
    agree("step", &region("step", vec![step.to_vec()]), &xs);
    // An outer square with a hole and an island in the hole.
    let holed = vec![
        vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
        vec![(2.0, 2.0), (8.0, 2.0), (8.0, 8.0), (2.0, 8.0)],
        vec![(4.0, 4.0), (6.0, 4.0), (6.0, 6.0), (4.0, 6.0)],
    ];
    agree("holed", &region("holed", holed), &xs);
}

#[test]
fn touching_lobes_and_odd_slopes_read_as_region_contains() {
    let xs = steps(-1.0, 11.0, 96);
    // Two squares that touch at one corner, as a slice gives them.
    let corner = vec![
        ring("a", &[(0.0, 0.0), (5.0, 0.0), (5.0, 5.0), (0.0, 5.0)]),
        ring("b", &[(5.0, 5.0), (10.0, 5.0), (10.0, 10.0), (5.0, 10.0)]),
    ];
    match Region::from_slices(corner) {
        Ok(r) => agree("corner", &r, &xs),
        Err(e) => panic!("corner: {e:?}"),
    }
    // One cycle whose two lobes meet at a point (a figure eight).
    let eight = vec![ring(
        "8",
        &[
            (0.0, 0.0),
            (5.0, 5.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (5.0, 5.0),
            (0.0, 10.0),
        ],
    )];
    match Region::from_slices(eight) {
        Ok(r) => agree("eight", &r, &xs),
        Err(e) => panic!("eight: {e:?}"),
    }
    // A star of 40 points with irrational slopes and a sliver.
    let star: Vec<(f64, f64)> = (0..80)
        .map(|k| {
            let a = k as f64 * std::f64::consts::PI / 40.0;
            let r = if k % 2 == 0 {
                5.0
            } else {
                1.0 + 0.37 * (k % 7) as f64
            };
            (5.0 + r * a.cos(), 5.0 + r * a.sin())
        })
        .collect();
    agree(
        "star",
        &region(
            "star",
            vec![star, vec![(0.1, 9.0), (9.9, 9.0000001), (0.1, 9.0000002)]],
        ),
        &xs,
    );
}

/// A comb of 60 teeth: 120 edges as tall as the region, which would fill
/// every bucket. They go to the long list; the grid keeps its bucket count
/// and stays exact.
#[test]
fn a_comb_of_long_edges_keeps_its_buckets_and_stays_exact() {
    let mut pts = vec![(0.0, 0.0), (120.0, 0.0)];
    for t in (0..60).rev() {
        let x = 2.0 * t as f64;
        pts.extend([
            (x + 1.5, 0.5),
            (x + 1.5, 100.0),
            (x + 0.5, 100.0),
            (x + 0.5, 0.5),
        ]);
    }
    let comb = region("comb", vec![pts]);
    let ix = index("comb", &comb);
    let edges = super::edges(&comb).count();
    assert_eq!(
        ix.buckets,
        edges / super::EDGES_PER_BUCKET,
        "the grid was made coarser"
    );
    assert!(
        ix.slots.len() <= super::LONG_SPAN * edges,
        "{} slots for {edges} edges",
        ix.slots.len()
    );
    agree("comb", &comb, &steps(-1.0, 121.0, 245));
}

#[test]
fn non_finite_and_far_queries_read_as_the_source() {
    let r = region(
        "square",
        vec![vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]],
    );
    let odd = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1e300,
        1e300,
        5.0,
        -0.0,
        0.0,
        10.0,
    ];
    for per in [1, 8] {
        let Some(ix) = SliceIndex::within(&r, u32::MAX as usize, per) else {
            panic!("square: no index")
        };
        for &x in &odd {
            for &y in &odd {
                let q = Point2::new(x, y);
                assert_eq!(
                    ix.contains(&r, q),
                    r.contains(q),
                    "({x}, {y}), {per} edges a bucket"
                );
            }
        }
    }
    // No edge at all: nothing is inside.
    let empty = Region::default();
    let none = index("empty", &empty);
    assert!(!none.contains(&empty, Point2::new(0.0, 0.0)));
}

#[test]
fn an_index_past_its_limit_is_refused() {
    let r = region(
        "square",
        vec![vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]],
    );
    let full = index("square", &r).slots.len();
    assert!(
        SliceIndex::within(&r, full, 8).is_some(),
        "an index at its limit is kept"
    );
    assert!(
        SliceIndex::within(&r, full - 1, 8).is_none(),
        "an index past its limit is refused"
    );
}

/// A closed self-made relief (a dome with ripples, the shape of #7515's
/// repro) on a `w` mm square grid of `s` mm.
fn relief(w: f64, s: f64) -> Vec<Triangle> {
    let n = (w / s).round() as usize;
    let h = |i: usize, j: usize| {
        let (x, y) = (i as f64 * s, j as f64 * s);
        let (u, v) = (x / w - 0.5, y / w - 0.5);
        let dome = (1.0 - (u / 0.45).powi(2) - (v / 0.45).powi(2))
            .max(0.0)
            .sqrt();
        let rip = 0.10
            * (x / 11.0 * std::f64::consts::TAU).sin()
            * (y / 9.0 * std::f64::consts::TAU).cos()
            + 0.05 * ((x + y) / 5.0 * std::f64::consts::TAU).sin();
        8.0 + 8.0 * (dome * (0.85 + rip)).max(0.0)
    };
    let p = |i: usize, j: usize, top: bool| {
        Point3::new(i as f64 * s, j as f64 * s, if top { h(i, j) } else { 0.0 })
    };
    let mut t = Vec::new();
    for i in 0..n {
        for j in 0..n {
            t.push(Triangle::new(
                p(i, j, true),
                p(i + 1, j, true),
                p(i + 1, j + 1, true),
            ));
            t.push(Triangle::new(
                p(i, j, true),
                p(i + 1, j + 1, true),
                p(i, j + 1, true),
            ));
        }
    }
    let rim: Vec<(usize, usize)> = (0..n)
        .map(|i| (i, 0))
        .chain((0..n).map(|j| (n, j)))
        .chain((1..=n).rev().map(|i| (i, n)))
        .chain((1..=n).rev().map(|j| (0, j)))
        .collect();
    let mid = Point3::new(w / 2.0, w / 2.0, 0.0);
    for k in 0..rim.len() {
        let ((i0, j0), (i1, j1)) = (rim[k], rim[(k + 1) % rim.len()]);
        let (b0, b1, t0, t1) = (
            p(i0, j0, false),
            p(i1, j1, false),
            p(i0, j0, true),
            p(i1, j1, true),
        );
        t.extend([
            Triangle::new(b0, b1, t1),
            Triangle::new(b0, t1, t0),
            Triangle::new(mid, b1, b0),
        ]);
    }
    t
}

fn relief_sections() -> Vec<(f64, Region)> {
    let mesh = relief(30.0, 0.5);
    [9.0, 11.3, 13.7, 14.9]
        .into_iter()
        .map(|z| match crate::geometry::slice::material_above(&mesh, z) {
            Ok(r) => (z, r),
            Err(e) => panic!("relief section at {z}: {e:?}"),
        })
        .collect()
}

#[test]
fn a_relief_section_reads_as_region_contains() {
    let sections = relief_sections();
    let most = sections
        .iter()
        .map(|(_, r)| r.loops().len())
        .max()
        .unwrap_or(0);
    assert!(most > 1, "the ripples give islands: at most {most} loops");
    for (z, r) in sections {
        agree(&format!("relief at {z}"), &r, &steps(-0.5, 30.5, 61));
    }
}

/// #7515: the index keeps a few bytes for each edge (the Y-slab index it
/// replaced kept 133 on the 60 mm relief).
#[test]
fn the_index_keeps_few_bytes_per_edge() {
    for (z, r) in relief_sections() {
        let ix = index("relief", &r);
        let edges = super::edges(&r).count();
        let bytes = ix.start.capacity() * 4
            + ix.slots.capacity() * 8
            + ix.lens.capacity()
            + ix.long.capacity() * std::mem::size_of::<super::Long>()
            + ix.tops.capacity() * 4;
        assert!(
            bytes <= 20 * edges + 64,
            "section at {z}: {bytes} bytes for {edges} edges"
        );
        // The cached slice keeps the region and this index, nothing more.
        assert!(IndexedSlice::new(r).index.is_some());
    }
}

#[path = "slice_index_long_tests.rs"]
mod long;
