//! #4895 step a3, law `boundary_field`: the boundary field stage
//! (`docs/design/path-kernel-k0-rev3.md` 4.1). On the controls 1, 2 and 4,
//! R(phi) on 3600 rays equals the exact ray distance within 0.001; control 1
//! gives a constant field; control 2 gives zero uncovered area outside its
//! six convex corner places; control 4 gives the cap 20 on the rays that
//! meet no wall within 20. The exact ray distance is computed here, on its
//! own: from the circles of controls 1 and 4, and for control 2 from the
//! edges of its clearing region with the six R2 rounds as true circles
//! (`docs/decisions/4895-a3-boundary-field.md`: the rounds are exact, the
//! region is the stage's input). The places come from the corner slivers
//! only; FIELD_JUMP fires above the step.
//!
//! The controls: tool D8, leave 0.2, so the clearing region is the pocket
//! less 4.2; the helix D6 (r0 = 3); the step 1.6.

use super::common::{square_region, tool};
use camcraft_pathkernel::boundary::{BAD_FIELD_INPUT, BoundaryField, FIELD_JUMP, FIELD_TOO_SMALL, FieldInput, Hit, SPIRAL_NOT_STAR, boundary_field};
use camcraft_pathkernel::entry::{EntryChoice, EntryKind, MaterialChoice, SEED_OUTSIDE, Seed, seed};
use camcraft_geometry::geo2d::ARC_TOL;
use camcraft_pathkernel::{Bounds, KernelRegion, MaterialSide, Point2, Region, Selection, Stage, WorkPlane, region};
use std::f64::consts::PI;

/// The law tolerance of 4.1, also the tolerance input of the stage.
pub(super) const TOL: f64 = 0.001;
pub(super) const RAYS: usize = 3600;
pub(super) const STEP: f64 = 1.6;
pub(super) const S4: (f64, f64) = (29.1395, -11.8237);

pub(super) fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

pub(super) fn poly(xy: &[(f64, f64)]) -> Vec<Point2> {
    xy.iter().map(|&(x, y)| p(x, y)).collect()
}

pub(super) fn circle(c: Point2, r: f64) -> Vec<Point2> {
    (0..720).map(|i| f64::from(i) * PI / 360.0).map(|a| p(c.x + r * a.cos(), c.y + r * a.sin())).collect()
}

pub(super) fn pocket(outer: Vec<Point2>, holes: Vec<Vec<Point2>>) -> KernelRegion {
    let bounds = Bounds::new(Some(square_region(-60.0, -60.0, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
    let sel = Selection::face(outer, holes).unwrap();
    region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(4.0, false), 0.2).unwrap()
}

pub(super) fn control1() -> KernelRegion {
    pocket(circle(p(0.0, 0.0), 25.0), vec![])
}

pub(super) fn control2() -> KernelRegion {
    pocket(poly(&[(-15.0, -50.0), (15.0, -50.0), (15.0, 20.0), (50.0, 20.0), (50.0, 50.0), (-50.0, 50.0), (-50.0, 20.0), (-15.0, 20.0)]), vec![])
}

pub(super) fn control4() -> KernelRegion {
    pocket(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 5.0), 15.0)])
}

/// The picked S with a helix of radius `r0`.
pub(super) fn pick(r: &KernelRegion, at: Point2, r0: f64) -> Seed {
    let e = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(r0)).unwrap());
    seed(r, &e.with_pick(at).unwrap()).unwrap()
}

pub(super) fn input(cap: Option<f64>, round: f64, step: f64) -> FieldInput {
    FieldInput::new(cap, round, RAYS, step, TOL).unwrap()
}

pub(super) fn field_of(r: &KernelRegion, s: &Seed, cap: Option<f64>, round: f64, step: f64) -> BoundaryField {
    let v = boundary_field(r, s, &input(cap, round, step)).unwrap();
    assert!(v.postable(), "the field is a done verdict");
    v.out().unwrap().clone()
}

fn field(r: &KernelRegion, at: Point2, cap: Option<f64>, round: f64) -> BoundaryField {
    field_of(r, &pick(r, at, 3.0), cap, round, STEP)
}

fn dir(phi: f64) -> Point2 {
    p(phi.cos(), phi.sin())
}

/// The roots `t > 0` of the ray `at + t u` on the circle `c`, `rad`, nearest first.
fn on_circle(at: Point2, u: Point2, c: Point2, rad: f64) -> Vec<f64> {
    let (qx, qy) = (at.x - c.x, at.y - c.y);
    let b = u.x * qx + u.y * qy;
    let disc = b * b - (qx * qx + qy * qy - rad * rad);
    if disc < 0.0 {
        return vec![];
    }
    [-b - disc.sqrt(), -b + disc.sqrt()].into_iter().filter(|&t| t > 0.0).collect()
}

/// The first hit of the ray on the edges of `r`.
fn on_edges(r: &Region, at: Point2, u: Point2) -> f64 {
    let mut best = f64::INFINITY;
    for l in r.loops() {
        let pts = l.points();
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let den = u.x * dy - u.y * dx;
            if den.abs() < 1e-15 {
                continue;
            }
            let (qx, qy) = (a.x - at.x, a.y - at.y);
            let (t, w) = ((qx * dy - qy * dx) / den, (qx * u.y - qy * u.x) / den);
            if t > 0.0 && (-1e-12..=1.0 + 1e-12).contains(&w) {
                best = best.min(t);
            }
        }
    }
    best
}

/// The six convex corners of the T clearing region and the centres of their R2 rounds.
const T_CORNERS: [((f64, f64), (f64, f64)); 6] = [
    ((45.8, 45.8), (43.8, 43.8)),
    ((-45.8, 45.8), (-43.8, 43.8)),
    ((45.8, 24.2), (43.8, 26.2)),
    ((-45.8, 24.2), (-43.8, 26.2)),
    ((10.8, -45.8), (8.8, -43.8)),
    ((-10.8, -45.8), (-8.8, -43.8)),
];

/// The exact ray distance of control 2: the edges of the clearing region,
/// and the far hit on the R2 round where the edge hit is within 2 of a corner.
fn exact_2(clearing: &Region, at: Point2, u: Point2) -> f64 {
    let t = on_edges(clearing, at, u);
    let h = p(at.x + t * u.x, at.y + t * u.y);
    for ((vx, vy), (cx, cy)) in T_CORNERS {
        if (h.x - vx).hypot(h.y - vy) <= 2.0 + 1e-9 {
            return on_circle(at, u, p(cx, cy), 2.0).last().copied().unwrap_or(t);
        }
    }
    t
}

/// The area between a vertex and its round: the kite (two right triangles)
/// less the sector between the two tangent points.
fn sliver_of(v: Point2, c: Point2, t: [Point2; 2]) -> f64 {
    let rho = (t[0].x - c.x).hypot(t[0].y - c.y);
    let kite: f64 = t.iter().map(|q| 0.5 * rho * (q.x - v.x).hypot(q.y - v.y)).sum();
    let (a, b) = ((t[0].x - c.x, t[0].y - c.y), (t[1].x - c.x, t[1].y - c.y));
    let sweep = ((a.0 * b.0 + a.1 * b.1) / (rho * rho)).clamp(-1.0, 1.0).acos();
    kite - 0.5 * rho * rho * sweep
}

/// The exact ray distance of control 4 and whether the pin is hit first.
fn exact_4(at: Point2, u: Point2) -> (f64, bool) {
    let outer = on_circle(at, u, p(0.0, 0.0), 45.8).last().copied().unwrap_or(f64::INFINITY);
    let pin = on_circle(at, u, p(0.0, 5.0), 19.2).first().copied().unwrap_or(f64::INFINITY);
    (outer.min(pin), pin < outer)
}

/// Each point `S + R u` is inside the clearing region within the tolerance.
fn ends_inside(f: &BoundaryField, r: &KernelRegion) {
    let clearing = r.planar().unwrap().center();
    for ray in f.rays() {
        let back = ray.r() - TOL;
        let q = p(f.at().x + back * ray.phi().cos(), f.at().y + back * ray.phi().sin());
        assert!(clearing.contains(q), "S + R u outside the clearing region at phi {}", ray.phi());
    }
}

#[test]
fn boundary_field_control_1_is_constant_and_exact() {
    let r = control1();
    for round in [0.0, 2.0] {
        let f = field(&r, p(0.0, 0.0), None, round);
        assert_eq!(f.rays().len(), RAYS);
        for (k, ray) in f.rays().iter().enumerate() {
            assert!((ray.phi() - 2.0 * PI * k as f64 / RAYS as f64).abs() < 1e-12, "ray {k}: from +X, counter-clockwise");
            assert!((ray.r() - 20.8).abs() <= TOL, "round {round} ray {k}: R {} for 20.8", ray.r());
            assert_eq!(ray.hit(), Hit::Wall);
        }
        let (lo, hi) = f.rays().iter().fold((f64::MAX, f64::MIN), |(lo, hi), r| (lo.min(r.r()), hi.max(r.r())));
        assert!(hi - lo <= TOL, "round {round}: a constant field, spread {}", hi - lo);
        assert!(f.places().is_empty(), "round {round}: a circle has no convex corner place (6.1)");
        assert!(f.gaps().is_empty() && f.jump().is_none() && f.strategy_result().is_none(), "round {round}: {:?}", f.gaps());
        ends_inside(&f, &r);
    }
}

#[test]
fn boundary_field_control_2_exact_rounded_field_with_six_corner_places() {
    let r = control2();
    let at = p(0.0, 28.0);
    let f = field(&r, at, None, 2.0);
    let clearing = r.planar().unwrap().center();
    for ray in f.rays() {
        let want = exact_2(clearing, at, dir(ray.phi()));
        assert!((ray.r() - want).abs() <= TOL, "phi {}: R {} for the exact {want}", ray.phi(), ray.r());
        assert_eq!(ray.hit(), Hit::Wall);
    }
    assert_eq!(f.places().len(), 6, "six convex corner places (5.3)");
    for ((vx, vy), (cx, cy)) in T_CORNERS {
        let c = f.places().iter().find(|c| (c.vertex().x - vx).hypot(c.vertex().y - vy) <= TOL).unwrap_or_else(|| panic!("no place at X{vx} Y{vy}"));
        assert!((c.centre().x - cx).hypot(c.centre().y - cy) <= TOL, "the R2 round at X{vx} Y{vy}: centre {:?}", c.centre());
        // The place reaches one tool radius (4) beyond the vertex, away from S.
        let d = (vx - at.x).hypot(vy - at.y);
        let beyond = |k: f64| p(vx + k * (vx - at.x) / d, vy + k * (vy - at.y) / d);
        assert!(c.place().contains(beyond(3.99)) && !c.place().contains(beyond(4.01)), "the place at X{vx} Y{vy}");
    }
    // The slivers of the exact rounds: the kite vertex-tangent-centre-tangent
    // less the sector, 6 x 2^2 x (1 - pi/4) = 5.15 (6.2). The polygon of a
    // sliver adds at most the flattening of its arc (geo2d ARC_TOL).
    let round: f64 = f.places().iter().map(|c| sliver_of(c.vertex(), c.centre(), c.tangents())).sum();
    let exact = 6.0 * 4.0 * (1.0 - PI / 4.0);
    assert!((round - exact).abs() <= 1e-6, "the corner slivers {round} mm2 for {exact} (6.2)");
    let polygon: f64 = f.places().iter().map(|c| c.sliver().area()).sum();
    assert!(polygon >= exact - 1e-6 && polygon <= exact + 6.0 * ARC_TOL * PI, "the sliver polygons {polygon} mm2 for {exact}");
    assert!(f.gaps().is_empty(), "zero uncovered area outside the places: {:?}", f.gaps());
    assert!(f.strategy_result().is_none() && f.jump().is_none());
    ends_inside(&f, &r);
}

#[test]
fn boundary_field_control_4_caps_at_20_and_names_the_island() {
    let r = control4();
    let at = p(S4.0, S4.1);
    for round in [0.0, 2.0] {
        let f = field(&r, at, Some(20.0), round);
        let mut capped = 0;
        for ray in f.rays() {
            let (t, pin) = exact_4(at, dir(ray.phi()));
            assert!((ray.r() - t.min(20.0)).abs() <= TOL, "phi {}: R {} for {}", ray.phi(), ray.r(), t.min(20.0));
            if t > 20.0 + TOL {
                capped += 1;
                assert_eq!((ray.hit(), ray.r()), (Hit::Cap, 20.0), "phi {}: the cap", ray.phi());
            } else if t < 20.0 - TOL {
                assert_eq!(ray.hit(), if pin { Hit::Island } else { Hit::Wall }, "phi {}", ray.phi());
            }
        }
        assert!(capped > 0 && f.rays().iter().any(|r| r.hit() == Hit::Island));
        assert!(f.places().is_empty(), "round {round}: two circles have no convex corner place (6.4)");
        assert_eq!(f.strategy_result(), Some(SPIRAL_NOT_STAR), "a confined spiral does not cover the region");
        assert!(f.jump().is_none(), "the capped field is continuous");
        ends_inside(&f, &r);
    }
}

#[test]
fn boundary_field_is_pure() {
    let (r, at) = (control2(), p(0.0, 28.0));
    assert_eq!(field(&r, at, None, 2.0), field(&r, at, None, 2.0));
}

#[test]
fn boundary_field_a_jump_above_the_step_is_named_for_the_strategy() {
    // A square island off S: the rays that pass its corner jump from the
    // island to the outer wall, by far more than the step 1.6.
    let r = pocket(poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]), vec![poly(&[(15.0, -5.0), (25.0, -5.0), (25.0, 5.0), (15.0, 5.0)])]);
    let s = pick(&r, p(-20.0, 0.0), 3.0);
    let f = field_of(&r, &s, None, 0.0, STEP);
    let jump = f.jump().expect("a jump");
    assert!(jump.by > STEP, "{jump:?}");
    assert_eq!(f.strategy_result(), Some(FIELD_JUMP));
    let wide = field_of(&r, &s, None, 0.0, 100.0);
    assert!(wide.jump().is_none(), "no jump above a step of 100");
    assert_eq!(wide.strategy_result(), Some(SPIRAL_NOT_STAR), "the shadow of the island stays uncovered");
}

#[test]
fn boundary_field_a_narrow_spur_is_never_a_corner_place() {
    // A slot 11 wide: its clearing (2.6 wide) is narrower than twice the
    // corner round, so the round cuts it off. It is not a corner sliver:
    // no place, the rays stop at its mouth, it stays uncovered and the
    // strategy result names it.
    let r = pocket(poly(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (5.5, 30.0), (5.5, 40.0), (-5.5, 40.0), (-5.5, 30.0), (-30.0, 30.0)]), vec![]);
    let f = field(&r, p(0.0, 0.0), None, 2.0);
    let corners: Vec<Point2> = f.places().iter().map(|c| c.vertex()).collect();
    assert_eq!(corners.len(), 4, "the four square corners only: {corners:?}");
    assert!(corners.iter().all(|v| v.x.abs() > 25.0 && v.y.abs() > 25.0), "{corners:?}");
    assert!(f.rays()[RAYS / 4].r() < 30.0, "the ray up stops at the mouth of the slot: {}", f.rays()[RAYS / 4].r());
    let slot: f64 = f.gaps().iter().filter(|g| g.at().y > 27.0).map(|g| g.area_mm2()).sum();
    assert!(slot > 2.6 * 5.0, "the cut-off slot is uncovered: {slot} mm2");
    assert_eq!(f.strategy_result(), Some(SPIRAL_NOT_STAR));
}

#[test]
fn boundary_field_refuses_by_name() {
    let r = control1();
    let s = pick(&r, p(0.0, 0.0), 3.0);
    let small = boundary_field(&r, &s, &input(Some(2.5), 0.0, STEP)).unwrap_err();
    assert_eq!((small.stage(), small.reason()), (Stage::Boundary, FIELD_TOO_SMALL), "a cap of 2.5 is inside the flat circle r0 = 3");
    let far = pick(&control4(), p(S4.0, S4.1), 3.0);
    let out = boundary_field(&r, &far, &input(None, 0.0, STEP)).unwrap_err();
    assert_eq!((out.stage(), out.reason()), (Stage::Boundary, SEED_OUTSIDE));
    // S in a corner that the round R2 cuts off (a helix r0 = 0.1 fits there).
    let t = control2();
    let corner = pick(&t, p(45.6, 45.6), 0.1);
    let cut = boundary_field(&t, &corner, &input(None, 2.0, STEP)).unwrap_err();
    assert_eq!((cut.stage(), cut.reason()), (Stage::Boundary, SEED_OUTSIDE));
    let bad = [
        FieldInput::new(None, 0.0, 2, STEP, TOL),
        FieldInput::new(None, 0.0, 36_001, STEP, TOL),
        FieldInput::new(None, 0.0, RAYS, 0.0, TOL),
        FieldInput::new(None, 0.0, RAYS, f64::INFINITY, TOL),
        FieldInput::new(None, 0.0, RAYS, STEP, 0.0),
        FieldInput::new(None, 0.0, RAYS, STEP, f64::NAN),
        FieldInput::new(None, -1.0, RAYS, STEP, TOL),
        FieldInput::new(None, f64::NAN, RAYS, STEP, TOL),
        FieldInput::new(Some(0.0), 0.0, RAYS, STEP, TOL),
        FieldInput::new(Some(f64::NAN), 0.0, RAYS, STEP, TOL),
    ];
    for (i, b) in bad.iter().enumerate() {
        let e = b.as_ref().unwrap_err();
        assert_eq!((e.stage(), e.reason()), (Stage::Boundary, BAD_FIELD_INPUT), "bad input {i}");
    }
}
