//! #4895 step c1, law `rings_limit`: the offset rings guide with the load
//! limit (`docs/design/path-kernel-k0-rev3.md` 2.2 "Offset rings", 2.4, 5.2
//! and 5.4; `docs/decisions/4895-c1-rings-limit.md`). On control 1 (the
//! round pocket) the rings are the level sets of the wall distance at
//! `k x step`, cut from the deepest outward; each point is within the step of
//! what is cut before it (read here on its own, from the points); the load
//! stage (a5) reads the same cuts on the material and passes them, with no
//! full-width cut; a ring inside the opening is not cut. The refusals are in
//! `rings_limit_refusals.rs`.
//!
//! The controls: tool D8 (R 4), leave 0.2, so the tool-centre area of
//! control 1 is the disc of radius 20.8; the helix D6 (r0 = 3); the step 1.6.

use super::boundary_field::{STEP, TOL, control1, p, pocket, poly};
use camcraft_pathkernel::guide::rings_limit::{LimitedRings, Opening, RingsInput, rings_limit};
use camcraft_pathkernel::load::{LimitInput, PLAN_TOL, StockRead, load_limit};
use camcraft_pathkernel::{KernelRegion, Loop, Point2, Verdict};

const R: f64 = 4.0;
/// The flattening of the polygon offset (5 um) and of the 720-gon wall.
const FLAT: f64 = 0.006;

pub(super) struct Stock<F: Fn(Point2) -> bool>(pub F);

impl<F: Fn(Point2) -> bool> StockRead for Stock<F> {
    fn material_at(&self, q: Point2) -> Option<bool> {
        Some((self.0)(q))
    }

    /// A stand-in with no loop: the cell centres read it (#4555).
    fn boundary(&self) -> Vec<&Loop> {
        Vec::new()
    }
}

pub(super) fn opening(at: Point2, r0: f64) -> Opening {
    Opening::new(at, r0).unwrap()
}

pub(super) fn guide(r: &KernelRegion, o: &Opening, step: f64) -> Verdict<LimitedRings> {
    rings_limit(r, o, &RingsInput::new(step, TOL).unwrap()).unwrap()
}

fn rad(q: Point2) -> f64 {
    q.x.hypot(q.y)
}

/// The distance from `q` to the closed ring `ring`.
fn to_ring(q: Point2, ring: &[Point2]) -> f64 {
    let mut best = f64::INFINITY;
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let t = (((q.x - a.x) * dx + (q.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        best = best.min((q.x - a.x - t * dx).hypot(q.y - a.y - t * dy));
    }
    best
}

#[test]
fn rings_limit_control_1_rings_are_the_level_sets_cut_deepest_first() {
    let v = guide(&control1(), &opening(p(0.0, 0.0), 3.0), STEP);
    assert!(v.postable(), "done: {v:?}");
    let g = v.out().unwrap();
    // Levels k = 0..=12 have radius 20.8 - 1.6 k; the one at 1.6 (k = 12) lies inside the opening (radius 3) and is not cut.
    let levels: Vec<u32> = g.rings().iter().map(|r| r.level()).collect();
    assert_eq!(levels, (0..=11).rev().collect::<Vec<u32>>(), "deepest first, the ring inside the opening dropped");
    for ring in g.rings() {
        let want = 20.8 - STEP * f64::from(ring.level());
        let worst = ring.pts().iter().map(|q| (rad(*q) - want).abs()).fold(0.0, f64::max);
        assert!(worst <= FLAT, "level {}: radius off the level set by {worst}", ring.level());
        assert!(ring.pts().len() >= 3 && ring.pts().first() != ring.pts().last(), "an open vertex list: the closure is implicit");
    }
    let notes = match &v {
        Verdict::Done { notes, .. } => notes.iter().map(|n| n.text().to_string()).collect::<Vec<_>>(),
        _ => vec![],
    };
    assert!(notes.iter().any(|t| t.contains("1 ring(s) lie inside the opening")), "named in a note: {notes:?}");
}

#[test]
fn rings_limit_each_point_is_within_the_step_of_what_is_cut_before_it() {
    // The construction reading, on its own: the points of each ring against
    // the next deeper ring cut before it (the opening circle for the first).
    let v = guide(&control1(), &opening(p(0.0, 0.0), 3.0), STEP);
    let g = v.out().unwrap();
    let cuts = g.cuts();
    let mut largest: f64 = 0.0;
    for (i, ring) in g.rings().iter().enumerate() {
        for q in ring.pts() {
            let d = if i == 0 { (rad(*q) - 3.0).max(0.0) } else { to_ring(*q, g.rings()[i - 1].pts()) };
            largest = largest.max(d);
        }
        assert_eq!(cuts[i].first(), cuts[i].last(), "a cut is a closed polyline");
    }
    assert!(largest <= STEP + FLAT, "the largest distance {largest} is within the step {STEP}");
    assert!(largest >= STEP - FLAT, "and it is the step: {largest}");
    assert!((g.worst() - largest).abs() <= g.resolution() + FLAT, "the stage reads {} for {largest}", g.worst());
}

#[test]
fn rings_limit_the_load_stage_passes_the_rings_with_no_full_width_cut() {
    // The material reading of a5 on the cuts, on the stock left by the
    // helix and the flat circle (a bore of radius 3 + R): no LOAD_OVER and no
    // FULL_WIDTH_SLOT, and the reading is the step.
    let r = control1();
    let g = guide(&r, &opening(p(0.0, 0.0), 3.0), STEP).out().unwrap().clone();
    let stock = Stock(|q: Point2| rad(q) > 3.0 + R);
    let v = load_limit(&r, &stock, &LimitInput::new(STEP, TOL).unwrap(), &g.cuts()).unwrap();
    let read = v.out().unwrap();
    assert!(read.worst <= STEP * (1.0 + PLAN_TOL), "reading {} within the limit", read.worst);
    assert!(read.worst >= STEP - 0.1, "and the reading is about the step: {}", read.worst);
    assert!(read.exempt.is_empty(), "no load place is needed: a round wall has no sharp corner");
}

#[test]
fn rings_limit_a_wide_opening_leaves_out_every_ring_it_clears() {
    // An opening circle of radius 10 clears the rings of radius 1.6 to 9.6
    // (levels 12 to 7): the rings at 11.2 and beyond are cut, the first of
    // them 1.2 outside the circle.
    let r = control1();
    let v = guide(&r, &opening(p(0.0, 0.0), 10.0), STEP);
    assert!(v.postable());
    let g = v.out().unwrap();
    assert_eq!(g.rings().iter().map(|x| x.level()).collect::<Vec<_>>(), (0..=6).rev().collect::<Vec<u32>>());
    let stock = Stock(|q: Point2| rad(q) > 10.0 + R);
    let read = load_limit(&r, &stock, &LimitInput::new(STEP, TOL).unwrap(), &g.cuts()).unwrap();
    assert!(read.out().unwrap().worst <= STEP * (1.0 + PLAN_TOL));
}

#[test]
fn rings_limit_the_first_ring_is_the_deepest_one_outside_the_opening() {
    // The deepest ring kept is the deepest one with a point outside the
    // opening circle (plus the tolerance): level 12 (radius 1.6) for no
    // circle, level 11 (radius 3.2) for radius 2.9 and for radius 3.
    for (r0, level, radius) in [(0.0, 12, 1.6), (2.9, 11, 3.2), (3.0, 11, 3.2)] {
        let v = guide(&control1(), &opening(p(0.0, 0.0), r0), STEP);
        let first = &v.out().unwrap().rings()[0];
        assert_eq!(first.level(), level, "r0 {r0}");
        assert!(first.pts().iter().all(|q| (rad(*q) - radius).abs() <= FLAT), "r0 {r0}");
    }
}

#[test]
fn rings_limit_is_pure_in_its_inputs() {
    let (r, o) = (control1(), opening(p(0.0, 0.0), 3.0));
    assert_eq!(guide(&r, &o, STEP), guide(&r, &o, STEP));
}

#[test]
fn rings_limit_a_square_pocket_is_refused_at_a_sharp_ring_corner() {
    // Level k of a square has sharp corners; a corner of one ring is the step
    // times the square root of 2 from the corner of the next ring: above the
    // limit. Refused by name at the first such corner (k = 20: 3.8 from the
    // centre), never passed: the rings of a sharp corner need a corner rule
    // that the design does not give (decision file, open question).
    let r = pocket(poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]), vec![]);
    let e = rings_limit(&r, &opening(p(0.0, 0.0), 3.0), &RingsInput::new(STEP, TOL).unwrap()).unwrap_err();
    assert_eq!((e.stage(), e.reason()), (camcraft_pathkernel::Stage::Guide, camcraft_pathkernel::load::LOAD_OVER));
    let at = e.place().expect("the place");
    assert!((at.x.abs() - 3.8).abs() <= 0.05 && (at.y.abs() - 3.8).abs() <= 0.05, "at the corner of level 20: {at:?}");
}

/// #7689 review: a tolerance is never read as cleared stock. A tolerance
/// above the plan tolerance is refused by name; at the plan tolerance a
/// zero-radius opening still cuts every ring of control 1, so no uncut
/// pocket plans as done.
#[test]
fn rings_limit_a_tolerance_never_counts_as_cleared_stock() {
    let r = control1();
    let o = opening(p(0.0, 0.0), 0.0);
    let big = RingsInput::new(STEP, 100.0).unwrap_err();
    assert!(big.to_string().contains("at most the plan tolerance"), "{big}");
    let v = rings_limit(&r, &o, &RingsInput::new(STEP, PLAN_TOL).unwrap()).unwrap();
    assert!(v.postable());
    assert_eq!(v.out().unwrap().rings().len(), 13, "each ring is cut: none is dropped for the tolerance");
}
