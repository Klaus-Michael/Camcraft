//! Unit pins of the engagement law.
//! - #4555: a strip of stock narrower than one cell reads load because the
//!   raster marks each cell a boundary edge crosses.
//! - #4615: the sliver that two cuts leave between their discs stays
//!   because the sub-cells keep it.
//! - #4636: that sliver reads load at any width and at any place across the
//!   third cut. One raster has a stated most memory.

use super::{MAX_CELLS, MAX_RASTER_BYTES, SUB, Stock, cos_sin, read};
use crate::guide::{Curve, Family};
use crate::load::StockRead;
use crate::{Loop, PlanePoint, Point2, Region};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let p = Point2::new;
    Region::new(vec![
        Loop::new(vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]).unwrap(),
    ])
    .unwrap()
}

struct Shape(Region);

impl StockRead for Shape {
    fn material_at(&self, p: Point2) -> Option<bool> {
        Some(self.0.contains(p))
    }
    fn boundary(&self) -> Vec<&Loop> {
        self.0.loops().iter().collect()
    }
}

fn line(a: Point2, b: Point2) -> Curve {
    let pts = vec![
        PlanePoint::new(a, 0.0).unwrap(),
        PlanePoint::new(b, 0.0).unwrap(),
    ];
    Curve::new(pts, None, false, 0, Family::Row).unwrap()
}

/// The issue's case (#4555): 200 x 200 mm of cutter-centre area, a tool of
/// radius 0.04 mm (a cell of about 0.1 mm) and a strip of stock 0.08 mm wide,
/// moved across one cell in eight steps. A cut down the strip reads load at
/// each step: the cutter meets material across its diameter.
#[test]
fn a_strip_narrower_than_one_cell_reads_load_at_each_offset() {
    let (r, w) = (0.04, 0.08);
    let center = rect(0.0, 0.0, 200.0, 200.0);
    let h = Stock::new(&center, &Shape(rect(0.0, 0.0, 1.0, 1.0)), r).unwrap().cell_size();
    assert!(h > w, "the strip is narrower than one cell ({h})");
    for k in 0..8 {
        let x = 100.0 + f64::from(k) * h / 8.0;
        let stock = Stock::new(&center, &Shape(rect(x, -1.0, x + w, 201.0)), r).unwrap();
        let mid = x + w / 2.0;
        let reads = read(&stock, &[line(Point2::new(mid, 50.0), Point2::new(mid, 150.0))], r);
        assert!(!reads.is_empty());
        let zero = reads.iter().filter(|rd| rd.load.is_nan() || rd.load <= 0.0).count();
        assert_eq!(zero, 0, "offset {k} (x {x:.4}): {zero} of {} reads see no material", reads.len());
    }
}
/// Two cuts leave a sliver 0.03 mm wide between their discs (a cell is
/// 0.05 mm). The third cut runs down the sliver, moved across one cell in
/// eight steps: each read meets the sliver.
#[test]
fn a_sliver_left_between_two_cuts_reads_load_at_each_offset() {
    let (r, g) = (1.0, 0.03);
    let center = rect(-5.0, -5.0, 15.0, 8.0);
    let reader = Shape(rect(-10.0, -10.0, 20.0, 13.0));
    let stock = Stock::new(&center, &reader, r).unwrap();
    let h = stock.cell_size();
    assert!(h > g, "the sliver is narrower than one cell ({h})");
    for k in 0..8 {
        let y0 = f64::from(k) * h / 8.0;
        let (a, b) = (y0, y0 + 2.0 * r + g);
        let mid = y0 + r + g / 2.0;
        let cuts = [
            line(Point2::new(0.0, a), Point2::new(10.0, a)),
            line(Point2::new(0.0, b), Point2::new(10.0, b)),
            line(Point2::new(0.0, mid), Point2::new(10.0, mid)),
        ];
        let reads = read(&stock, &cuts, r);
        let third: Vec<_> = reads.iter().filter(|rd| rd.curve == 2).collect();
        assert!(!third.is_empty());
        let zero = third
            .iter()
            .filter(|rd| rd.load.is_nan() || rd.load <= 0.0)
            .count();
        assert_eq!(
            zero,
            0,
            "offset {k} (y {y0:.4}): {zero} of {} reads see no sliver",
            third.len()
        );
    }
}

/// One cut along the stock edge leaves a strip narrower than one cell.
/// The next cut down that strip meets it (review of #8204, same cause).
#[test]
fn one_cut_at_the_stock_edge_leaves_a_strip_that_the_next_cut_reads() {
    let r = 1.0;
    let center = rect(-5.0, -5.0, 15.0, 8.0);
    let stock = Stock::new(&center, &Shape(rect(-10.0, -10.0, 20.0, 0.048)), r).unwrap();
    let h = stock.cell_size();
    assert!(h > 0.018, "the left strip is narrower than one cell ({h})");
    let cuts = [
        line(Point2::new(-2.0, -0.970), Point2::new(12.0, -0.970)),
        line(Point2::new(0.0, 0.039), Point2::new(10.0, 0.039)),
    ];
    let reads = read(&stock, &cuts, r);
    let second: Vec<_> = reads.iter().filter(|rd| rd.curve == 1).collect();
    assert!(!second.is_empty());
    let zero = second
        .iter()
        .filter(|rd| rd.load.is_nan() || rd.load <= 0.0)
        .count();
    assert_eq!(zero, 0, "{zero} of {} reads see no strip", second.len());
}

/// The rotation table agrees with the platform `cos` and `sin` to well
/// under one part in 10^12 at each whole degree.
#[test]
fn the_rotation_table_is_cos_and_sin_of_each_degree() {
    for deg in -180i32..=180 {
        let (c, s) = cos_sin(deg);
        let t = f64::from(deg).to_radians();
        assert!(
            (c - t.cos()).abs() < 1e-12 && (s - t.sin()).abs() < 1e-12,
            "{deg}: {c} {s}"
        );
    }
}

/// One cut across fresh stock clears its disc and no more: the sub-cells
/// at the rim of the disc keep the material just outside it. A sub-cell
/// that the rim cuts keeps its material (#4636), so the place inside is two
/// sub-cells in from the rim.
#[test]
fn one_cut_clears_its_disc_and_keeps_the_rim() {
    let r = 1.0;
    let center = rect(-5.0, -5.0, 15.0, 8.0);
    let stock = Stock::new(&center, &Shape(rect(-10.0, -10.0, 20.0, 13.0)), r).unwrap();
    let mut s = stock.clone();
    s.clear(Point2::new(5.0, 1.0), r);
    let e = s.cell_size() / 8.0;
    for deg in (0..360).step_by(7) {
        let (c, n) = cos_sin(deg - 180);
        assert!(
            !s.material(Point2::new(5.0 + c * (r - 2.0 * e), 1.0 + n * (r - 2.0 * e))),
            "inside at {deg}"
        );
        assert!(
            s.material(Point2::new(5.0 + c * (r + e), 1.0 + n * (r + e))),
            "rim at {deg}"
        );
    }
}

/// A cut `len` long at the lateral offset `off` from the origin, along the
/// direction at `deg` degrees.
fn slanted(deg: i32, off: f64, len: f64) -> Curve {
    let (c, s) = cos_sin(deg);
    let at = |t: f64| Point2::new(t * c - off * s, t * s + off * c);
    line(at(0.0), at(len))
}

/// The #4636 cases: the sliver is from half a sub-cell to three sub-cells
/// wide, so it can fall between the sub-cell centres or between two degree
/// points of the read. The third cut runs beside the centre of the sliver
/// (the audit of #8221 found 73 of 81 reads at zero load there), at three
/// directions, and the sliver moves across one sub-cell.
#[test]
fn a_sliver_of_any_width_reads_load_at_each_lateral_offset() {
    let r = 1.0;
    let center = rect(-6.0, -6.0, 9.0, 9.0);
    let stock = Stock::new(&center, &Shape(rect(-20.0, -20.0, 20.0, 20.0)), r).unwrap();
    let sub = stock.cell_size() / SUB as f64;
    for deg in [0, 17, 45] {
        for g in [sub / 2.0, 0.007, 0.010, 0.013, 0.016, 0.020] {
            for side in [-0.009, -0.004, 0.0, 0.004, 0.009] {
                for shift in [0.0, sub / 3.0, sub / 1.5] {
                    let cuts = [
                        slanted(deg, shift - r - g / 2.0, 5.0),
                        slanted(deg, shift + r + g / 2.0, 5.0),
                        slanted(deg, shift + side, 5.0),
                    ];
                    let reads = read(&stock, &cuts, r);
                    let third: Vec<_> = reads.iter().filter(|rd| rd.curve == 2).collect();
                    assert!(third.len() >= 41);
                    let zero = third.iter().filter(|rd| rd.load.is_nan() || rd.load <= 0.0).count();
                    assert_eq!(zero, 0, "{deg} deg, sliver {g}, offset {side}, shift {shift}");
                }
            }
        }
    }
}

/// The control of the pin above: a cut over ground that overlapping cuts
/// cleared reads no load at all, so the finer read makes no false material.
#[test]
fn a_cut_over_cleared_ground_reads_no_load() {
    let r = 1.0;
    let center = rect(-6.0, -6.0, 9.0, 9.0);
    let stock = Stock::new(&center, &Shape(rect(-20.0, -20.0, 20.0, 20.0)), r).unwrap();
    for deg in [0, 17, 45] {
        let cuts = [
            slanted(deg, -1.0, 6.0),
            slanted(deg, 0.0, 6.0),
            slanted(deg, 1.0, 6.0),
            slanted(deg, 0.013, 4.0),
        ];
        let reads = read(&stock, &cuts, r);
        let last: Vec<_> = reads.iter().filter(|rd| rd.curve == 3).collect();
        assert!(last.len() >= 33);
        assert!(last.iter().all(|rd| rd.load == 0.0), "{deg} deg: {last:?}");
    }
}

/// The clear by rows is the clear of each sub-cell whose far corner is in
/// the disc. A corner within 1e-9 mm of the circle can go either way.
#[test]
fn the_clear_by_rows_is_the_clear_of_each_whole_sub_cell() {
    let r = 1.0;
    let stock = Stock::new(&rect(0.0, 0.0, 1.0, 1.0), &Shape(rect(-9.0, -9.0, 9.0, 9.0)), r).unwrap();
    let e = stock.cell_size() / SUB as f64;
    for (cx, cy) in [(0.0, 0.0), (0.513, 0.277), (-2.4, 1.0), (3.1, 3.1)] {
        let mut s = stock.clone();
        s.clear(Point2::new(cx, cy), r);
        let mut cleared = 0;
        for v in 0..s.ny * SUB {
            for u in 0..s.nx * SUB {
                let (x, y) = (s.x0 + u as f64 * e - cx, s.y0 + v as f64 * e - cy);
                let far = x.abs().max((x + e).abs()).hypot(y.abs().max((y + e).abs()));
                if (far - r).abs() > 1e-9 {
                    assert_eq!(s.bit(u, v), far > r, "({cx}, {cy}): sub-cell ({u}, {v})");
                    cleared += usize::from(far < r);
                }
            }
        }
        assert!(cleared > 0, "({cx}, {cy}) clears no sub-cell");
    }
}

/// One raster holds at most its stated memory, also for a long and thin
/// box, where the margin cell and the rounding up of each side made more
/// than `MAX_CELLS` cells before (#4636).
#[test]
fn one_raster_holds_at_most_its_stated_memory() {
    assert_eq!(MAX_RASTER_BYTES, 32_000_000);
    for (w, t, r) in [(10_000.0, 10.0, 1.0), (2_000.0, 2_000.0, 1.0), (200.0, 200.0, 0.04), (5.0, 5.0, 1.0)] {
        let stock = Stock::new(&rect(0.0, 0.0, w, t), &Shape(rect(0.0, 0.0, w, t)), r).unwrap();
        assert!(stock.cells.len() as f64 <= MAX_CELLS, "{w} x {t}, r {r}: {} cells", stock.cells.len());
        assert!(std::mem::size_of_val(stock.cells.as_slice()) <= MAX_RASTER_BYTES);
    }
}
