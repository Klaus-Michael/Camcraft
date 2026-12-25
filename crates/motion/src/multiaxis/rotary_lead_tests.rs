//! The lead law's own pins (#6762): the half circle meets the pass at
//! the join in position and direction, rises `2 * radius` off it, and
//! the door refuses a radius that is not finite or not above 0.

use super::*;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn dir(a: Point3, b: Point3) -> Point3 {
    let d = b - a;
    scale(d, 1.0 / d.dot(d).sqrt())
}

/// The chord half-angle the circle's own budget allows.
fn half_step(radius: f64, tol: f64) -> f64 {
    (1.0 - tol / radius).acos()
}

#[test]
fn the_lead_in_ends_on_the_join_moving_along_the_pass() {
    // A pass at radius 9 travelling +Y, the tool axis +X.
    let join = p3(9.0, 0.0, 2.0);
    let (radius, tol) = (2.0, 0.01);
    let pts = half_circle(join, p3(0.0, 0.7, 0.0), [1.0, 0.0, 0.0], radius, tol, true).unwrap();
    assert_eq!(*pts.last().unwrap(), join, "the lead-in ends ON the pass start, bit for bit");
    let top = pts[0];
    assert!((top - p3(13.0, 0.0, 2.0)).dot(top - p3(13.0, 0.0, 2.0)).sqrt() < 1e-12, "the circle rises 2r: {top:?}");
    let n = pts.len();
    let into = dir(pts[n - 2], pts[n - 1]);
    let along = into.dot(p3(0.0, 1.0, 0.0)).clamp(-1.0, 1.0).acos();
    assert!(along <= half_step(radius, tol) + 1e-9, "the last chord turns {along} rad off the pass tangent");
    // The tool starts moving parallel to the pass, backwards (the 2D
    // tangential lead's law), and every point lies in the plane of the
    // tangent and the radial at the join.
    let start = dir(pts[0], pts[1]);
    assert!(start.dot(p3(0.0, -1.0, 0.0)) > half_step(radius, tol).cos() - 1e-9, "{start:?}");
    assert!(pts.iter().all(|q| (q.z - 2.0).abs() < 1e-12), "the circle leaves its plane");
}

#[test]
fn the_lead_out_leaves_the_join_moving_along_the_pass_and_mirrors_the_in() {
    let join = p3(0.0, 9.0, -1.0);
    let t = p3(-1.0, 0.0, 0.3); // travel with a radial-free, axial part
    let (radius, tol) = (1.5, 0.005);
    let pts = half_circle(join, t, [0.0, 1.0, 0.0], radius, tol, false).unwrap();
    let first = dir(join, pts[0]);
    let tu = dir(p3(0.0, 0.0, 0.0), t);
    assert!(first.dot(tu).clamp(-1.0, 1.0).acos() <= half_step(radius, tol) + 1e-9, "{first:?}");
    let top = *pts.last().unwrap();
    assert!((top.y - (9.0 + 2.0 * radius)).abs() < 1e-12 && (top.x).abs() < 1e-12, "the lead-out tops 2r out: {top:?}");
    // The mirror: the lead-in onto a pass arriving along -t at the same
    // join walks the same points backwards.
    let back = half_circle(join, scale(t, -1.0), [0.0, 1.0, 0.0], radius, tol, true).unwrap();
    for (a, b) in pts.iter().rev().skip(1).zip(back.iter().skip(1)) {
        assert!((*a - *b).dot(*a - *b).sqrt() < 1e-9, "{a:?} vs {b:?}");
    }
}

#[test]
fn a_pass_running_along_the_tool_axis_has_no_lead_plane() {
    let why = half_circle(p3(9.0, 0.0, 0.0), p3(1.0, 0.0, 0.0), [1.0, 0.0, 0.0], 1.0, 0.01, true).unwrap_err();
    assert!(why.contains("along the tool axis"), "{why}");
}

#[test]
fn the_door_refuses_a_radius_not_finite_or_not_above_zero_by_name() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let e = RotaryLead::Tangential { radius: bad }.validate("Rotary Flow").unwrap_err();
        assert!(e.to_string().contains("tangential lead radius"), "{bad}: {e}");
    }
    assert!(RotaryLead::Tangential { radius: 0.5 }.validate("Rotary Flow").is_ok());
    assert!(RotaryLead::None.validate("Rotary Flow").is_ok());
    assert_eq!(RotaryLead::default(), RotaryLead::None, "the lead is off by default");
}

/// #6762 part 1b, ported onto #7985's reader (`Body::read`): on a leaned
/// pose the column reads the tool on up to the hop cylinder. A point at
/// R 9 under a hop at R 12, the tool leaned 60 degrees off the radial:
/// the old radial run (3 mm, plus the 1 mm ball) ended at R 11.5, short
/// of the hop. A face 5.3 mm up the pose, still under the hop, is
/// refused; the same face moved 3 mm to the side, off the 1 mm tool,
/// reads clear.
#[test]
fn the_column_on_a_leaned_pose_reaches_the_hop_cylinder() {
    let ax = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(0.0, 0.0, 1.0) };
    let basis = super::super::rotary_flow_unwrap::basis(&ax).unwrap();
    let q = p3(9.0, 0.0, 0.0);
    let (c, s) = (60f64.to_radians().cos(), 60f64.to_radians().sin());
    let up = p3(c, s, 0.0);
    // A small face square to the pose, `l` mm up it and `off` to the side.
    let side = p3(-s, c, 0.0);
    let face_at = |l: f64, off: f64| {
        let at = add(add(q, scale(up, l)), scale(side, off));
        let corner = |a: f64, b: f64| add(add(at, scale(side, a)), p3(0.0, 0.0, b));
        [Triangle::new(corner(-0.5, -0.5), corner(0.5, -0.5), corner(0.5, 0.5)), Triangle::new(corner(-0.5, -0.5), corner(0.5, 0.5), corner(-0.5, 0.5))]
    };
    // The reader reads steps: one short chord along the axis under the
    // held pose.
    let read = |l: f64, off: f64| {
        let face = face_at(l, off);
        let boxes = crate::multiaxis::rotary_flow_pass::boxes_of(&face);
        Body::ball(1.0).read((&ax, &basis), (&face, &boxes), (1.0, 0.01), &[(q, [c, s, 0.0]), (add(q, p3(0.0, 0.0, 0.1)), [c, s, 0.0])], 12.0)
    };
    // 5.3 mm up: 1.3 mm past the old radial run's end, inside the hop.
    let e = read(5.3, 0.0).unwrap_err();
    assert!(e.contains("a face overhangs the lead"), "{e}");
    let _ = read(5.3, 3.0).map_err(|e| panic!("a face 3 mm off the 1 mm tool is read as near: {e}"));
}
