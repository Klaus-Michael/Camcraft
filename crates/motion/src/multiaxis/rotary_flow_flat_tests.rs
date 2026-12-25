//! The flat-face pose law's own pins (#7344): which faces freeze, the
//! law's continuity, and the stock a frozen chord leaves on its flat -
//! read off the emitter's own tips and poses, without the guard.

use super::*;
use crate::cl::MoveKind;
use crate::multiaxis::rotary_flow_emit::Emitter;
use crate::multiaxis::rotary_flow_frame::{station_radial, tool_axis};
use crate::multiaxis::rotary_flow_unwrap::basis;

const R_END: f64 = 19.0;
const C: f64 = 12.2;
const Y0: f64 = 0.3;
const R: f64 = 3.175;
const TOL: f64 = 0.01;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn ax() -> Axis {
    Axis { origin: Point3::ZERO, dir: p3(0.0, 0.0, 1.0) }
}

/// A closed section about world Z, walled from z 0 to 30.
fn wall(s: &[(f64, f64)]) -> Vec<Triangle> {
    let mut t = Vec::new();
    for k in 0..s.len() {
        let (a, b) = (s[k], s[(k + 1) % s.len()]);
        t.push(Triangle::new(p3(a.0, a.1, 0.0), p3(b.0, b.1, 0.0), p3(b.0, b.1, 30.0)));
        t.push(Triangle::new(p3(a.0, a.1, 0.0), p3(b.0, b.1, 30.0), p3(a.0, a.1, 30.0)));
    }
    t
}

/// The #7169 oval's shape: two half-cylinders of radius 19 on centres
/// +-12.2 on X, joined by the flats y = 0.3 +- 19.
fn stadium() -> Vec<Triangle> {
    let pi = std::f64::consts::PI;
    let arc = |cx: f64, t0: f64, k: usize| {
        let t = t0 + pi * k as f64 / 48.0;
        (cx + R_END * t.cos(), Y0 + R_END * t.sin())
    };
    let mut s: Vec<(f64, f64)> = (0..=48).map(|k| arc(C, -0.5 * pi, k)).collect();
    s.extend((0..=48).map(|k| arc(-C, 0.5 * pi, k)));
    wall(&s)
}

fn polygon(n: usize, rad: f64) -> Vec<Triangle> {
    let s: Vec<(f64, f64)> = (0..n)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / n as f64;
            (rad * t.cos(), rad * t.sin())
        })
        .collect();
    wall(&s)
}

fn law_of(facets: &[Triangle]) -> Option<FlatLaw> {
    let b = basis(&ax()).unwrap();
    FlatLaw::of(facets, &ax(), &b, R, TOL, &AxisControl::default())
}

fn framed(facets: &[Triangle]) -> Basis {
    let mut b = basis(&ax()).unwrap();
    b.flats = FlatLaw::of(facets, &ax(), &b, R, TOL, &AxisControl::default());
    b
}

#[test]
fn the_stadium_freezes_its_two_flats_on_their_own_normals() {
    let law = law_of(&stadium()).expect("the stadium has flats");
    assert_eq!(law.flats.len(), 2, "{law:?}");
    let b = framed(&stadium());
    for (y, n) in [(Y0 + R_END + R + TOL, 1.0), (Y0 - R_END - R - TOL, -1.0)] {
        for x in [-C, -3.0, 0.0, 7.5, C] {
            let p = tool_axis(&ax(), &b, p3(x, y, 12.0)).unwrap();
            assert_eq!(p, law.pose(&ax(), &b, p3(-C, y, 15.0)).unwrap(), "x {x}");
            assert!(p[0].abs() < 1e-12 && p[2].abs() < 1e-12 && (p[1] - n).abs() < 1e-12, "{p:?}");
        }
    }
}

/// The stadium with one more vertex at the middle of its bottom flat,
/// 0.1 um proud, as a real mesh's noise does. That flat faces -Y, and
/// -Y is -e1 of this frame: its two halves' normals read azimuth +PI
/// and -PI, the two ends of the azimuth order.
fn stadium_on_the_seam() -> Vec<Triangle> {
    let pi = std::f64::consts::PI;
    let arc = |cx: f64, t0: f64, k: usize| {
        let t = t0 + pi * k as f64 / 48.0;
        (cx + R_END * t.cos(), Y0 + R_END * t.sin())
    };
    let mut s: Vec<(f64, f64)> = (0..=48).map(|k| arc(C, -0.5 * pi, k)).collect();
    s.extend((0..=48).map(|k| arc(-C, 0.5 * pi, k)));
    s.push((0.0, Y0 - R_END - 1e-4));
    wall(&s)
}

#[test]
fn a_flat_facing_minus_e1_is_one_flat_with_one_normal_over_its_length() {
    // The #7380 audit: the face's facets sort to both ends of the
    // azimuth order; the seam join makes them one group, one flat.
    let f = stadium_on_the_seam();
    let b = framed(&f);
    assert!((b.e1.y - 1.0).abs() < 1e-12, "the bottom flat faces -e1: {:?}", b.e1);
    let law = law_of(&f).expect("the stadium has flats");
    assert_eq!(law.flats.len(), 2, "{law:?}");
    let y = Y0 - R_END - R - TOL;
    let want = tool_axis(&ax(), &b, p3(0.0, y, 15.0)).unwrap();
    assert!(want[0].abs() < 1e-4 && (want[1] + 1.0).abs() < 1e-9 && want[2] == 0.0, "{want:?}");
    for x in [0.5 - C, -6.0, -1e-3, 0.0, 1e-3, 6.0, C - 0.5] {
        for z in [R + 1e-3, 15.0, 30.0 - R - 1e-3] {
            assert_eq!(tool_axis(&ax(), &b, p3(x, y, z)), Some(want), "x {x}, z {z}");
        }
    }
    // One chord from end to end of it holds that pose.
    assert!(law.frozen(&ax(), &b, p3(0.5 - C, y, 15.0), p3(C - 0.5, y, 15.0)));
}

#[test]
fn the_law_is_the_radial_bit_for_bit_off_the_zones_and_continuous_through_them() {
    let b = framed(&stadium());
    // Off every zone: the station radial itself.
    for w in [p3(31.0, 0.3, 5.0), p3(-31.0, -0.2, 5.0)] {
        assert_eq!(tool_axis(&ax(), &b, w), station_radial(&ax(), &b, w));
    }
    // Round the whole turn in 0.01 degree steps, the pose never jumps
    // and never turns back against the azimuth.
    let n = 36_000;
    let at = |k: usize| {
        let t = std::f64::consts::TAU * k as f64 / n as f64;
        tool_axis(&ax(), &b, p3(25.0 * t.cos(), 25.0 * t.sin(), 15.0)).unwrap()
    };
    let mut prev = at(0);
    for k in 1..=n {
        let p = at(k);
        let turn = (prev[0] * p[1] - prev[1] * p[0]).atan2(prev[0] * p[0] + prev[1] * p[1]);
        assert!((-1e-12..=2.0 * std::f64::consts::TAU / n as f64 + 1e-9).contains(&turn), "step {k}: {turn}");
        prev = p;
    }
}

#[test]
fn round_and_cornered_bars_freeze_nothing() {
    // A 72-gon's faces each turn the radial 5 degrees - under the cap.
    assert_eq!(law_of(&polygon(72, 10.0)), None);
    // A coarse 12-gon's faces pass the cap, but their zones meet.
    assert_eq!(law_of(&polygon(12, 10.0)), None);
    // A square bar: every flat's zone meets its neighbours' (a corner
    // law is a later slice).
    assert_eq!(law_of(&polygon(4, 20.0)), None);
}

#[test]
fn a_lean_or_a_lateral_shift_keeps_the_radial_law() {
    let mut b = basis(&ax()).unwrap();
    let lean = AxisControl { lead_deg: 5.0, ..AxisControl::default() };
    assert_eq!(FlatLaw::of(&stadium(), &ax(), &b, R, TOL, &lean), None);
    b.shift = 1.0;
    assert_eq!(FlatLaw::of(&stadium(), &ax(), &b, R, TOL, &AxisControl::default()), None);
}

#[test]
fn a_frozen_chord_leaves_no_stock_on_its_flat() {
    // One chord across the whole top flat, its ends on the flat's own
    // offset line, emitted with the round ends' blend stations around
    // it. The stock is read off the emitted tips and poses alone: the
    // ball centre at each fraction is the straight tip plus `r` along
    // the normalized pose blend, its height over the plane y = Y0 + 19.
    let b = framed(&stadium());
    let c = AxisControl::default();
    let h = Y0 + R_END + R + TOL;
    let round = |t: f64| p3(C + (R_END + R + TOL) * t.cos(), Y0 + (R_END + R + TOL) * t.sin(), 12.0);
    let mut centres: Vec<Point3> = (0..=40).map(|k| round(0.5 * std::f64::consts::PI * k as f64 / 40.0)).collect();
    centres.push(p3(-C, h, 12.0));
    let a = ax();
    let mut e = Emitter::new(&a, &b, &c, R, 40.0, 500.0, 100.0);
    e.open(centres[0]).unwrap();
    e.pass(&centres).unwrap();
    let path = e.finish(Vec::new()).unwrap();
    let mut prev: Option<[f64; 3]> = None;
    let mut worst = f64::NEG_INFINITY;
    let mut flat_moves = 0;
    let mut held = true;
    for m in &path.moves {
        let a1 = m.axis.unwrap();
        let a0 = prev.unwrap_or(a1);
        prev = Some(a1);
        if m.kind != MoveKind::Feed {
            continue;
        }
        for k in 0..=200 {
            let u = k as f64 / 200.0;
            let l = [0, 1, 2].map(|i| a0[i] + (a1[i] - a0[i]) * u);
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            let cx = m.from.x + (m.to.x - m.from.x) * u + R * l[0] / n;
            let cy = m.from.y + (m.to.y - m.from.y) * u + R * l[1] / n;
            if cx.abs() <= C {
                worst = worst.max(cy - (Y0 + R_END) - R);
            }
        }
        if (m.to.y + R * a1[1] - h).abs() < 1e-9 && (m.from.y + R * a0[1] - h).abs() < 1e-9 {
            flat_moves += 1;
            held &= a0 == a1;
        }
    }
    assert!(worst <= TOL + 1e-9, "the ball rides {worst:.4} mm over the flat, past {TOL} mm");
    assert!(worst >= -1e-9, "the ball dips {worst:.6} mm into the flat");
    assert_eq!(flat_moves, 1, "one chord crosses the flat");
    assert!(held, "the flat chord turns the pose");
}

#[test]
fn a_blend_chord_is_split_until_the_guard_proves_its_pose_turn() {
    use crate::machining2d::GenError;
    use crate::multiaxis::rotary_flow_guard::prove_path;
    use crate::multiaxis::rotary_flow_pass::{boxes_of, PassOut, Walk};
    // The flat y = 19.3 (|x| <= 12.2) and, past its +X end, a 2.5 mm
    // chamfer turned 20 degrees off it: a straight face in the flat's
    // blend zone, too narrow to freeze itself. A chord across it turns
    // the radial about 5.6 degrees - under the walk's radial cap - but
    // the blend turns the pose twice as fast. Only the walk's turn test
    // under the law splits it; the guard then proves the emitted path.
    let h = 19.3;
    let (s, c) = 20f64.to_radians().sin_cos();
    let (v0, v1) = ((C, h), (C + 2.5 * c, h - 2.5 * s));
    let quad = |a: (f64, f64), b: (f64, f64)| {
        [
            Triangle::new(p3(a.0, a.1, 0.0), p3(b.0, b.1, 0.0), p3(b.0, b.1, 30.0)),
            Triangle::new(p3(a.0, a.1, 0.0), p3(b.0, b.1, 30.0), p3(a.0, a.1, 30.0)),
        ]
    };
    // Wound counter-clockwise in section: the faces look away from the axis.
    let mut facets: Vec<Triangle> = quad(v1, v0).to_vec();
    facets.extend(quad(v0, (-C, h)));
    let b = framed(&facets);
    assert!(b.flats.is_some(), "the flat freezes");
    let off = R + TOL;
    let (a0, a1) = (p3(v0.0 + off * s, v0.1 + off * c, 12.0), p3(v1.0 + off * s, v1.1 + off * c, 12.0));
    let at = |x: f64| -> Result<Point3, GenError> {
        Ok(p3(a0.x + (a1.x - a0.x) * x, a0.y + (a1.y - a0.y) * x, 12.0))
    };
    let boxes = boxes_of(&facets);
    let walk = Walk { at: &at, facets: &facets, boxes: &boxes, r: R, tol: TOL, what: "the pin", kind: "the pin" };
    let mut out = PassOut { centers: vec![a0], depth_capped: false };
    walk.framed(&ax(), &b).flatten(0.0, a0, 1.0, a1, 0, &mut out).unwrap();
    let a = ax();
    let ctl = AxisControl::default();
    let mut e = Emitter::new(&a, &b, &ctl, R, 40.0, 500.0, 100.0);
    e.open(out.centers[0]).unwrap();
    e.pass(&out.centers).unwrap();
    let path = e.finish(Vec::new()).unwrap();
    prove_path("the pin", &path, &facets, &boxes, R, 0.25 * TOL).expect("the guard proves the blend");
    assert!(out.centers.len() > 2, "the blend chord was not split: {:?}", out.centers);
}

#[test]
fn the_spiral_never_rides_an_arc_under_a_held_pose() {
    // Two stations on a flat near the foot of the axis's normal stand
    // at one radius within the chord budget, so the helix fit reads
    // them as an arc about the axis; the law holds the pose there, so
    // the arc would not turn A - and a 4th-axis post refuses an arc on
    // an indexed A (the #7169 round project read so). They chord.
    let b = framed(&stadium());
    let h = Y0 + R_END + R + TOL;
    let centres: Vec<Point3> = [-0.3, -0.1, 0.1, 0.3].iter().map(|&x| p3(x, h, 12.0)).collect();
    let (a, c) = (ax(), AxisControl::default());
    let mut e = Emitter::new(&a, &b, &c, R, 40.0, 500.0, 100.0);
    e.open(centres[0]).unwrap();
    e.pass_helix(&centres, TOL).unwrap();
    let path = e.finish(Vec::new()).unwrap();
    let arcs = path.moves.iter().filter(|m| m.arc.is_some()).count();
    assert_eq!(arcs, 0, "{arcs} arc moves under the held pose");
    assert_eq!(path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count(), 3);
}

#[test]
fn a_bowed_flow_line_on_a_flat_keeps_its_chords_within_tol_of_it() {
    use crate::machining2d::GenError;
    use crate::multiaxis::rotary_flow_pass::{boxes_of, PassOut, Walk};
    // A flow line across the top flat that bows 0.5 mm along the axis:
    // every station on the flat's frozen span, so the walk's deviation
    // reads the distance off the chord and the join may merge its runs,
    // but neither may straighten the line past `tol`.
    let facets = stadium();
    let b = framed(&facets);
    let h = Y0 + R_END + R + TOL;
    let at = |u: f64| -> Result<Point3, GenError> {
        Ok(p3(-C + 1.0 + (2.0 * C - 2.0) * u, h, 15.0 + 0.5 * (std::f64::consts::PI * u).sin()))
    };
    let boxes = boxes_of(&facets);
    let walk = Walk { at: &at, facets: &facets, boxes: &boxes, r: R, tol: TOL, what: "the pin", kind: "the pin" };
    let (p0, p1) = (at(0.0).unwrap(), at(1.0).unwrap());
    let mut out = PassOut { centers: vec![p0], depth_capped: false };
    let a = ax();
    let framed = walk.framed(&a, &b);
    framed.flatten(0.0, p0, 1.0, p1, 0, &mut out).unwrap();
    framed.merge_frozen(&mut out);
    let c = &out.centers;
    let worst = (0..=400)
        .map(|k| {
            let q = at(k as f64 / 400.0).unwrap();
            c.windows(2).map(|w| crate::multiaxis::rotary_flow_frame::seg_off(w[0], w[1], q)).fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max);
    assert!(worst <= 1.5 * TOL, "the chords stand {worst:.4} mm off the bowed flow line over {} stations", c.len());
}

/// A closed section walled from `z0` to `z1` (no end caps).
fn band(s: &[(f64, f64)], z0: f64, z1: f64) -> Vec<Triangle> {
    let mut t = Vec::new();
    for k in 0..s.len() {
        let (a, b) = (s[k], s[(k + 1) % s.len()]);
        t.push(Triangle::new(p3(a.0, a.1, z0), p3(b.0, b.1, z0), p3(b.0, b.1, z1)));
        t.push(Triangle::new(p3(a.0, a.1, z0), p3(b.0, b.1, z1), p3(a.0, a.1, z1)));
    }
    t
}

/// Circle points of radius 15, counter-clockwise from azimuth `t0` to `t1`.
fn arc15(t0: f64, t1: f64) -> Vec<(f64, f64)> {
    (0..=120).map(|k| t0 + (t1 - t0) * k as f64 / 120.0).map(|t| (15.0 * t.cos(), 15.0 * t.sin())).collect()
}

/// A round bar of radius 15 (z 0 to 30) whose middle third (z 10 to 20)
/// has the section(s) `mid` instead (the #7380 review's probes).
fn partial(mid: &[Vec<(f64, f64)>]) -> Vec<Triangle> {
    let rnd = arc15(0.0, std::f64::consts::TAU - 0.01);
    let mut f = band(&rnd, 0.0, 10.0);
    mid.iter().for_each(|s| f.extend(band(s, 10.0, 20.0)));
    f.extend(band(&rnd, 20.0, 30.0));
    f
}

#[test]
fn a_flat_over_part_of_the_bar_leaves_the_round_sections_on_the_radial() {
    let xc = (225.0f64 - 121.0).sqrt();
    let d = arc15(11.0f64.atan2(-xc), 11.0f64.atan2(xc) + std::f64::consts::TAU);
    let facets = partial(&[d]);
    let law = law_of(&facets).expect("the D flat freezes");
    assert_eq!(law.flats.len(), 1, "{law:?}");
    let b = framed(&facets);
    for z in [0.5, 5.0, 10.0, 20.0, 25.0, 29.5] {
        for k in 0..3600 {
            let t = std::f64::consts::TAU * k as f64 / 3600.0;
            let w = p3(18.2 * t.cos(), 18.2 * t.sin(), z);
            assert_eq!(tool_axis(&ax(), &b, w), station_radial(&ax(), &b, w), "z {z}, azimuth {t}");
        }
    }
    let held = tool_axis(&ax(), &b, p3(2.0, 11.0 + R + TOL, 15.0)).unwrap();
    assert!(held[0].abs() < 1e-12 && (held[1] - 1.0).abs() < 1e-12, "over the flat: {held:?}");
}

#[test]
fn a_slot_or_a_keyway_is_never_a_flat() {
    let tau = std::f64::consts::TAU;
    // An 8 mm slot through the bar over z 10 to 20: its two walls face
    // the axis plane, from either half of the section.
    let yc = (225.0f64 - 16.0).sqrt();
    let mut right = arc15((-yc).atan2(4.0), yc.atan2(4.0));
    right.push((4.0, 0.0));
    let mut left = arc15(yc.atan2(-4.0), (-yc).atan2(-4.0) + tau);
    left.push((-4.0, 0.0));
    assert_eq!(law_of(&partial(&[right, left])), None, "a slot wall froze");
    // A 6 mm keyway, its floor 12 mm off the axis: the floor faces out,
    // but its walls stand over its plane.
    let yk = (225.0f64 - 9.0).sqrt();
    let mut key = arc15(yk.atan2(-3.0), yk.atan2(3.0) + tau);
    key.extend([(3.0, 12.0), (-3.0, 12.0)]);
    assert_eq!(law_of(&partial(&[key])), None, "a keyway floor froze");
}
