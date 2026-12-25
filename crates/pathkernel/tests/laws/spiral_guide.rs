//! #4895 step a4, law `spiral_guide`: the morphing spiral guide
//! (`docs/design/path-kernel-k0-rev3.md` 3.1, 2.2 and 6). On the controls
//! 1, 2 and 4: N is the formula `ceil(max (R - r0) / step)` (12 for
//! control 1, 11 with the largest step 17/11 for control 4); each spiral
//! point lies on its ray at `r0 + (R - r0) t`; the radial step per turn is
//! at most the step on each of the 3600 rays and between them; each move
//! turns counter-clockwise about S; the closing loop is one full closed lap
//! on R(phi) (a constant R in control 1, the contour in control 2); each
//! move stays in the clearing region. Each refusal is forced by name.
//! The measures here are computed on their own from the points, not read
//! from the stage.

use super::boundary_field::{RAYS, S4, STEP, TOL, control1, control2, control4, field_of, p, pick, pocket, poly};
use camcraft_pathkernel::boundary::{BoundaryField, FIELD_JUMP, FieldInput, boundary_field};
use camcraft_pathkernel::guide::spiral::{
    BAD_SPIRAL_INPUT, MorphSpiral, SPIRAL_LEAVES, SPIRAL_NOT_PLANAR, SPIRAL_START_OFF_RAY, SPIRAL_TOO_LONG, SpiralInput, spiral_guide,
};
use camcraft_pathkernel::{Chain, KernelRegion, Point2, Region, Selection, Stage, ToolShape, Verdict, WorkPlane, chain_region};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The exactness of a point computed from the field (float only).
const EXACT: f64 = 1e-9;

fn spiral_of(r: &KernelRegion, f: &BoundaryField, start: f64) -> Verdict<MorphSpiral> {
    spiral_guide(r, f, &SpiralInput::new(STEP, start, TOL).unwrap()).unwrap()
}

fn rad(s: Point2, q: Point2) -> f64 {
    (q.x - s.x).hypot(q.y - s.y)
}

/// N by the formula of 3.1, from the rays of the field.
fn formula(f: &BoundaryField, step: f64) -> u32 {
    let reach = f.rays().iter().map(|r| r.r() - f.r0()).fold(0.0, f64::max);
    (reach / step).ceil() as u32
}

/// The radius where the ray at `alpha` from S meets the move `a`-`b`.
fn on_move(s: Point2, alpha: f64, a: Point2, b: Point2) -> f64 {
    let (ux, uy) = (alpha.cos(), alpha.sin());
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (qx, qy) = (a.x - s.x, a.y - s.y);
    (qx * dy - qy * dx) / (ux * dy - uy * dx)
}

/// The radius where the ray at `alpha` from S meets the polyline `poly`
/// (the move whose wedge holds `alpha`).
fn on_poly(s: Point2, alpha: f64, poly: &[Point2]) -> f64 {
    let polar = |q: Point2| (q.y - s.y).atan2(q.x - s.x);
    poly.windows(2)
        .find(|w| {
            let (off, wide) = ((alpha - polar(w[0])).rem_euclid(TAU), (polar(w[1]) - polar(w[0])).rem_euclid(TAU));
            off <= wide
        })
        .map_or(f64::NAN, |w| on_move(s, alpha, w[0], w[1]))
}

/// The distance from `q` to the nearest edge of `r`.
fn to_edges(r: &Region, q: Point2) -> f64 {
    let mut best = f64::INFINITY;
    for l in r.loops() {
        let pts = l.points();
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let t = (((q.x - a.x) * dx + (q.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            best = best.min((q.x - a.x - t * dx).hypot(q.y - a.y - t * dy));
        }
    }
    best
}

/// The laws of each spiral: the blend on the rays, the step per turn on the
/// rays and between them, counter-clockwise moves, the closed lap on R(phi)
/// or on the contour.
fn holds_the_laws(m: &MorphSpiral, f: &BoundaryField, r: &KernelRegion, step: f64, start_ray: usize) {
    let (s, n, rays) = (f.at(), f.rays().len(), f.rays());
    let big_n = m.turns() as usize;
    let end = n * big_n;
    let pts = m.pts();
    assert_eq!(m.start_ray(), start_ray);
    assert_eq!(m.spiral().len(), end + 1, "n N + 1 spiral points");
    let polar = |q: Point2| (q.y - s.y).atan2(q.x - s.x).rem_euclid(TAU);
    let on_ray = |q: Point2, k: usize| {
        let off = (polar(q) - rays[k].phi()).rem_euclid(TAU);
        off.min(TAU - off) <= EXACT
    };
    for (j, q) in m.spiral().iter().enumerate() {
        let k = (start_ray + j) % n;
        let want = f.r0() + (rays[k].r() - f.r0()) * j as f64 / end as f64;
        assert!((rad(s, *q) - want).abs() <= EXACT && on_ray(*q, k), "point {j}: r {} on ray {k} for the blend {want}", rad(s, *q));
    }
    // The lap: closed, n ray points on R(phi) in order, and between them
    // only points of the contour of the clearing region.
    let lap = m.closing();
    assert!(rad(*lap.first().unwrap(), *lap.last().unwrap()) <= EXACT, "the lap is closed");
    let clearing = r.planar().unwrap().center();
    let mut next = 0;
    for (i, q) in lap.iter().enumerate() {
        let k = (start_ray + next) % n;
        if on_ray(*q, k) && (rad(s, *q) - rays[k].r()).abs() <= EXACT {
            next += 1;
        } else {
            assert!(to_edges(clearing, *q) <= EXACT, "lap point {i} is neither on R(phi) nor on the contour");
        }
    }
    assert_eq!(next, n + 1, "the lap passes each ray, a full 360 deg");
    let mut largest: f64 = 0.0;
    for j in 0..end {
        // The same ray one turn later (the lap after the last turn): the
        // step per turn, never a crossing.
        let k = (start_ray + j) % n;
        let later = if j + n <= end { rad(s, pts[j + n]) } else { rays[k].r() };
        let g = later - rad(s, pts[j]);
        assert!(g > 0.0 && g <= step, "point {j}: radial step per turn {g}, limit {step}");
        largest = largest.max(g);
        // Between the rays: the mid angle of the wedge, on both turns.
        let b = (k + 1) % n;
        let mid = rays[k].phi() + PI / n as f64;
        let outer = if j + n < end { on_move(s, mid, pts[j + n], pts[j + n + 1]) } else { on_poly(s, mid, lap) };
        let gm = outer - on_move(s, mid, pts[j], pts[j + 1]);
        let ends = (rays[k].r() - f.r0()).max(rays[b].r() - f.r0()) / big_n as f64;
        assert!(gm > 0.0 && gm <= ends + EXACT && gm <= step + EXACT, "wedge {j}: step {gm} between rays with {ends}");
    }
    assert!((m.largest_step() - largest).abs() <= 1e-6, "largest step {} measured {largest}", m.largest_step());
    for (j, w) in pts.windows(2).enumerate() {
        let cross = (w[0].x - s.x) * (w[1].y - s.y) - (w[0].y - s.y) * (w[1].x - s.x);
        assert!(cross > 0.0, "move {j} turns clockwise about S");
    }
}

/// Each point and the quarter points of each move are inside the clearing
/// region or within the tolerance of its edges.
fn stays_inside(m: &MorphSpiral, r: &KernelRegion) {
    let clearing = r.planar().unwrap().center();
    for (j, w) in m.pts().windows(2).enumerate() {
        for u in [0.0, 0.25, 0.5, 0.75] {
            let q = p(w[0].x + u * (w[1].x - w[0].x), w[0].y + u * (w[1].y - w[0].y));
            assert!(clearing.contains(q) || to_edges(clearing, q) <= TOL, "move {j} leaves the clearing region at {q:?}");
        }
    }
}

#[test]
fn spiral_guide_control_1_turns_by_the_formula_and_closes_with_a_full_lap() {
    let r = control1();
    let f = field_of(&r, &pick(&r, p(0.0, 0.0), 3.0), None, 0.0, STEP);
    let v = spiral_of(&r, &f, 0.0);
    assert!(v.postable(), "a round pocket is covered: a done verdict");
    let m = v.out().unwrap();
    assert_eq!(m.turns(), formula(&f, STEP), "N by the formula of 3.1");
    assert_eq!(m.turns(), 12, "(20.8 - 3) / 1.6 = 11.1: 12 spiral turns (4895-controls-pin-the-step.md)");
    assert!((m.total_turns() - 13.0).abs() < EXACT, "and one closed lap");
    // The spiral leaves S at the start angle 0, counter-clockwise.
    let (a, b) = (m.pts()[0], m.pts()[1]);
    assert!(rad(a, p(3.0, 0.0)) <= EXACT && b.y > 0.0, "{a:?} then {b:?}");
    // A constant R: the growth per quarter turn is (R - r0) / (4 N) and
    // never above step / 4 (the reference grows at the cap rate, 0.4).
    let q = RAYS / 4;
    for j in 0..m.turns() as usize * RAYS - q {
        let g = rad(m.at(), m.pts()[j + q]) - rad(m.at(), m.pts()[j]);
        assert!((g - (20.8 - 3.0) / 48.0).abs() <= TOL && g <= STEP / 4.0, "quarter from {j}: {g}");
    }
    // The lap is a full circle on R within 0.001.
    assert!(m.closing().iter().all(|q| (rad(m.at(), *q) - 20.8).abs() <= TOL));
    assert_eq!(m.closing().len(), RAYS + 1, "a convex wall: the lap is the n moves on R, no contour point");
    holds_the_laws(m, &f, &r, STEP, 0);
    stays_inside(m, &r);
}

#[test]
fn spiral_guide_control_2_starts_at_90_deg_and_closes_on_the_contour() {
    let r = control2();
    let at = p(0.0, 28.0);
    let f = field_of(&r, &pick(&r, at, 3.0), None, 2.0, STEP);
    let v = spiral_of(&r, &f, FRAC_PI_2);
    assert!(v.postable(), "the rounded T is covered outside its corner places");
    let m = v.out().unwrap();
    assert_eq!(m.turns(), formula(&f, STEP));
    assert!(rad(m.pts()[0], p(0.0, 31.0)) <= EXACT, "the spiral leaves the flat circle at 90 deg: {:?}", m.pts()[0]);
    let lap: Vec<f64> = m.closing().iter().map(|q| rad(at, *q)).collect();
    let (lo, hi) = lap.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    assert!(hi - lo > 10.0, "the lap follows the contour, not a constant R: {lo} .. {hi}");
    // The two concave R4.2 joins of the bar and the stem, seen between two
    // rays: the lap takes their contour vertices there.
    assert!(m.closing().len() > RAYS + 1, "the lap takes contour points at the concave joins: {}", m.closing().len() - RAYS - 1);
    holds_the_laws(m, &f, &r, STEP, RAYS / 4);
    stays_inside(m, &r);
}

#[test]
fn spiral_guide_control_4_confined_spiral_of_11_turns_is_an_incomplete_opening() {
    let r = control4();
    let f = field_of(&r, &pick(&r, p(S4.0, S4.1), 3.0), Some(20.0), 0.0, STEP);
    let v = spiral_of(&r, &f, 0.0);
    assert_eq!(m_turns(&v), 11, "(20 - 3) / 1.6 = 10.6: 11 turns (3.1)");
    let m = v.out().unwrap();
    assert!((m.largest_step() - 17.0 / 11.0).abs() <= EXACT && m.largest_step() <= 1.545 + 5e-4, "largest step {}", m.largest_step());
    assert!(!v.postable(), "the cap leaves the piece uncovered: the fronts finish it, the verdict says so");
    assert!(matches!(&v, Verdict::Incomplete { gaps, .. } if !gaps.list().is_empty()));
    holds_the_laws(m, &f, &r, STEP, 0);
    stays_inside(m, &r);
}

fn m_turns(v: &Verdict<MorphSpiral>) -> u32 {
    v.out().map_or(0, MorphSpiral::turns)
}

#[test]
fn spiral_guide_is_pure() {
    let r = control2();
    let f = field_of(&r, &pick(&r, p(0.0, 28.0), 3.0), None, 2.0, STEP);
    assert_eq!(spiral_of(&r, &f, FRAC_PI_2), spiral_of(&r, &f, FRAC_PI_2));
}

fn refused(r: &KernelRegion, f: &BoundaryField, step: f64, start: f64) -> (Stage, &'static str, Option<Point2>) {
    let e = spiral_guide(r, f, &SpiralInput::new(step, start, TOL).unwrap()).unwrap_err();
    (e.stage(), e.reason(), e.place())
}

#[test]
fn spiral_guide_refuses_by_name() {
    let r = control1();
    let s = pick(&r, p(0.0, 0.0), 3.0);
    let f = field_of(&r, &s, None, 0.0, STEP);
    let bad = [
        (0.0, 0.0, TOL),
        (-1.0, 0.0, TOL),
        (f64::NAN, 0.0, TOL),
        (f64::INFINITY, 0.0, TOL),
        (STEP, f64::NAN, TOL),
        (STEP, 1e6 + 1.0, TOL),
        (STEP, 0.0, 0.0),
        (STEP, 0.0, f64::NAN),
    ];
    for (i, (step, start, tol)) in bad.into_iter().enumerate() {
        let e = SpiralInput::new(step, start, tol).unwrap_err();
        assert_eq!((e.stage(), e.reason()), (Stage::Guide, BAD_SPIRAL_INPUT), "bad input {i}");
    }
    // A start angle of 1e6 rad is taken and reduced to one turn; it is not on a ray.
    assert_eq!(refused(&r, &f, STEP, 1e6).1, SPIRAL_START_OFF_RAY);
    let off = refused(&r, &f, STEP, 1e-4);
    assert_eq!((off.0, off.1, off.2), (Stage::Guide, SPIRAL_START_OFF_RAY, Some(p(0.0, 0.0))));
    // A turn of the rays is the same ray.
    assert!(spiral_guide(&r, &f, &SpiralInput::new(STEP, -TAU, TOL).unwrap()).is_ok());
    // Above 10000 turns, and above 4000000 points (4451 turns of 3600 rays).
    assert_eq!(refused(&r, &f, 1e-4, 0.0).1, SPIRAL_TOO_LONG);
    assert_eq!(refused(&r, &f, 0.004, 0.0).1, SPIRAL_TOO_LONG);
    // A jump of the field above the step (the island of the a3 law): named at the jump.
    let isl = pocket(poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]), vec![poly(&[(15.0, -5.0), (25.0, -5.0), (25.0, 5.0), (15.0, 5.0)])]);
    let fj = field_of(&isl, &pick(&isl, p(-20.0, 0.0), 3.0), None, 0.0, STEP);
    let jump = refused(&isl, &fj, STEP, 0.0);
    assert_eq!((jump.0, jump.1), (Stage::Guide, FIELD_JUMP));
    assert!(jump.2.is_some_and(|q| q.x > -20.0), "the place of the jump: {:?}", jump.2);
    // A region that is not planar.
    let chains = chain_region(
        &Selection::new(vec![Chain::open(vec![p(0.0, 0.0), p(10.0, 0.0)]).unwrap()]).unwrap(),
        WorkPlane::setup_xy(0.0).unwrap(),
        ToolShape::disc(1.0, 0.0, true, 10.0).unwrap(),
        Region::empty(),
    )
    .unwrap();
    assert_eq!(refused(&chains, &f, STEP, 0.0).1, SPIRAL_NOT_PLANAR);
}

#[test]
fn spiral_guide_a_move_that_leaves_the_region_is_refused_at_its_place() {
    // Four rays (0, 90, 180, 270 deg) of a square pocket: the moves between
    // them are chords, and the chord x + y = r crosses the clearing of a
    // square island on the 45 deg line (the island 15.9..19.9 grown by 4.2).
    let r = pocket(poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]), vec![poly(&[(15.9, 15.9), (19.9, 15.9), (19.9, 19.9), (15.9, 19.9)])]);
    let s = pick(&r, p(0.0, 0.0), 3.0);
    let f = boundary_field(&r, &s, &FieldInput::new(None, 0.0, 4, STEP, TOL).unwrap()).unwrap().out().unwrap().clone();
    assert!(f.rays().iter().all(|ray| (ray.r() - 35.8).abs() <= TOL), "the rays miss the island");
    let (stage, reason, at) = refused(&r, &f, STEP, 0.0);
    assert_eq!((stage, reason), (Stage::Guide, SPIRAL_LEAVES));
    let at = at.expect("the place");
    assert!((11.7 - TOL..=24.1 + TOL).contains(&at.x) && (11.7 - TOL..=24.1 + TOL).contains(&at.y), "the place is at the island: {at:?}");
}
