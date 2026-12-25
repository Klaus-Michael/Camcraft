//! The end link's swept-ball proof and its jump law (#6464), read on
//! their own: a chain that rides the end ground clear is proved; a
//! chain whose chord cuts the corner through the part, or whose
//! station sits inside the ball radius, is refused with the spot
//! named; a chain that climbs a wall is refused, a slope is not. A
//! mutation that lets either pass every chain turns these red. And
//! the whole link read (`end_ramp`): a face square to the tangent of
//! the ball's travel, at its equator, sends the link to the hop by
//! the contact guard alone, and a flank too steep to ride sends it to
//! the hop by the jump law alone.
//!
//! Provenance: our own fixture (a faceted cylinder about world Z).

use super::*;
use crate::multiaxis::radial_drop::RadialDrop;
use crate::multiaxis::rotary_flow_pass::boxes_of;
use crate::multiaxis::rotary_flow_unwrap::{basis, unwrap};
use crate::multiaxis::rotary_guided_twist::{Twist, read_guide};

const TAU: f64 = std::f64::consts::TAU;

/// A cylinder of radius 10 about world Z, stations 0 to 40.
fn cylinder() -> Vec<Triangle> {
    let n = 256;
    let at = |i: usize, z: f64| {
        let th = TAU * (i % n) as f64 / n as f64;
        Point3::new(10.0 * th.cos(), 10.0 * th.sin(), z)
    };
    (0..n)
        .flat_map(|i| {
            let (a, b, c, d) = (at(i, 0.0), at(i + 1, 0.0), at(i + 1, 40.0), at(i, 40.0));
            [Triangle::new(a, b, c), Triangle::new(a, c, d)]
        })
        .collect()
}

fn z_axis() -> Axis {
    Axis { origin: Point3::ZERO, dir: Point3::new(0.0, 0.0, 1.0) }
}

/// Ball centres at `rho` and station 20, from azimuth 0 to `sweep` in
/// `n` chords.
fn chain(rho: f64, sweep: f64, n: usize) -> Vec<Point3> {
    (0..=n)
        .map(|j| {
            let th = sweep * j as f64 / n as f64;
            Point3::new(rho * th.cos(), rho * th.sin(), 20.0)
        })
        .collect()
}

fn prove(c: &[Point3]) -> Result<(), String> {
    let (ax, facets) = (z_axis(), cylinder());
    let b = basis(&ax).expect("the basis");
    prove_link(&ax, &b, (&facets, &boxes_of(&facets)), 2.0, c)
}

#[test]
fn a_link_that_rides_the_end_ground_clear_is_proved() {
    // Ball r 2 at centre radius 12.01: a fine chain keeps the ball off.
    prove(&chain(12.01, 0.2, 64)).expect("the clear chain is proved");
}

#[test]
fn a_link_chord_that_cuts_the_corner_is_refused_at_its_spot() {
    // Two stations a quarter turn apart: the chord dips to 12.01 cos 45
    // = 8.5, through the cylinder.
    let e = prove(&chain(12.01, TAU / 4.0, 1)).expect_err("the corner cut is refused");
    assert!(e.contains("its swept ball comes 0.0000 mm from the part"), "{e}");
    assert!(e.contains("at axial station 20.000 mm"), "{e}");
}

#[test]
fn a_link_that_sinks_inside_the_ball_radius_is_refused() {
    // The ball centre 1.9 off the cylinder, under its 2 mm radius.
    let e = prove(&chain(11.9, 0.2, 64)).expect_err("the sunk chain is refused");
    assert!(e.contains("inside the 2.000 mm ball radius"), "{e}");
}

/// Centres at station 20 and azimuth 0..0.2, their radius `rho(j / n)`.
fn climb(rho: impl Fn(f64) -> f64, n: usize) -> Vec<Point3> {
    (0..=n)
        .map(|j| {
            let f = j as f64 / n as f64;
            let th = 0.2 * f;
            Point3::new(rho(f) * th.cos(), rho(f) * th.sin(), 20.0)
        })
        .collect()
}

fn wall(c: &[Point3]) -> Result<(), String> {
    let ax = z_axis();
    refuse_wall(&ax, &basis(&ax).expect("the basis"), 2.0, c)
}

#[test]
fn a_link_that_climbs_a_wall_is_refused_and_a_slope_is_not() {
    // 2.4 mm up over 0.4 mm of azimuth at radius 12: a wall.
    let e = wall(&climb(|f| 12.0 + 2.4 * f.clamp(0.4, 0.6) / 0.2 - 4.8, 50)).expect_err("the wall");
    assert!(e.contains("within half a ball radius of travel"), "{e}");
    assert!(e.contains("more than the 2.000 mm ball radius - a wall"), "{e}");
    // The same rise spread over the whole link (2.4 mm of azimuth): a slope.
    wall(&climb(|f| 12.0 + 2.4 * f, 50)).expect("the slope");
}

/// A box lug: azimuth `th`, 0.3 mm either side across the radial,
/// radius 9.5 to 13, stations `z0` to `z1`.
fn lug(th: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let (u, t) = (Point3::new(th.cos(), th.sin(), 0.0), Point3::new(-th.sin(), th.cos(), 0.0));
    let q = |rho: f64, w: f64, z: f64| Point3::new(u.x * rho + t.x * w, u.y * rho + t.y * w, z);
    let c = [q(9.5, -0.3, z0), q(13.0, -0.3, z0), q(13.0, 0.3, z0), q(9.5, 0.3, z0)];
    let d = [q(9.5, -0.3, z1), q(13.0, -0.3, z1), q(13.0, 0.3, z1), q(9.5, 0.3, z1)];
    let mut f = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        f.push(Triangle::new(c[i], d[i], d[j]));
        f.push(Triangle::new(c[i], d[j], c[j]));
    }
    f.extend([Triangle::new(c[0], c[2], c[1]), Triangle::new(c[0], c[3], c[2])]);
    f.extend([Triangle::new(d[0], d[1], d[2]), Triangle::new(d[0], d[2], d[3])]);
    f
}

/// The in-cut link at station 20 from azimuth 0 to 0.2 (a 2.4 mm
/// stepover at the ball-centre radius 12), over `facets`, by the whole
/// link read: the push-out, the contact guard, the walk, the jump law
/// and the proof.
fn link_over(facets: &[Triangle]) -> Result<PassOut, String> {
    link_to(facets, 0.2)
}

/// [`link_over`] from azimuth 0 to `to`.
fn link_to(facets: &[Triangle], to: f64) -> Result<PassOut, String> {
    let (ax, r) = (z_axis(), 2.0);
    let b = basis(&ax).expect("the basis");
    let drop = RadialDrop::new(facets, &ax, r).expect("the drop");
    let pts: Vec<Point3> = (0..=40).map(|i| Point3::new(12.0, 0.0, i as f64)).collect();
    let guide = read_guide(1, &unwrap(&ax, &b, &pts), &pts, 1e-6, 2.0 * r).expect("the guide");
    let twist = Twist::build(vec![guide], 2.0 * r, 12.01, 2f64.to_radians()).expect("the twist");
    let grid: Vec<f64> = (0..=40).map(f64::from).collect();
    let field = Field::new(&ax, &b, facets, &drop, &twist, r, 0.01, grid);
    let boxes = boxes_of(facets);
    let sense = SenseCtx::new(&ax, &b, facets, &boxes, r, (1.0, 0.0), 1.0);
    let lp = Loop {
        field: &field,
        model: (facets, &boxes),
        sense: &sense,
        links: RotaryGuidedLinks::Spiral,
        climb: true,
        hop: 16.0,
        lead: (RotaryLead::None, Body::ball(r)),
        tol: 0.01,
        band: &Band::NONE,
        keep: None,
        air: None,
    };
    let end = |off: f64| field.ball(20.0, twist.phi(20.0) + off).expect("a station").expect("solid");
    end_ramp(&lp, (end(0.0), 0.0), (end(to), to), 2)
}

#[test]
fn a_face_at_the_balls_equator_sends_the_link_to_the_hop() {
    // Without the lug the link rides the bar.
    let bar = cylinder();
    link_over(&bar).expect("the bare link stays in the cut");
    // A lug midway across, its face square to the axis 2.015 mm along
    // it from the link's station: past the push-out's 2.01 mm (ball
    // radius plus the chord margin), so no station moves and every
    // chord clears the ball - but inside the touch band's 2.02 mm, at
    // the ball's equator. Only the contact guard reads it.
    let mut lugged = bar;
    lugged.extend(lug(0.1, 22.015, 25.0));
    let e = match link_over(&lugged) {
        Ok(out) => panic!("the link past the lug stayed in the cut: {} stations", out.centers.len()),
        Err(e) => e,
    };
    assert!(e.contains("the link touches the part at or above the ball's equator at axial station 20.000 mm"), "{e}");
}

/// A pad prism over stations 10 to 30 whose section rises from radius
/// 9.5 at azimuth 0.2 to radius 14 at azimuth 0.3 (a flank about 75
/// degrees steep: below the ball's equator, steeper than the jump law
/// lets a link ride) and runs flat at radius 14 to azimuth 0.8.
fn ramp_pad() -> Vec<Triangle> {
    let q = |rho: f64, th: f64, z: f64| Point3::new(rho * th.cos(), rho * th.sin(), z);
    let sec = [(9.5, 0.2), (14.0, 0.3), (14.0, 0.8), (9.5, 0.8)];
    let c: Vec<Point3> = sec.iter().map(|&(rho, th)| q(rho, th, 10.0)).collect();
    let d: Vec<Point3> = sec.iter().map(|&(rho, th)| q(rho, th, 30.0)).collect();
    let mut f = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        f.push(Triangle::new(c[i], d[i], d[j]));
        f.push(Triangle::new(c[i], d[j], c[j]));
    }
    f.extend([Triangle::new(c[0], c[2], c[1]), Triangle::new(c[0], c[3], c[2])]);
    f.extend([Triangle::new(d[0], d[1], d[2]), Triangle::new(d[0], d[2], d[3])]);
    f
}

#[test]
fn a_link_that_rides_up_a_steep_flank_is_refused_as_a_wall() {
    // Up the pad's flank the ball centre climbs about 4.5 mm over
    // about 1.2 mm of travel: every station is pushed out, below the
    // equator and proved, so only the jump law, read on the link's own
    // travel, refuses it.
    let mut padded = cylinder();
    padded.extend(ramp_pad());
    let e = match link_to(&padded, 0.5) {
        Ok(out) => panic!("the link up the flank stayed in the cut: {} stations", out.centers.len()),
        Err(e) => e,
    };
    assert!(e.contains("within half a ball radius of travel"), "{e}");
    assert!(e.contains("more than the 2.000 mm ball radius - a wall"), "{e}");
}
