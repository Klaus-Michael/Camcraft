//! #7523: the flat and bull-nose drop against closed forms - a plane
//! (the face law), a ridge (the edge law), a spike (the corner law) -
//! and against the ball's own radial drop on a turned bar.
//!
//! Provenance: elementary geometry of a torus resting on a plane; our
//! own fixtures.

use super::*;
use crate::multiaxis::radial_drop::RadialDrop;

const X: Point3 = Point3 { x: 1.0, y: 0.0, z: 0.0 };
const Z: Point3 = Point3 { x: 0.0, y: 0.0, z: 1.0 };

fn axis_x() -> Axis {
    Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: X }
}

fn cutter(radius: f64, corner: f64) -> ShapedCutter {
    ShapedCutter { radius, corner, shank_radius: radius, flute_len: 20.0 }
}

/// The plane `z = 5 + k·y` over a 200 mm square, as two triangles.
fn sloped_plane(k: f64) -> Vec<Triangle> {
    let p = |x: f64, y: f64| Point3::new(x, y, 5.0 + k * y);
    vec![Triangle::new(p(-100.0, -100.0), p(100.0, -100.0), p(100.0, 100.0)), Triangle::new(p(-100.0, -100.0), p(100.0, 100.0), p(-100.0, 100.0))]
}

fn lift(facets: &[Triangle], cut: &ShapedCutter, tip: Point3) -> Option<f64> {
    let d = ShapedDrop::new(facets, &axis_x(), cut).expect("drop");
    d.lift(tip, Z).expect("a radial pose")
}

/// A torus (flat `R - c`, corner `c`) on a plane of slope `k` rests on
/// it where its normal meets the plane's: the lift is
/// `5 + k(R - c + c sin a) - c(1 - cos a)`, `tan a = k`, to the slope
/// times the tenth of a micron the cutter is read narrower.
#[test]
fn a_flat_and_a_bull_nose_rest_on_a_sloped_plane_where_the_closed_form_says() {
    for (radius, corner) in [(3.0, 0.0), (3.0, 1.0), (3.0, 2.999_999)] {
        for k in [0.0f64, 0.3, 1.0, -2.0] {
            let a = f64::atan(k.abs());
            let want = 5.0 + k.abs() * (radius - corner + corner * a.sin()) - corner * (1.0 - a.cos());
            let got = lift(&sloped_plane(k), &cutter(radius, corner), Point3::new(0.0, 0.0, 0.0)).expect("under the plane");
            assert!((got - want).abs() < 3e-4, "R {radius} c {corner} k {k}: {got} vs {want}");
        }
    }
}

/// A roof whose ridge runs along x at lateral 2.5 and height 5: a flat
/// cutter of radius 3 rests on the ridge with its face (lift 5); a bull
/// nose with a flat of 2 meets it on its corner, `1 - sqrt(1 - 0.5^2)` up.
#[test]
fn a_ridge_meets_the_bull_nose_on_its_corner() {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let roof = vec![
        Triangle::new(p(-50.0, 2.5, 5.0), p(50.0, 2.5, 5.0), p(50.0, -40.0, -40.0)),
        Triangle::new(p(-50.0, 2.5, 5.0), p(50.0, -40.0, -40.0), p(-50.0, -40.0, -40.0)),
        Triangle::new(p(-50.0, 2.5, 5.0), p(50.0, 40.0, -30.0), p(50.0, 2.5, 5.0)),
    ];
    let flat = lift(&roof, &cutter(3.0, 0.0), p(0.0, 0.0, 0.0)).expect("under the roof");
    assert!((flat - 5.0).abs() < 1e-9, "{flat}");
    let bull = lift(&roof, &cutter(3.0, 1.0), p(0.0, 0.0, 0.0)).expect("under the roof");
    let want = 5.0 - (1.0 - (1.0f64 - 0.25).sqrt());
    assert!((bull - want).abs() < 2e-4, "{bull} vs {want}");
}

/// A spike under the corner: the lift is the spike's height less the
/// corner's rise at its lateral distance; past the radius, nothing.
#[test]
fn a_spike_is_read_by_the_corner_and_missed_past_the_radius() {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let spike = |at: f64| vec![Triangle::new(p(0.0, at, 4.0), p(0.0, at + 50.0, -50.0), p(1.0, at + 50.0, -50.0))];
    let got = lift(&spike(2.6), &cutter(3.0, 1.0), p(0.0, 0.0, 0.0)).expect("the spike");
    let want = 4.0 - (1.0 - (1.0f64 - 0.36).sqrt());
    assert!((got - want).abs() < 2e-4, "{got} vs {want}");
    assert!(lift(&spike(3.2), &cutter(3.0, 1.0), p(0.0, 0.0, 0.0)).is_none(), "past the radius nothing is under the cutter");
}

/// A shank wider than the cutter is read at the flute length.
#[test]
fn a_wider_shank_is_read_at_the_flute_length() {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let post = vec![Triangle::new(p(0.0, 3.5, 30.0), p(0.0, 60.0, -50.0), p(1.0, 60.0, -50.0))];
    let cut = ShapedCutter { radius: 3.0, corner: 0.0, shank_radius: 4.0, flute_len: 20.0 };
    let got = lift(&post, &cut, p(0.0, 0.0, 0.0)).expect("the shank meets it");
    assert!((got - 10.0).abs() < 1e-9, "{got}");
}

/// A turned bar: R 10 over stations 0..20, a taper to R 7 over 20..30.
pub(crate) fn turned_bar(n: usize) -> Vec<Triangle> {
    let ring = |r: f64, x: f64, k: usize| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        Point3::new(x, r * a.cos(), r * a.sin())
    };
    let mut t = Vec::new();
    for (x0, r0, x1, r1) in [(0.0, 10.0, 20.0, 10.0), (20.0, 10.0, 30.0, 7.0), (30.0, 7.0, 50.0, 7.0)] {
        for k in 0..n {
            let (a, b, c, d) = (ring(r0, x0, k), ring(r0, x0, k + 1), ring(r1, x1, k + 1), ring(r1, x1, k));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
        }
    }
    t
}

/// With the corner at the radius the cutter is a ball: its lift agrees
/// with the ball's own radial drop, an independent kernel.
#[test]
fn with_the_corner_at_the_radius_the_drop_is_the_balls_radial_drop() {
    let bar = turned_bar(96);
    let ax = axis_x();
    let ball = RadialDrop::new(&bar, &ax, 3.0).expect("ball drop");
    let shaped = ShapedDrop::new(&bar, &ax, &cutter(3.0, 3.0)).expect("drop");
    for s in [5.0, 19.0, 22.0, 25.0, 29.5, 40.0] {
        for a in [0.1, 1.0, 2.5, 4.0] {
            let u = ball.radial(a);
            let c = ball.centre_radius(s, a).expect("over the bar");
            let tip = Point3::new(s, 0.0, 0.0);
            let got = shaped.lift(tip, u).expect("radial").expect("over the bar");
            assert!((got - (c - 3.0)).abs() < 1e-6, "station {s} angle {a}: {got} vs {}", c - 3.0);
        }
    }
}

/// On the taper a flat cutter rests its rim on the high side: its tip
/// stands at the bar's largest radius under its face, where the ball's
/// tip stands lower - the gouge the ball law would leave.
#[test]
fn on_the_taper_the_flat_rests_on_its_high_rim_above_the_balls_tip() {
    let bar = turned_bar(256);
    let ax = axis_x();
    let flat = ShapedDrop::new(&bar, &ax, &cutter(3.0, 0.0)).expect("drop");
    let ball = RadialDrop::new(&bar, &ax, 3.0).expect("ball drop");
    let u = ball.radial(0.0);
    let profile = |x: f64| if x <= 20.0 { 10.0 } else if x <= 30.0 { 10.0 - 0.3 * (x - 20.0) } else { 7.0 };
    let sag = 10.0 * (1.0 - (std::f64::consts::PI / 256.0).cos());
    for s in [24.0, 25.0, 27.0] {
        let got = flat.lift(Point3::new(s, 0.0, 0.0), u).expect("radial").expect("over the bar");
        let want = profile(s - 3.0);
        assert!(got <= want + 1e-9 && got >= want - sag - 1e-9, "station {s}: {got} vs {want}");
        let ball_tip = ball.centre_radius(s, 0.0).expect("over") - 3.0;
        assert!(got > ball_tip + 0.03, "station {s}: the flat stands {got}, the ball's tip {ball_tip}");
    }
}

#[test]
fn a_pose_off_the_radial_is_refused() {
    let d = ShapedDrop::new(&sloped_plane(0.0), &axis_x(), &cutter(3.0, 0.0)).expect("drop");
    let lean = Point3::new(0.5, 0.0, 0.75f64.sqrt());
    let e = d.lift(Point3::new(0.0, 0.0, 0.0), lean).expect_err("a leaning pose");
    assert!(e.to_string().contains("reads a radial pose only"), "{e}");
}

#[test]
fn only_a_flat_or_bull_nose_cutter_is_taken() {
    let mut tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    let cut = ShapedCutter::of("Rotary Parallel", &tool).expect("a flat end mill");
    assert_eq!((cut.radius, cut.corner, cut.name()), (3.0, 0.0, "a flat end mill"));
    tool.kind = ToolKind::BallNose;
    assert!(ShapedCutter::of("Rotary Parallel", &tool).is_err(), "a ball is not this law's");
    let mut bull = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BB-0600-R1").map(|(_, t)| t).expect("catalog");
    assert_eq!(ShapedCutter::of("Rotary Parallel", &bull).expect("a bull nose").name(), "a bull-nose tool");
    bull.corner_r = 3.0;
    assert!(ShapedCutter::of("Rotary Parallel", &bull).is_err(), "a corner at the radius is a ball");
}

/// Grown by `m` the cutter reads a point within `m` of it; eroded by `m`
/// it misses a point less than `m` inside it.
#[test]
fn the_grown_and_eroded_cutter_read_the_offset() {
    let d = ShapedDrop::new(&sloped_plane(0.0), &axis_x(), &cutter(3.0, 1.0)).expect("drop");
    // The plane is at z 5 and the cutter stands over its tip.
    let at = |z: f64| Point3::new(0.0, 0.0, z);
    assert!(d.clear_by(at(5.2), Z, 0.1).expect("offset") && !d.clear_by(at(5.05), Z, 0.1).expect("offset"));
    assert!(d.clear_by(at(4.95), Z, -0.1).expect("offset") && !d.clear_by(at(4.85), Z, -0.1).expect("offset"));
    assert!(d.clear_by(at(9.0), Z, 2.0).is_err(), "no growth past half the reach");
}

/// Slid without turning, the cutter reaches as deep as its deepest
/// stand along the move: a bull nose sliding across a spike at (0, 0, 5)
/// misses it at both ends but passes under it halfway; the swept law
/// reads the depth there - on the flat, and on the corner for a slide
/// 2.5 to the side.
#[test]
fn a_slide_under_a_spike_is_read_at_its_deepest_stand() {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let spike = vec![Triangle::new(p(0.0, 0.0, 5.0), p(0.0, -0.01, -40.0), p(0.0, 0.01, -40.0))];
    let d = ShapedDrop::new(&spike, &axis_x(), &cutter(3.0, 1.0)).expect("drop");
    // From y = -4 to y = +4 at height 4.5, the spike 0.5 over the tip.
    let (a, b) = (p(0.0, -4.0, 4.5), p(0.0, 4.0, 4.5));
    assert!(d.lift(a, Z).expect("radial").is_none() && d.lift(b, Z).expect("radial").is_none(), "the ends miss the spike");
    // Halfway the spike stands over the flat: 0.5 inside the cutter.
    assert!(!d.swept_clear(a, b, Z, 0.49).expect("radial"));
    assert!(d.swept_clear(a, b, Z, 0.51).expect("radial"));
    // Passing 2.5 to the side, it meets only the corner: the spike stands
    // 0.5 out and 0.5 down from the centre of the corner of radius 1.
    let rim = 1.0 - 0.5f64.hypot(0.5);
    let (a, b) = (p(-4.0, -2.5, 4.5), p(4.0, -2.5, 4.5));
    assert!(!d.swept_clear(a, b, Z, rim - 2e-4).expect("radial") && d.swept_clear(a, b, Z, rim + 2e-4).expect("radial"));
}

/// Past an end only when the whole cutter is, for both tips.
#[test]
fn a_cutter_is_past_an_end_only_when_all_of_it_is() {
    let d = ShapedDrop::new(&turned_bar(16), &axis_x(), &cutter(3.0, 0.0)).expect("drop");
    let at = |x: f64| Point3::new(x, 1.0, 2.0);
    assert!(d.past_an_end(at(53.0), at(54.0)) && d.past_an_end(at(-3.0), at(-4.0)));
    assert!(!d.past_an_end(at(52.99), at(54.0)) && !d.past_an_end(at(-4.0), at(54.0)), "a rim over the bar, or a move across it");
}

/// A point near the cutter's side, 30 degrees round from the tip, is in
/// the azimuths the cull keeps: the seat and the swept law read it.
#[test]
fn a_point_at_the_edge_of_the_cutters_azimuths_is_read() {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let spur = vec![Triangle::new(p(0.0, 2.9, 5.5), p(0.0, 40.0, 6.0), p(0.1, 40.0, 6.0))];
    let d = ShapedDrop::new(&spur, &axis_x(), &cutter(3.0, 0.0)).expect("drop");
    let got = d.lift_over(p(0.0, 0.0, 5.0), Z, -0.01).expect("radial").expect("the spur is in the cutter");
    assert!((got - 0.5).abs() < 2e-3, "{got}");
    assert!(!d.swept_clear(p(0.0, 0.0, 5.0), p(0.5, 0.0, 5.0), Z, 0.05).expect("radial"));
}
