//! #4895 step c2, law `rows_limit`: the zigzag rows guide with the load
//! limit (`docs/design/path-kernel-k0-rev3.md` 2.2 "Zigzag rows", 2.4, 5.2
//! and 5.4; `docs/decisions/4895-c2-rows-limit.md`). The rows are parallel
//! lines at the angle across the tool-centre area, at most the step apart,
//! cut from the row through S outward (up, then down), each in the other
//! direction than its neighbour. Each point is within the step of what is
//! cut before it (read here on its own, from the cuts); the load stage (a5)
//! reads the same cuts on the material. A sharp convex corner is no
//! refusal for rows (it is for rings). The refusals are in
//! `rows_limit_refusals.rs`.
//!
//! The controls: tool D8 (R 4), leave 0.2, a slot of 17 x 60 (the tool-centre
//! area is 8.6 x 51.6), the helix D6 (r0 = 3) about S = (0, 0.3), step 1.6.

use super::boundary_field::{STEP, TOL, p, pocket, poly};
use super::rings_limit::{Stock, opening};
use camcraft_pathkernel::guide::rings_limit::{Opening, RingsInput, rings_limit};
use camcraft_pathkernel::guide::rows_limit::{LimitedRows, RowsInput, rows_limit};
use camcraft_pathkernel::load::{LimitInput, PLAN_TOL, load_limit};
use camcraft_pathkernel::{KernelRegion, Point2, Verdict};

const R: f64 = 4.0;
/// The slack of the reads: the tolerance of the clip and the sampling.
const FLAT: f64 = 0.005;

/// The slot 17 wide (x) and 60 long (y): its rows at angle 0 are 8.6 long.
pub(super) fn slot() -> KernelRegion {
    pocket(poly(&[(-8.5, -30.0), (8.5, -30.0), (8.5, 30.0), (-8.5, 30.0)]), vec![])
}

/// The slot turned a quarter turn: 60 wide and 17 high.
fn slot_turned() -> KernelRegion {
    pocket(poly(&[(-30.0, -8.5), (30.0, -8.5), (30.0, 8.5), (-30.0, 8.5)]), vec![])
}

pub(super) fn guide(r: &KernelRegion, o: &Opening, step: f64, angle: f64) -> Verdict<LimitedRows> {
    rows_limit(r, o, &RowsInput::new(step, TOL, angle).unwrap()).unwrap()
}

/// The distance from `q` to the segment `a b`.
fn seg(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((q.x - a.x) * dx + (q.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

#[test]
fn rows_limit_the_rows_are_the_step_spaced_lines_cut_from_the_row_through_s_outward() {
    let v = guide(&slot(), &opening(p(0.0, 0.3), 3.0), STEP, 0.0);
    assert!(v.postable(), "done: {v:?}");
    let g = v.out().unwrap();
    // Centre area y in [-25.8, 25.8]: 33 gaps of 1.5636 (at most the step), 34 rows.
    assert!((g.spacing() - 51.6 / 33.0).abs() <= 1e-9 && g.spacing() <= STEP, "spacing {}", g.spacing());
    let order: Vec<u32> = g.rows().iter().map(|r| r.index()).collect();
    let want: Vec<u32> = (17..=33).chain((0..=16).rev()).collect();
    assert_eq!(order, want, "the row through S (index 17, y 0.78) first, then up, then down");
    for row in g.rows() {
        let i = row.index();
        let y = -25.8 + f64::from(i) * g.spacing();
        assert!((row.from().y - y).abs() <= 1e-9 && (row.to().y - y).abs() <= 1e-9, "row {i} lies at y {y}");
        let (a, b) = (row.from().x, row.to().x);
        let rightward = (i32::try_from(i).unwrap() - 17).rem_euclid(2) == 0;
        assert!(if rightward { a < b } else { a > b }, "row {i}: each row runs the other way than its neighbour ({a} to {b})");
        assert!((a.abs() - 4.3).abs() <= TOL && (b.abs() - 4.3).abs() <= TOL, "row {i} ends on the wall of the centre area: {a} {b}");
    }
    assert_eq!(g.cuts().len(), 34);
}

#[test]
fn rows_limit_each_point_is_within_the_step_of_what_is_cut_before_it() {
    // The construction reading, on its own, from the cuts: each point of a row
    // against every earlier row (as a segment) and the opening circle.
    let v = guide(&slot(), &opening(p(0.0, 0.3), 3.0), STEP, 0.0);
    let g = v.out().unwrap();
    let cuts = g.cuts();
    let mut largest: f64 = 0.0;
    for (i, c) in cuts.iter().enumerate() {
        for k in 0..=860 {
            let t = f64::from(k) / 860.0;
            let q = p(c[0].x + (c[1].x - c[0].x) * t, c[0].y + (c[1].y - c[0].y) * t);
            let open = (q.x.hypot(q.y - 0.3) - 3.0).max(0.0);
            let d = cuts[..i].iter().map(|e| seg(q, e[0], e[1])).fold(open, f64::min);
            largest = largest.max(d);
        }
    }
    assert!(largest <= STEP + FLAT, "the largest distance {largest} is within the step {STEP}");
    assert!(largest >= g.spacing() - FLAT, "and it is the spacing of the rows: {largest}");
    assert!(g.worst() <= largest + 1e-9 && largest <= g.worst() + g.resolution(), "the stage reads {} for {largest}", g.worst());
}

#[test]
fn rows_limit_the_angle_turns_the_rows_with_the_area() {
    // The slot turned by a quarter turn with the rows at 90 deg and S turned
    // with it is the same plan, turned: (x, y) becomes (-y, x).
    let a = guide(&slot(), &opening(p(0.0, 0.3), 3.0), STEP, 0.0);
    let b = guide(&slot_turned(), &opening(p(-0.3, 0.0), 3.0), STEP, 90.0);
    let (a, b) = (a.out().unwrap(), b.out().unwrap());
    assert_eq!(a.rows().len(), b.rows().len());
    for (x, y) in a.rows().iter().zip(b.rows()) {
        assert_eq!(x.index(), y.index());
        let turned = |q: Point2| p(-q.y, q.x);
        for (m, n) in [(x.from(), y.from()), (x.to(), y.to())] {
            assert!((turned(m).x - n.x).abs() <= 1e-9 && (turned(m).y - n.y).abs() <= 1e-9, "{m:?} turned is not {n:?}");
        }
    }
}

#[test]
fn rows_limit_the_load_stage_passes_each_row_on_the_stock_the_rows_before_it_left() {
    // The material reading of a5 on each row alone, on the stock left by the
    // helix and the flat circle (a bore of radius 3 + R about S) and by the
    // rows cut before it (the tool disc along each): no LOAD_OVER and no
    // FULL_WIDTH_SLOT, and the reading is about the spacing.
    let r = slot();
    let g = guide(&r, &opening(p(0.0, 0.3), 3.0), STEP, 0.0).out().unwrap().clone();
    let cuts = g.cuts();
    let input = LimitInput::new(STEP, TOL).unwrap();
    let mut largest: f64 = 0.0;
    for (i, c) in cuts.iter().enumerate() {
        let before = &cuts[..i];
        let stock = Stock(|q: Point2| q.x.hypot(q.y - 0.3) > 3.0 + R && before.iter().all(|e| seg(q, e[0], e[1]) > R));
        let v = load_limit(&r, &stock, &input, std::slice::from_ref(c)).unwrap_or_else(|e| panic!("row {i}: {e:?}"));
        largest = largest.max(v.out().unwrap().worst);
    }
    assert!(largest <= STEP * (1.0 + PLAN_TOL), "reading {largest} within the limit");
    assert!(largest >= g.spacing() - 0.1, "and the reading is about the spacing: {largest}");
}

#[test]
fn rows_limit_the_load_stage_reads_the_turn_between_two_rows_high_on_the_whole_serpentine() {
    // Finding, not a rule: a5 counts a jump between two cuts as path and the
    // path within one tool diameter behind a place as the same stroke. At the
    // start of a row the end of the row before it is one spacing away along
    // that path, so its discs do not count as cut: the read is high (2.09 for
    // 1.68 at the start of row 19, with the row 18 just cut). So the whole
    // serpentine is refused by a5 at a turn. The link stage (c3) must feed a5
    // so that this does not hold; the guide is within the limit (the test
    // above). If a5 or the link changes this, this test moves with it.
    let r = slot();
    let g = guide(&r, &opening(p(0.0, 0.3), 3.0), STEP, 0.0).out().unwrap().clone();
    let stock = Stock(|q: Point2| q.x.hypot(q.y - 0.3) > 3.0 + R);
    let e = load_limit(&r, &stock, &LimitInput::new(STEP, TOL).unwrap(), &g.cuts()).unwrap_err();
    assert_eq!(e.refusal().reason(), camcraft_pathkernel::load::LOAD_OVER);
    assert!(e.refusal().place().is_some_and(|q| (q.x.abs() - 4.3).abs() <= 0.01), "at the end of a row: {:?}", e.refusal().place());
}

#[test]
fn rows_limit_rows_pass_the_sharp_corners_that_rings_refuse() {
    // A diamond (half width 8.5, half height 30): its tool-centre area has two
    // sharp corners. The rows shrink outward from the row through S, so each
    // point has its foot on the row before it, one spacing away.
    let r = pocket(poly(&[(-8.5, 0.0), (0.0, -30.0), (8.5, 0.0), (0.0, 30.0)]), vec![]);
    let o = opening(p(0.0, 0.0), 3.0);
    let v = guide(&r, &o, STEP, 0.0);
    assert!(v.postable(), "done: {v:?}");
    let g = v.out().unwrap();
    assert!(g.worst() <= STEP * (1.0 + PLAN_TOL) && g.worst() >= g.spacing() - FLAT, "worst {}", g.worst());
    let lens: Vec<f64> = g.rows().iter().map(|w| (w.to().x - w.from().x).abs()).collect();
    let (up, down) = lens.split_at(lens.len() / 2);
    assert!(up.windows(2).chain(down.windows(2)).all(|w| w[1] <= w[0] + 1e-6), "shorter outward from the first row: {lens:?}");
    let e = rings_limit(&r, &o, &RingsInput::new(STEP, TOL).unwrap());
    assert!(e.is_err(), "the rings refuse the same diamond: {e:?}");
}

#[test]
fn rows_limit_is_pure_in_its_inputs() {
    let (r, o) = (slot(), opening(p(0.0, 0.3), 3.0));
    assert_eq!(guide(&r, &o, STEP, 0.0), guide(&r, &o, STEP, 0.0));
}
