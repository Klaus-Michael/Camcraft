//! #4895 step a5, law `load_limit`: the load limit refusal of the load stage
//! (`docs/design/path-kernel-k0-rev3.md` 5, `docs/decisions/4895-load-limit-check.md`).
//! The material reading of each cutting move is the radial width of new
//! material; above `step x (1 + PLAN_TOL)` it is LOAD_OVER, with the place,
//! the reading and the step; a 180 deg cut is FULL_WIDTH_SLOT; the only
//! exempt places are the discs of one tool radius about the sharp convex
//! vertices of the clearing region (Q16), where the reading is a note. The
//! morphing spiral of control 1 is within the step on the material, and the
//! reading equals its radial step per turn. Each refusal is forced by name.
//!
//! The controls: tool D8 (R 4), leave 0.2, the helix D6 (r0 = 3), so the
//! helix and the flat circle leave a bore of radius 7 about S; the step 1.6.

use super::boundary_field::{STEP, TOL, control1, control2, field_of, p, pick, pocket, poly};
use camcraft_pathkernel::boundary::CornerPlace;
use camcraft_pathkernel::guide::spiral::{MorphSpiral, SpiralInput, spiral_guide};
use camcraft_pathkernel::load::{
    BAD_LIMIT_CUT, BAD_LIMIT_INPUT, FULL_WIDTH_SLOT, LIMIT_TOO_LONG, LOAD_NOT_PLANAR, LOAD_OVER, LOAD_PLACE_NOT_A_CORNER, LimitInput, LimitReading,
    LimitRefusal, PLAN_TOL, StockRead, load_limit,
};
use camcraft_pathkernel::{Chain, KernelRegion, Loop, Point2, Region, Selection, Stage, ToolShape, Verdict, WorkPlane, chain_region};
use std::f64::consts::FRAC_PI_2;

const R: f64 = 4.0;

/// A stock reader from a closure: material where it says so.
struct Stock<F: Fn(Point2) -> bool>(F);

impl<F: Fn(Point2) -> bool> StockRead for Stock<F> {
    fn material_at(&self, q: Point2) -> Option<bool> {
        Some((self.0)(q))
    }
    /// A closure names no boundary loop, so the stage reads cell centres only.
    fn boundary(&self) -> Vec<&Loop> {
        Vec::new()
    }
}

/// The stock after the helix and the flat circle: material outside the bore.
fn bored(at: Point2) -> Stock<impl Fn(Point2) -> bool> {
    Stock(move |q: Point2| (q.x - at.x).hypot(q.y - at.y) > 3.0 + R)
}

fn spiral(r: &KernelRegion, at: Point2, round: f64, start: f64) -> (MorphSpiral, Vec<CornerPlace>) {
    let f = field_of(r, &pick(r, at, 3.0), None, round, STEP);
    let v = spiral_guide(r, &f, &SpiralInput::new(STEP, start, TOL).unwrap()).unwrap();
    (v.out().unwrap().clone(), f.places().to_vec())
}

fn check(r: &KernelRegion, stock: &dyn StockRead, step: f64, corners: Vec<CornerPlace>, cuts: &[Vec<Point2>]) -> Result<Verdict<LimitReading>, LimitRefusal> {
    load_limit(r, stock, &LimitInput::new(step, TOL).unwrap().with_corners(&corners), cuts)
}

/// The corner places (round R2) of the boundary field of `r`, picked at `at`.
fn places(r: &KernelRegion, at: Point2) -> Vec<CornerPlace> {
    field_of(r, &pick(r, at, 3.0), None, 2.0, STEP).places().to_vec()
}

/// The corner place of the field of `r` at the vertex `v`.
fn place_at(r: &KernelRegion, at: Point2, v: Point2) -> CornerPlace {
    let all = places(r, at);
    all.iter().find(|c| (c.vertex().x - v.x).hypot(c.vertex().y - v.y) <= TOL).cloned().unwrap_or_else(|| panic!("no place at {v:?}: {all:?}"))
}

/// The corner place at the top right vertex (35.8, 35.8) of the square.
fn sq_corner() -> CornerPlace {
    place_at(&square(), p(0.0, 0.0), p(35.8, 35.8))
}

/// A square pocket whose clearing region has its top right vertex at `v`.
fn square_to(v: Point2) -> KernelRegion {
    let (x, y) = (v.x + 4.2, v.y + 4.2);
    pocket(poly(&[(x - 50.0, y - 50.0), (x, y - 50.0), (x, y), (x - 50.0, y)]), vec![])
}

fn square() -> KernelRegion {
    pocket(poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]), vec![])
}

fn line(a: (f64, f64), b: (f64, f64)) -> Vec<Vec<Point2>> {
    vec![vec![p(a.0, a.1), p(b.0, b.1)]]
}

fn clean(e: &LimitRefusal) {
    let t = e.text();
    assert!(!t.contains("inf") && !t.contains("NaN"), "only finite numbers: {t}");
}

#[test]
fn load_limit_control_1_spiral_reads_its_radial_step_and_is_within_the_limit() {
    let r = control1();
    let (m, corners) = spiral(&r, p(0.0, 0.0), 0.0, 0.0);
    assert!(corners.is_empty(), "a round pocket has no load place");
    let v = check(&r, &bored(m.at()), STEP, corners, &[m.pts().to_vec()]).unwrap();
    assert!(v.postable(), "{v:?}");
    let Verdict::Done { out, notes, .. } = &v else { panic!("done") };
    assert!(notes.is_empty() && out.exempt.is_empty());
    // The reading is the radial step per turn, (20.8 - 3) / 12, within the
    // over-read bound of the reading (it reads high, never low).
    let s = (20.8 - 3.0) / 12.0;
    assert!(out.resolution < STEP * PLAN_TOL, "resolution {}", out.resolution);
    assert!((out.worst - s).abs() <= out.resolution, "worst {} at {:?}, step per turn {s}", out.worst, out.worst_at);
    assert!(out.worst <= STEP * (1.0 + PLAN_TOL));
}

#[test]
fn load_limit_control_1_spiral_above_a_smaller_step_is_load_over() {
    let r = control1();
    let (m, _) = spiral(&r, p(0.0, 0.0), 0.0, 0.0);
    let e = check(&r, &bored(m.at()), 1.3, vec![], &[m.pts().to_vec()]).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Load, LOAD_OVER));
    let (w, at) = (e.reading().unwrap(), e.refusal().place().unwrap());
    assert!(w > 1.3 * (1.0 + PLAN_TOL) && w <= (20.8 - 3.0) / 12.0 + 0.02, "reading {w}");
    assert_eq!(e.step(), Some(1.3));
    assert!(at.x.hypot(at.y) <= 20.8 + TOL, "the place is on the spiral: {at:?}");
    clean(&e);
}

#[test]
fn load_limit_control_2_spiral_is_within_the_limit_outside_its_corner_places() {
    let r = control2();
    let at = p(0.0, 28.0);
    let (m, corners) = spiral(&r, at, 2.0, FRAC_PI_2);
    assert_eq!(corners.len(), 6, "the six T corners");
    let v = check(&r, &bored(at), STEP, corners.clone(), &[m.pts().to_vec()]).unwrap();
    let Verdict::Done { out, notes, .. } = &v else { panic!("done: {v:?}") };
    assert!(out.worst <= STEP * (1.0 + PLAN_TOL), "worst {} at {:?}", out.worst, out.worst_at);
    assert_eq!(notes.len(), out.exempt.len(), "each exempt reading is a note");
    for e in &out.exempt {
        assert!(corners.iter().any(|c| c.vertex() == e.corner) && (e.at.x - e.corner.x).hypot(e.at.y - e.corner.y) <= R + TOL, "{e:?}");
    }
}

#[test]
fn load_limit_a_side_cut_reads_its_width_and_above_the_step_is_refused_at_its_place() {
    let r = square();
    let band = |ae: f64| Stock(move |q: Point2| q.y > R - ae);
    let v = check(&r, &band(1.2), STEP, vec![], &line((-20.0, 0.0), (20.0, 0.0))).unwrap();
    let out = v.out().unwrap();
    assert!((out.worst - 1.2).abs() <= out.resolution, "worst {}", out.worst);
    // A band edge between two stock samples reads high, never low.
    let v = check(&r, &band(1.21), STEP, vec![], &line((-20.0, 0.0), (20.0, 0.0))).unwrap();
    let w = v.out().unwrap().worst;
    assert!(w >= 1.21 && w <= 1.21 + out.resolution, "worst {w}");
    let e = check(&r, &band(2.0), STEP, vec![], &line((-20.0, 0.0), (20.0, 0.0))).unwrap_err();
    assert_eq!((e.reason(), e.refusal().place()), (LOAD_OVER, Some(p(-20.0, 0.0))));
    assert!((e.reading().unwrap() - 2.0).abs() <= out.resolution && e.step() == Some(STEP));
    clean(&e);
}

#[test]
fn load_limit_a_full_width_cut_is_a_slot_also_in_a_load_place() {
    let r = square();
    let solid = Stock(|_: Point2| true);
    let e = check(&r, &solid, STEP, vec![], &line((-10.0, 0.0), (10.0, 0.0))).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason(), e.refusal().place()), (Stage::Load, FULL_WIDTH_SLOT, Some(p(-10.0, 0.0))));
    assert!((e.reading().unwrap() - 2.0 * R).abs() <= 1e-6);
    let e = check(&r, &solid, STEP, vec![sq_corner()], &line((33.0, 33.0), (35.8, 33.0))).unwrap_err();
    assert_eq!(e.reason(), FULL_WIDTH_SLOT, "the load place exempts the reading, not a slot");
}

#[test]
fn load_limit_a_reading_above_the_step_in_a_load_place_is_a_note_with_its_place() {
    let r = square();
    let band = Stock(|q: Point2| q.y > 35.0);
    let c = sq_corner();
    let v = check(&r, &band, STEP, vec![c.clone()], &line((33.0, 33.0), (35.8, 33.0))).unwrap();
    let Verdict::Done { out, notes, .. } = &v else { panic!("done: {v:?}") };
    assert_eq!((out.exempt.len(), notes.len()), (1, 1));
    let e = out.exempt[0];
    assert!((e.reading - 2.0).abs() <= out.resolution && e.corner == c.vertex(), "{e:?}");
    assert!(notes[0].stage() == Stage::Load && notes[0].text().contains("X35.8000 Y35.8000"), "{}", notes[0].text());
    // The same cut with no named corner, and the same cut farther than one
    // tool radius from the corner: refused.
    let none = check(&r, &band, STEP, vec![], &line((33.0, 33.0), (35.8, 33.0))).unwrap_err();
    assert_eq!((none.reason(), none.refusal().place()), (LOAD_OVER, Some(p(33.0, 33.0))));
    let far = check(&r, &band, STEP, vec![c], &line((30.0, 33.0), (35.8, 33.0))).unwrap_err();
    assert_eq!((far.reason(), far.refusal().place()), (LOAD_OVER, Some(p(30.0, 33.0))));
}

/// A vertex of the clearing region where it turns right (a concave join).
fn reflex(r: &KernelRegion) -> Point2 {
    let c = r.planar().unwrap().center();
    for l in c.loops() {
        let pts = l.points();
        let n = pts.len();
        for k in 0..n {
            let (a, v, b) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
            if (v.x - a.x) * (b.y - v.y) - (v.y - a.y) * (b.x - v.x) < 0.0 {
                return v;
            }
        }
    }
    panic!("the T has concave joins")
}

/// The square with a vertex at the middle of its top edge one geometry unit
/// (1e-6 mm, `geo2d::SCALE`) out: the least turn that a region keeps (a
/// turn of 1e-12 is below the unit within the bounds).
fn bent() -> KernelRegion {
    pocket(poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (0.0, 40.0 + 1e-6), (-40.0, 40.0)]), vec![])
}

/// The convex vertex of the clearing region with the smallest left turn
/// (above 0): the vertex nearest to straight.
fn sharpest(r: &KernelRegion) -> (Point2, f64) {
    let c = r.planar().unwrap().center();
    let mut best = (f64::INFINITY, p(0.0, 0.0));
    for l in c.loops() {
        let pts = l.points();
        let n = pts.len();
        for k in 0..n {
            let (a, v, b) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
            let s = ((v.x - a.x) * (b.y - v.y) - (v.y - a.y) * (b.x - v.x)) / ((v.x - a.x).hypot(v.y - a.y) * (b.x - v.x).hypot(b.y - v.y));
            if s > 0.0 && s < best.0 && v.x > 0.0 - 1e-9 && v.y > 0.0 {
                best = (s, v);
            }
        }
    }
    (best.1, best.0)
}

#[test]
fn load_limit_refuses_by_name() {
    for (i, (step, tol)) in [(0.0, TOL), (-1.0, TOL), (f64::NAN, TOL), (f64::INFINITY, TOL), (STEP, 0.0), (STEP, f64::NAN)].into_iter().enumerate() {
        let e = LimitInput::new(step, tol).unwrap_err();
        assert_eq!((e.stage(), e.reason()), (Stage::Recipe, BAD_LIMIT_INPUT), "bad input {i}");
    }
    let r = square();
    let air = Stock(|_: Point2| false);
    let cut = line((-10.0, 0.0), (10.0, 0.0));
    // The step is at most the tool diameter.
    assert!(check(&r, &air, 2.0 * R, vec![], &cut).is_ok());
    let e = check(&r, &air, 2.0 * R + 0.01, vec![], &cut).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Recipe, BAD_LIMIT_INPUT));
    // The tolerance (the growth of a load place) is at most the tool radius,
    // refused before any read (a bad cut point is not read).
    let tol = |t: f64, cuts: &[Vec<Point2>]| load_limit(&r, &air, &LimitInput::new(STEP, t).unwrap().with_corners(&[sq_corner()]), cuts);
    assert!(tol(R, &cut).is_ok(), "a tolerance of the tool radius");
    for t in [R + 1e-9, 1e6] {
        let e = tol(t, &[vec![p(f64::NAN, 0.0)]]).unwrap_err();
        assert_eq!((e.refusal().stage(), e.reason()), (Stage::Recipe, BAD_LIMIT_INPUT), "tol {t}");
        assert!(e.text().contains(&format!("tol {t} mm")) && e.text().contains(&format!("tool radius {R} mm")), "{}", e.text());
        clean(&e);
    }
    // A load place only at a sharp convex vertex of the clearing region: a
    // place of the field of this region, not of another region.
    assert!(check(&r, &air, STEP, vec![sq_corner()], &cut).is_ok());
    let t = control2();
    assert!(check(&t, &air, STEP, places(&t, p(0.0, 28.0)), &cut).is_ok(), "the six T corners");
    let e = check(&t, &air, STEP, vec![sq_corner()], &cut).unwrap_err();
    assert_eq!((e.reason(), e.refusal().place()), (LOAD_PLACE_NOT_A_CORNER, Some(sq_corner().vertex())));
    let v = reflex(&t);
    let e = check(&t, &air, STEP, vec![place_at(&square_to(v), p(v.x - 20.0, v.y - 20.0), v)], &cut).unwrap_err();
    assert_eq!(e.reason(), LOAD_PLACE_NOT_A_CORNER, "a concave join at {v:?}");
    // A near-straight vertex: a chord of a flattened circle (control 1, a
    // turn of 0.5 deg), and the least turn of a straight edge.
    for (name, a, most) in [("a chord of an arc", control1(), 1e-2), ("a turn of one geometry unit", bent(), 1e-6)] {
        let (v, turn) = sharpest(&a);
        assert!(turn < most, "{name}: the vertex {v:?} turns by {turn:e}");
        let e = check(&a, &air, STEP, vec![place_at(&square_to(v), p(v.x - 20.0, v.y - 20.0), v)], &cut).unwrap_err();
        assert_eq!((e.reason(), e.refusal().place()), (LOAD_PLACE_NOT_A_CORNER, Some(v)), "{name} at {v:?}");
        clean(&e);
    }
    // Cut points: finite and at most 1e12 in size.
    let e = check(&r, &air, STEP, vec![], &[vec![p(0.0, 0.0), p(f64::INFINITY, 0.0)]]).unwrap_err();
    assert_eq!((e.reason(), e.refusal().place()), (BAD_LIMIT_CUT, None));
    clean(&e);
    let e = check(&r, &air, STEP, vec![], &line((0.0, 0.0), (1e12 + 1e6, 0.0))).unwrap_err();
    assert_eq!(e.reason(), BAD_LIMIT_CUT);
    clean(&e);
    // The work bound: counted before any read.
    let e = check(&r, &air, STEP, vec![], &line((-1e11, 0.0), (1e11, 0.0))).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Load, LIMIT_TOO_LONG));
    // A region that is not planar.
    let chains = chain_region(
        &Selection::new(vec![Chain::open(vec![p(0.0, 0.0), p(10.0, 0.0)]).unwrap()]).unwrap(),
        WorkPlane::setup_xy(0.0).unwrap(),
        ToolShape::disc(1.0, 0.0, true, 10.0).unwrap(),
        Region::empty(),
    )
    .unwrap();
    assert_eq!(check(&chains, &air, STEP, vec![], &cut).unwrap_err().reason(), LOAD_NOT_PLANAR);
}

#[test]
fn load_limit_is_pure() {
    let r = square();
    let band = Stock(|q: Point2| q.y > 2.8);
    let cut = line((-20.0, 0.0), (20.0, 0.0));
    assert_eq!(check(&r, &band, STEP, vec![], &cut), check(&r, &band, STEP, vec![], &cut));
}
