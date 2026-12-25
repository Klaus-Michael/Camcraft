//! #7307: the XY index never loses a cut. Each read through it is compared
//! with the read of every cut.
//! Provenance: our own block-and-pass fixtures, full linear scans as the
//! reference.

use super::super::carry_exact::Frame;
use super::super::carry_history::Shape;
use super::super::cut::SimOp;
use super::super::field_sweep::Sweep;
use super::*;
use crate::cl::{ArcPlane, Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;

fn feed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(300.0))
}

/// A block with a floor: an exact read needs a finite stock ray.
fn block(x1: f64, y1: f64) -> History {
    let mut h = History::block(-10.0, -10.0, x1, y1, 10.0, 0.5);
    h.lo.z = 0.0;
    h
}

fn cut(h: &mut History, moves: &[Move], radius: f64, ball: bool, cone: Option<f64>, corner: Option<f64>) {
    h.add_ops(&[SimOp { moves, radius, ball, cone, corner }]).expect("the cut is retained");
}

/// Every tool kind and move kind, spread over 60 x 40 mm.
fn mixed() -> History {
    let mut h = block(60.0, 40.0);
    let passes: Vec<Move> = (0..40)
        .map(|i| {
            let (x, y) = (f64::from(i % 8) * 6.5, f64::from(i / 8) * 7.0);
            feed((x, y, 3.0 + f64::from(i % 5)), (x + 2.5, y + f64::from(i % 3), 4.0))
        })
        .collect();
    cut(&mut h, &passes, 0.7, false, None, None);
    cut(&mut h, &[feed((-5.0, 20.0, 6.0), (55.0, 22.0, 6.0))], 1.5, true, None, None);
    cut(&mut h, &[feed((30.0, 5.0, 8.0), (33.0, 5.0, 7.0))], 1.0, false, Some(0.6), None);
    cut(&mut h, &[feed((10.0, 30.0, 5.0), (18.0, 31.0, 5.0))], 2.0, false, None, Some(0.5));
    let xy = feed((44.0, 30.0, 7.0), (40.0, 34.0, 7.0)).with_arc(Point2::new(40.0, 30.0), true);
    let xz = feed((14.0, 2.0, 9.0), (16.0, 2.0, 7.0)).with_arc_in(Point2::new(16.0, 9.0), false, ArcPlane::Xz);
    cut(&mut h, &[xy, xz], 1.0, false, None, None);
    h
}

/// As cut, flipped over X, and a quarter turn about X (tool axis along Y).
fn frames() -> [Frame; 3] {
    let t = Point3::new(1.5, -2.5, 0.25);
    [
        Frame::IDENTITY,
        Frame { q: [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]], t },
        Frame { q: [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], t },
    ]
}

/// Each read of `h` in the box `(x, y)` and at its middle is the read of
/// every cut. Answers how many cuts the box read left out.
fn same_as_every_cut(h: &History, x: (f64, f64), y: (f64, f64)) -> usize {
    let ids = h.region_cut_ids(x.0, x.1, y.0, y.1);
    assert!(ids.is_sorted_by(|a, b| a > b), "newest first, each one time: {ids:?}");
    for (i, c) in h.cuts.iter().enumerate() {
        let (lo, hi) = cut_current_bounds(c);
        let misses = hi.x < x.0 || lo.x > x.1 || hi.y < y.0 || lo.y > y.1;
        assert!(misses || ids.contains(&i), "cut {i} meets {x:?} x {y:?} and is not read");
    }
    let (mx, my) = (0.5 * (x.0 + x.1), 0.5 * (y.0 + y.1));
    assert_eq!(h.spans(mx, my), h.spans_among(mx, my, None), "the column at ({mx}, {my})");
    h.cuts.len() - ids.len()
}

#[test]
fn the_index_reads_what_every_cut_reads() {
    let stock = mixed();
    for frame in frames() {
        let h = stock.turned(frame);
        let (lo, hi) = h.bounds();
        let (mut left_out, mut cut_columns) = (0, 0);
        let n = 23;
        for iy in 0..=n {
            for ix in 0..=n {
                let x = lo.x + (hi.x - lo.x) * f64::from(ix) / f64::from(n);
                let y = lo.y + (hi.y - lo.y) * f64::from(iy) / f64::from(n);
                let w = 0.05 + f64::from((ix * 7 + iy * 3) % 11);
                left_out += same_as_every_cut(&h, (x - w, x + w), (y - w, y + w));
                cut_columns += usize::from(h.spans(x, y).is_ok_and(|s| s != [(lo.z, hi.z)]));
            }
        }
        assert!(cut_columns > 0, "no column met a cut: nothing was compared");
        // A tool axis that lies in XY leaves each cut open along it.
        if frame.q[2][2] != 0.0 {
            assert!(left_out > 0, "the index left nothing out: it was not tested");
        }
    }
}

#[test]
fn far_apart_cuts_stay_readable_in_a_bounded_grid() {
    for (far_x, far_y) in [(1e16, 0.0), (1e15, 1e15), (1e16, 1e16), (1e100, 1e100)] {
        let mut h = block(2.0 * far_x + 1.0, 2.0 * far_y + 10.0);
        for (x, y) in [(0.0, 0.0), (far_x, far_y)] {
            cut(&mut h, &[feed((x, y, 5.0), (x, y, 5.0))], 1.0, false, None, None);
        }
        let index = h.index();
        if let Some((grid, buckets)) = &index.grid {
            assert!(buckets.len() <= MAX_CELLS && buckets.len() == grid.nx * grid.ny, "{} cells", buckets.len());
        }
        for (x, y) in [(0.0, 0.0), (far_x, far_y)] {
            assert_eq!(h.spans(x, y), Ok(vec![(0.0, 5.0)]), "the cut at ({x}, {y})");
            same_as_every_cut(&h, (x, x), (y, y));
        }
    }
}

#[test]
fn bounds_too_wide_for_a_grid_put_every_cut_in_every_read() {
    assert!(Grid::fit([-f64::MAX, f64::MAX, 0.0, 1.0]).is_none(), "the span is past f64");
    let g = Grid::fit([0.0, f64::MAX, 0.0, f64::MAX]).expect("a wide cell does it");
    assert!(g.nx * g.ny <= MAX_CELLS, "{g:?}");
    assert_eq!(g.cells([0.0, f64::MAX, 0.0, 0.0]).1, g.nx - 1);
}

#[test]
fn a_cut_with_unreadable_bounds_is_read_by_every_query() {
    let mut h = mixed();
    let bad = h.cuts.len();
    let mut broken = h.cuts[0].clone();
    let o = Point3::new(0.0, 0.0, 5.0);
    broken.shape = Shape::Sweep(Arc::new(Sweep::Ball { c0: o, c1: o, r: f64::NAN }));
    assert!(broken.reach().iter().all(|v| v.is_finite()), "only one of the two bounds is bad");
    h.cuts.push(broken);
    assert!(h.index().always.contains(&bad));
    assert_eq!(h.index().reaches[bad], Cut::OPEN, "the column read does not skip it");
    assert!(h.region_cut_ids(50.0, 50.1, 35.0, 35.1).contains(&bad));
}

#[test]
fn cuts_replaced_by_as_many_others_are_indexed_again() {
    let mut h = block(60.0, 40.0);
    cut(&mut h, &[feed((0.0, 0.0, 5.0), (1.0, 0.0, 5.0))], 1.0, false, None, None);
    assert_eq!(h.spans(50.0, 30.0), Ok(vec![(0.0, 10.0)]));
    h.truncate_cuts(0);
    cut(&mut h, &[feed((50.0, 30.0, 5.0), (51.0, 30.0, 5.0))], 1.0, false, None, None);
    assert_eq!(h.spans(50.0, 30.0), Ok(vec![(0.0, 5.0)]), "the index is of the old cuts");
    assert_eq!(h.spans(0.0, 0.0), Ok(vec![(0.0, 10.0)]));
}
