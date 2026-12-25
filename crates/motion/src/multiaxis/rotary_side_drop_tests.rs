//! The side drop's own tests (#7566): on a coded obround (two R19
//! halves joined by 50 mm flats, the section of the reporter's oval
//! part) the flat gives its distance plus the radius and a line of
//! contact, an arc ridge one point with the column proved; a W section
//! is bridged with its valley's depth; the fail-closed inputs refuse by
//! name. Every pose is read by an independent point-in-part check: the
//! tool's surface is sampled and each sample is tested against the
//! section polygon itself, never against the kernel's distance reads.
//!
//! Provenance: our own fixtures and checks; no vendor material.

use super::axis::Axis;
use super::rotary_flow_unwrap::basis;
use super::rotary_side_drop::{side_drop, side_move, Side, SideAxis, SideContact, SideDrop, SideRefusal, SideStation, SideTool};
use super::stamp_between::facet_boxes;
use super::stamp_flank::{column_proved, nearest_capped};
use crate::geometry::{Point3, Triangle};

const R: f64 = 3.175;
const TOL: f64 = 0.01;
const X0: f64 = -40.0;
const X1: f64 = 40.0;
/// The column read spacing of the kernel (`r / 32`).
const STEP: f64 = R / 32.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The obround section (Y, Z), counter-clockwise: arcs of `n` chords,
/// every vertex on its circle.
fn obround(n: usize) -> Vec<(f64, f64)> {
    let mut s = Vec::new();
    for (cy, a0) in [(25.0, -90.0f64), (-25.0, 90.0)] {
        for k in 0..=n {
            let a = (a0 + 180.0 * k as f64 / n as f64).to_radians();
            s.push((cy + 19.0 * a.cos(), 19.0 * a.sin()));
        }
    }
    s
}

/// A W top: two crowns at Z 12 (Y -10 and 10), a V valley to Z 6.
fn w_section() -> Vec<(f64, f64)> {
    vec![(-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (10.0, 12.0), (0.0, 6.0), (-10.0, 12.0), (-20.0, 10.0)]
}

/// The section extruded along X from `X0` to `X1` (open ends: every
/// station stands mid-length, far past the ball from either end).
fn prism(sec: &[(f64, f64)]) -> Vec<Triangle> {
    let mut f = Vec::new();
    for i in 0..sec.len() {
        let ((ya, za), (yb, zb)) = (sec[i], sec[(i + 1) % sec.len()]);
        let (a, b, c, d) = (p(X0, ya, za), p(X0, yb, zb), p(X1, yb, zb), p(X1, ya, za));
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    }
    f
}

fn line() -> SideAxis {
    SideAxis::Stated(Axis { origin: Point3::ZERO, dir: p(1.0, 0.0, 0.0) })
}

/// The station angle whose radial is `u` (unit, perpendicular to X).
fn angle_for(u: Point3) -> f64 {
    let b = basis(&Axis { origin: Point3::ZERO, dir: p(1.0, 0.0, 0.0) }).expect("X is a direction");
    u.dot(b.e2).atan2(u.dot(b.e1))
}

fn tool(flute_len: f64) -> SideTool {
    SideTool { radius: R, flute_len }
}

fn station(u: Point3, tip: f64, side: Side) -> SideStation {
    SideStation { angle: angle_for(u), axial: 0.0, tip, side }
}

/// How deep `q` stands inside the extruded section (0 outside): the
/// crossing test on the polygon, then the distance to its nearest edge
/// or end. Independent of the kernel's facets and reads.
fn depth_in(sec: &[(f64, f64)], q: Point3) -> f64 {
    let (y, z) = (q.y, q.z);
    let mut inside = false;
    let mut edge = f64::INFINITY;
    for i in 0..sec.len() {
        let ((ya, za), (yb, zb)) = (sec[i], sec[(i + 1) % sec.len()]);
        if (za > z) != (zb > z) && y < ya + (z - za) * (yb - ya) / (zb - za) {
            inside = !inside;
        }
        let (ey, ez) = (yb - ya, zb - za);
        let t = (((y - ya) * ey + (z - za) * ez) / (ey * ey + ez * ez)).clamp(0.0, 1.0);
        edge = edge.min((y - ya - t * ey).hypot(z - za - t * ez));
    }
    if !inside || q.x <= X0 || q.x >= X1 {
        return 0.0;
    }
    edge.min(q.x - X0).min(X1 - q.x)
}

/// The deepest any sampled point of the tool (the ball, the column to
/// 80 mm, their surfaces and their insides) stands in the part. The
/// column is sampled every 0.25 mm, so this is a coarse check; the flat
/// and arc pins pair it with a pose pushed in that must read deeper.
fn deepest(sec: &[(f64, f64)], d: &SideDrop) -> f64 {
    let u = d.axis;
    let ea = p(1.0, 0.0, 0.0);
    let eb = ea.cross(u);
    let at = |o: Point3, a: f64, b: f64, c: f64| p(o.x + ea.x * a + eb.x * b + u.x * c, o.y + ea.y * a + eb.y * b + u.y * c, o.z + ea.z * a + eb.z * b + u.z * c);
    let centre = at(d.tip, 0.0, 0.0, R);
    // Past 80 mm the column (u is radial to X) stands outside the
    // section's bounding disc, so the samples below cover its whole span.
    let reach = sec.iter().map(|&(y, z)| y.hypot(z)).fold(0.0, f64::max);
    assert!(centre.y * u.y + centre.z * u.z + 80.0 >= reach, "the column samples end inside the part's reach");
    let mut worst = 0.0f64;
    for k in [1.0, 0.5, 0.0] {
        for i in 0..=24 {
            let th = std::f64::consts::PI * i as f64 / 24.0;
            for j in 0..64 {
                let ph = std::f64::consts::TAU * j as f64 / 64.0;
                let (a, b, c) = (th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos());
                worst = worst.max(depth_in(sec, at(centre, k * R * a, k * R * b, k * R * c)));
            }
        }
        for h in 0..=320 {
            for j in 0..64 {
                let ph = std::f64::consts::TAU * j as f64 / 64.0;
                worst = worst.max(depth_in(sec, at(centre, k * R * ph.cos(), k * R * ph.sin(), 0.25 * h as f64)));
            }
        }
    }
    worst
}

/// The pose moved `by` mm into the part along the drop.
fn pushed(d: &SideDrop, side: Side, by: f64) -> SideDrop {
    let n = p(1.0, 0.0, 0.0).cross(d.axis);
    let k = if side == Side::Plus { -by } else { by };
    SideDrop { tip: p(d.tip.x + n.x * k, d.tip.y + n.y * k, d.tip.z + n.z * k), ..d.clone() }
}

#[test]
fn a_flat_gives_its_distance_plus_the_radius_and_a_line() {
    let sec = obround(72);
    let mesh = prism(&sec);
    // u = +Y puts n = X x Y = +Z: the top flat (Z 19, Y -25..25).
    let u = p(0.0, 1.0, 0.0);
    for (side, flat) in [(Side::Plus, 19.0), (Side::Minus, -19.0)] {
        let d = side_drop(&mesh, &line(), &station(u, 5.0, side), &tool(22.0), TOL).expect("the flat is side-cut");
        let want = if side == Side::Plus { flat + R } else { flat - R };
        assert!((d.offset - want).abs() < 1e-9, "{side:?}: offset {} != {want}", d.offset);
        // The ball's equator (r up) to the flat's far edge (Y 25: 20 up).
        let SideContact::Line { lo, hi } = d.contact else { panic!("{side:?}: a flat is a line: {:?}", d.contact) };
        assert!((lo - R).abs() <= STEP && (hi - 20.0).abs() <= STEP, "{side:?}: line {lo}..{hi}");
        assert!(deepest(&sec, &d) < 1e-6, "{side:?}: a tool point is in the part");
        // The smallest: 0.01 mm further in, the tool is in the part.
        assert!(deepest(&sec, &pushed(&d, side, 0.01)) > 0.005, "{side:?}: the offset is not the touch");
    }
}

#[test]
fn a_convex_arc_touches_at_one_point_and_the_column_is_proved() {
    let sec = obround(72);
    let mesh = prism(&sec);
    // The right arc's vertex at 45 degrees; n is its outward bisector.
    let (c, s) = (45f64.to_radians().cos(), 45f64.to_radians().sin());
    let v = p(0.0, 25.0 + 19.0 * c, 19.0 * s);
    let n = p(0.0, c, s);
    let u = n.cross(p(1.0, 0.0, 0.0));
    let tip = v.dot(u) - 10.0;
    let d = side_drop(&mesh, &line(), &station(u, tip, Side::Plus), &tool(22.0), TOL).expect("the arc is side-cut");
    assert!((d.offset - (v.dot(n) + R)).abs() < 1e-9, "offset {}", d.offset);
    let SideContact::Point { h } = d.contact else { panic!("a convex ridge is one point: {:?}", d.contact) };
    assert!((h - 10.0).abs() <= STEP, "the ridge stands 10 mm up the flute: {h}");
    assert!(deepest(&sec, &d) < 1e-6, "a tool point is in the part");
    assert!(deepest(&sec, &pushed(&d, Side::Plus, 0.01)) > 0.005, "the offset is not the touch");
    // The column proof (#6021) on its own: proved at the pose, and not
    // proved 0.05 mm in.
    let boxes = facet_boxes(&mesh);
    let proved = |dd: &SideDrop| {
        let ctr = p(dd.tip.x + u.x * R, dd.tip.y + u.y * R, dd.tip.z + u.z * R);
        column_proved(ctr, [u.x, u.y, u.z], R - TOL, 80.0, |q, cap| nearest_capped(q, &mesh, &boxes, cap))
    };
    assert!(proved(&d), "the column of the side pose is proved");
    assert!(!proved(&pushed(&d, Side::Plus, 0.05)), "0.05 mm in is not proved");
}

#[test]
fn a_concave_section_is_bridged_with_its_gap_depth() {
    let sec = w_section();
    let mesh = prism(&sec);
    // Tip at Y -15: the crowns (Y -10, 10) stand 5 and 25 mm up.
    let u = p(0.0, 1.0, 0.0);
    let d = side_drop(&mesh, &line(), &station(u, -15.0, Side::Plus), &tool(30.0), TOL).expect("the crowns are touched");
    assert!((d.offset - (12.0 + R)).abs() < 1e-9, "offset {}", d.offset);
    let SideContact::Bridged { touches, gap_depth } = &d.contact else { panic!("bridged: {:?}", d.contact) };
    assert_eq!(touches.len(), 2, "{touches:?}");
    assert!((touches[0].0 - 5.0).abs() <= STEP && (touches[0].1 - 5.0).abs() <= STEP, "{touches:?}");
    assert!((touches[1].0 - 25.0).abs() <= STEP && (touches[1].1 - 25.0).abs() <= STEP, "{touches:?}");
    // The V bottom (Z 6) stands 6 mm under the flank (Z 12).
    assert!((gap_depth - 6.0).abs() < 0.05, "gap depth {gap_depth}");
    assert!(deepest(&sec, &d) < 1e-6, "a tool point is in the part");
}

#[test]
fn a_side_pass_is_proved_between_its_ends_and_a_buried_one_is_refused() {
    let mesh = prism(&obround(72));
    let u = p(0.0, 1.0, 0.0);
    let at = |axial: f64| {
        let st = SideStation { axial, ..station(u, 5.0, Side::Plus) };
        side_drop(&mesh, &line(), &st, &tool(22.0), TOL).expect("the flat is side-cut")
    };
    let (a, b) = (at(-20.0), at(20.0));
    side_move(&a, &b, &mesh, &tool(22.0), TOL).expect("the pass along the flat is proved");
    let err = side_move(&a, &pushed(&b, Side::Plus, 0.5), &mesh, &tool(22.0), TOL).expect_err("a move ending 0.5 mm in");
    assert!(matches!(err, SideRefusal::InPart { .. }), "{err:?}");
}

#[test]
fn bad_input_fails_closed_by_name() {
    let mesh = prism(&obround(36));
    let u = p(0.0, 1.0, 0.0);
    let st = station(u, 5.0, Side::Plus);
    let run = |m: &[Triangle], ax: &SideAxis, st: &SideStation, t: &SideTool, tol: f64| side_drop(m, ax, st, t, tol).expect_err("refused");
    let nan = f64::NAN;
    let fitted = SideAxis::Fitted(Axis { origin: Point3::ZERO, dir: p(1.0, 0.0, 0.0) });
    assert_eq!(run(&mesh, &fitted, &st, &tool(22.0), TOL), SideRefusal::FittedAxis);
    let cases: [(SideStation, SideTool, f64, &str); 6] = [
        (SideStation { angle: nan, ..st }, tool(22.0), TOL, "station angle"),
        (SideStation { axial: nan, ..st }, tool(22.0), TOL, "axial place"),
        (SideStation { tip: nan, ..st }, tool(22.0), TOL, "tip place"),
        (st, SideTool { radius: nan, flute_len: 22.0 }, TOL, "tool radius"),
        (st, tool(nan), TOL, "flute length"),
        (st, tool(22.0), nan, "tolerance"),
    ];
    for (s, t, tol, what) in cases {
        assert_eq!(run(&mesh, &line(), &s, &t, tol), SideRefusal::BadInput(what));
    }
    let off = SideAxis::Stated(Axis { origin: p(nan, 0.0, 0.0), dir: p(1.0, 0.0, 0.0) });
    assert_eq!(run(&mesh, &off, &st, &tool(22.0), TOL), SideRefusal::BadInput("axis origin"));
    let nodir = SideAxis::Stated(Axis { origin: Point3::ZERO, dir: p(nan, 0.0, 0.0) });
    assert_eq!(run(&mesh, &nodir, &st, &tool(22.0), TOL), SideRefusal::BadInput("axis direction"));
    for flute in [0.0, R] {
        assert_eq!(run(&mesh, &line(), &st, &tool(flute), TOL), SideRefusal::NoFlute { flute_len: flute, radius: R });
    }
    assert_eq!(run(&[], &line(), &st, &tool(22.0), TOL), SideRefusal::NoFacets);
    let mut bad = mesh.clone();
    bad[3].b = p(nan, 0.0, 0.0);
    assert_eq!(run(&bad, &line(), &st, &tool(22.0), TOL), SideRefusal::BadInput("facet corner"));
}

#[test]
fn a_touch_off_the_flute_or_off_the_part_is_refused() {
    let sec = obround(72);
    let mesh = prism(&sec);
    let u = p(0.0, 1.0, 0.0);
    let st = station(u, 5.0, Side::Plus);
    // The flat runs 20 mm up the tool; a 10 mm flute leaves it on the shank.
    let err = side_drop(&mesh, &line(), &st, &tool(10.0), TOL).expect_err("past the flute");
    assert!(matches!(err, SideRefusal::AboveFlute { h, .. } if (h - 20.0).abs() <= STEP), "{err:?}");
    // Past the part's end: nothing to touch.
    let far = SideStation { axial: 100.0, ..st };
    assert_eq!(side_drop(&mesh, &line(), &far, &tool(22.0), TOL), Err(SideRefusal::NoContact));
    // The arc ridge 1 mm up the tool lands on the ball, not the flute.
    let (c, s) = (45f64.to_radians().cos(), 45f64.to_radians().sin());
    let v = p(0.0, 25.0 + 19.0 * c, 19.0 * s);
    let ua = p(0.0, c, s).cross(p(1.0, 0.0, 0.0));
    let err = side_drop(&mesh, &line(), &station(ua, v.dot(ua) - 1.0, Side::Plus), &tool(22.0), TOL).expect_err("ball");
    assert!(matches!(err, SideRefusal::BallOnly { h } if h < R), "{err:?}");
    assert!(err.to_string().contains("below the flute"), "{err}");
}

#[test]
fn a_value_out_of_range_and_a_bad_move_fail_closed_by_name() {
    let mesh = prism(&obround(36));
    let st = station(p(0.0, 1.0, 0.0), 5.0, Side::Plus);
    let at = |axial: f64| side_drop(&mesh, &line(), &SideStation { axial, ..st }, &tool(22.0), TOL).expect("the flat is side-cut");
    let (a, b) = (at(-10.0), at(10.0));
    // Finite is not enough: a radius or a tolerance that is not above
    // zero, and an infinite one, refuse in the drop and in the move.
    let inf = f64::INFINITY;
    for (r, tol, what) in [(0.0, TOL, "tool radius"), (-R, TOL, "tool radius"), (inf, TOL, "tool radius"), (f64::NAN, TOL, "tool radius"), (R, 0.0, "tolerance"), (R, -TOL, "tolerance"), (R, inf, "tolerance"), (R, f64::NAN, "tolerance")] {
        let t = SideTool { radius: r, flute_len: 22.0 };
        assert_eq!(side_drop(&mesh, &line(), &st, &t, tol), Err(SideRefusal::BadInput(what)), "drop: r {r}, tol {tol}");
        assert_eq!(side_move(&a, &b, &mesh, &t, tol), Err(SideRefusal::BadInput(what)), "move: r {r}, tol {tol}");
    }
    assert_eq!(side_drop(&mesh, &line(), &st, &tool(inf), TOL), Err(SideRefusal::BadInput("flute length")));
    let zero = SideAxis::Stated(Axis { origin: Point3::ZERO, dir: Point3::ZERO });
    assert_eq!(side_drop(&mesh, &zero, &st, &tool(22.0), TOL), Err(SideRefusal::BadInput("axis direction")));
    // The move reads its own shell: no facets and a NaN corner refuse.
    assert_eq!(side_move(&a, &b, &[], &tool(22.0), TOL), Err(SideRefusal::NoFacets));
    let mut bad = mesh.clone();
    bad[3].b = p(f64::NAN, 0.0, 0.0);
    assert_eq!(side_move(&a, &b, &bad, &tool(22.0), TOL), Err(SideRefusal::BadInput("facet corner")));
    // A pose the sweep cannot read (a NaN tip, an axis that is not
    // unit) is not proved, never taken as air.
    let nan_tip = SideDrop { tip: p(f64::NAN, 0.0, 0.0), ..b.clone() };
    assert_eq!(side_move(&a, &nan_tip, &mesh, &tool(22.0), TOL), Err(SideRefusal::Unproved));
    let long_axis = SideDrop { axis: p(0.0, 2.0, 0.0), ..b.clone() };
    assert_eq!(side_move(&a, &long_axis, &mesh, &tool(22.0), TOL), Err(SideRefusal::Unproved));
    assert!(SideRefusal::Unproved.to_string().contains("not proved in air"));
}

/// The drop's own proof is live, not a belt: a line contact on a flat
/// turned off the axes (no shell shortcut) at a sub-micron tolerance
/// spends `column_proved`'s read budget, and the pose is refused, never
/// trusted. At a working tolerance the same station is proved.
#[test]
fn a_column_the_proof_cannot_finish_is_refused_not_trusted() {
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let sec: Vec<(f64, f64)> = obround(72).iter().map(|&(y, z)| (c * y - s * z, s * y + c * z)).collect();
    let mesh = prism(&sec);
    let st = station(p(0.0, c, s), 5.0, Side::Plus);
    assert!(side_drop(&mesh, &line(), &st, &tool(22.0), 1e-6).is_ok());
    assert_eq!(side_drop(&mesh, &line(), &st, &tool(22.0), 1e-9), Err(SideRefusal::Unproved));
}

/// #7857: a gap that lies under the ball's equator is read, not folded
/// to 0.0. Two ridges stand 1.0 and 3.25 mm up the tool (R 3.175, so the
/// first column read, at 3.274, is already past both) with a valley
/// about 10 mm deep between them; the second ridge is raised so that the
/// ball touches it too.
#[test]
fn a_gap_under_the_ball_equator_is_read_not_zero() {
    let z1 = z_left();
    let sec = vec![(-20.0, -10.0), (20.0, -10.0), (20.0, 0.0), (3.25, 12.0), (2.125, 2.0), (1.0, z1), (-20.0, 0.0)];
    let mesh = prism(&sec);
    let d = side_drop(&mesh, &line(), &station(p(0.0, 1.0, 0.0), 0.0, Side::Plus), &tool(30.0), TOL).expect("the ridges are touched");
    let SideContact::Bridged { touches, gap_depth } = &d.contact else { panic!("bridged: {:?}", d.contact) };
    assert_eq!(touches.len(), 2, "{touches:?}");
    assert!((touches[0].0 - 1.0).abs() <= STEP && (touches[1].1 - 3.25).abs() <= STEP, "{touches:?}");
    // The valley's bottom (Z 2) stands about 10 mm under the flank.
    assert!(*gap_depth > 9.5 && *gap_depth < 10.5, "gap depth {gap_depth}");
}

/// The ridges of the #7857 fixtures: the left one raised so that the
/// ball, which reaches it 2.175 mm off its centre, touches it too.
fn z_left() -> f64 {
    12.0 + R - (R * R - 2.175 * 2.175).sqrt()
}

/// The ball's profile under the equator counts (review of #8017): a
/// flat floor at Z 2 between the ridges (1.0 and 3.25 mm up the tool)
/// stands 13.175 mm under the ball centre. A read at height h under the
/// equator is cut by the ball, whose radius there is
/// `sqrt(R^2 - (R - h)^2)`, not R; the deepest read is the one nearest
/// the low ridge. Its value lies within 0.09 mm: between the profile at
/// the ridge (h 1.0) and one read step above it. With the full radius
/// the value would be 10.0, 0.77 mm under.
#[test]
fn the_ball_profile_under_the_equator_sets_the_gap_depth() {
    let sec = vec![(-20.0, -10.0), (20.0, -10.0), (20.0, 0.0), (3.25, 12.0), (3.25, 2.0), (1.0, 2.0), (1.0, z_left()), (-20.0, 0.0)];
    let d = side_drop(&prism(&sec), &line(), &station(p(0.0, 1.0, 0.0), 0.0, Side::Plus), &tool(30.0), TOL).expect("the ridges are touched");
    let SideContact::Bridged { touches, gap_depth } = &d.contact else { panic!("bridged: {:?}", d.contact) };
    assert_eq!(touches.len(), 2, "{touches:?}");
    let floor = 12.0 + R - 2.0;
    let rad = |h: f64| (R * R - (R - h) * (R - h)).sqrt();
    let (lo, hi) = (floor - rad(1.0), floor - rad(1.0 + STEP));
    assert!(*gap_depth >= hi - 1e-9 && *gap_depth <= lo + 1e-9, "gap depth {gap_depth} not in {hi}..{lo}");
}

/// A valley with nothing under it reads infinite, never 0.0 (review of
/// #8017): two bars, the left one ending at the low ridge and the right
/// one starting at the high ridge, leave no facet under the gap.
#[test]
fn a_gap_with_no_surface_under_it_reads_infinite() {
    let left = [(-20.0, -10.0), (1.0, -10.0), (1.0, z_left()), (-20.0, 0.0)];
    let right = [(3.25, -10.0), (20.0, -10.0), (20.0, 0.0), (3.25, 12.0)];
    let mut mesh = prism(&left);
    mesh.extend(prism(&right));
    let d = side_drop(&mesh, &line(), &station(p(0.0, 1.0, 0.0), 0.0, Side::Plus), &tool(30.0), TOL).expect("the ridges are touched");
    let SideContact::Bridged { touches, gap_depth } = &d.contact else { panic!("bridged: {:?}", d.contact) };
    assert_eq!(touches.len(), 2, "{touches:?}");
    assert!(gap_depth.is_infinite(), "gap depth {gap_depth}");
}
