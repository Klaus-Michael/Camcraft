//! Pins of the stepdown's station read (#7574): the envelope stands
//! over every stock point, it is read by the swept tool, and under a
//! lead or a lag the station point and the swept tool disagree - the
//! station point calls a move air whose leaned tool enters the stock
//! (an exact read of the stock says so), and the enclosing cylinder
//! keeps a move the stations prove clear.

use super::*;
use crate::multiaxis::tilt::{command_axis, AxisControl};
use crate::tools::ToolKind;

const TAU: f64 = std::f64::consts::TAU;

fn gp(r: f64, th: f64, v: f64) -> Point3 {
    Point3::new(r * th.cos(), r * th.sin(), v)
}

fn z_axis() -> Axis {
    Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(0.0, 0.0, 1.0) }
}

/// A closed prism about Z between `v0` and `v1` over the star polygon
/// `poly` (radius, azimuth), capped by fans to the axis.
fn star_prism(poly: &[(f64, f64)], v0: f64, v1: f64) -> Vec<Triangle> {
    let (lo, hi): (Vec<Point3>, Vec<Point3>) = poly.iter().map(|&(r, th)| (gp(r, th, v0), gp(r, th, v1))).unzip();
    let (c0, c1) = (Point3::new(0.0, 0.0, v0), Point3::new(0.0, 0.0, v1));
    let n = poly.len();
    let mut f = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        f.push(Triangle::new(lo[i], lo[j], hi[j]));
        f.push(Triangle::new(lo[i], hi[j], hi[i]));
        f.push(Triangle::new(c0, lo[j], lo[i]));
        f.push(Triangle::new(c1, hi[i], hi[j]));
    }
    f
}

/// A closed solid of revolution about Z, `n` sides, through the profile
/// `(v, r)` (a repeated `v` is a step), capped at both ends.
fn revolved(n: usize, profile: &[(f64, f64)]) -> Vec<Triangle> {
    let rings: Vec<Vec<Point3>> =
        profile.iter().map(|&(v, r)| (0..n).map(|k| gp(r, TAU * k as f64 / n as f64, v)).collect()).collect();
    let mut f = Vec::new();
    for w in rings.windows(2) {
        for k in 0..n {
            let j = (k + 1) % n;
            f.push(Triangle::new(w[0][k], w[0][j], w[1][j]));
            f.push(Triangle::new(w[0][k], w[1][j], w[1][k]));
        }
    }
    let (first, last) = (&rings[0], &rings[rings.len() - 1]);
    let (c0, c1) = (Point3::new(0.0, 0.0, profile[0].0), Point3::new(0.0, 0.0, profile[profile.len() - 1].0));
    for k in 0..n {
        let j = (k + 1) % n;
        f.push(Triangle::new(c0, first[j], first[k]));
        f.push(Triangle::new(c1, last[k], last[j]));
    }
    f
}

/// Radius 6 over `v < 0`, 12 over `v >= 0`, from -20 to 20.
fn stepped() -> Vec<Triangle> {
    revolved(96, &[(-20.0, 6.0), (0.0, 6.0), (0.0, 12.0), (20.0, 12.0)])
}

/// A bar of radius 12 with a sector `0..40 deg` milled down to 6, as an
/// earlier rough leaves a slot (corners every 5 deg).
fn keyed() -> Vec<Triangle> {
    let deg = |d: f64| d.to_radians();
    let mut poly: Vec<(f64, f64)> = (0..=8).map(|k| (6.0, deg(5.0 * k as f64))).collect();
    poly.extend((8..72).map(|k| (12.0, deg(5.0 * k as f64))));
    star_prism(&poly, -20.0, 20.0)
}

/// Whether the plane point `(x, y)` lies inside the polygon `poly`.
fn in_poly(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let pts: Vec<(f64, f64)> = poly.iter().map(|&(r, t)| (r * t.cos(), r * t.sin())).collect();
    let mut inside = false;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1) {
            inside = !inside;
        }
    }
    inside
}

/// A tool of ball radius 2, its flute to 10 over the tip, its shank of
/// the same radius 20 long, no holder.
fn column() -> Column {
    Column(vec![(0.0, 2.0, 2.0), (2.0, 4.0, 2.0), (4.0, 6.0, 2.0), (6.0, 8.0, 2.0), (8.0, 28.0, 2.0)])
}

/// The envelope at the cell of `p`.
fn cell_of(f: &StockField, p: Point3) -> f64 {
    let ((x, y), v) = f.develop(p);
    let dt = TAU / TURN_CELLS as f64;
    let col = (y.atan2(x) / dt).floor() as isize;
    // The row of `v` alone (no padding): the pin asks the cell itself.
    let row = (((v - f.v0) / f.dv).floor().max(0.0) as usize).min(f.nv - 1);
    f.peak((row, row), Some((col, col)))
}

/// The tool's points at the ball centre `c` under the unit pose `n`:
/// rings of radius 2 at heights 0..28 (and the ball's own rings).
fn tool_points(c: Point3, n: Point3) -> Vec<Point3> {
    let seed = if n.x.abs() < 0.9 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
    let u = unit(cross(n, seed)).expect("u");
    let w = cross(n, u);
    let mut out = Vec::new();
    for h in 0..=56 {
        let t = h as f64 * 0.5 - 2.0; // the ball from -2 (its tip) up
        let rad = if t < 0.0 { (4.0 - t * t).max(0.0).sqrt() } else { 2.0 };
        for k in 0..72 {
            let (s, co) = (TAU * k as f64 / 72.0).sin_cos();
            let off = Point3::new(u.x * co + w.x * s, u.y * co + w.y * s, u.z * co + w.z * s);
            out.push(Point3::new(c.x + n.x * t + off.x * rad, c.y + n.y * t + off.y * rad, c.z + n.z * t + off.z * rad));
        }
    }
    out
}

/// A ball cutter of diameter `d` (the flow suite's own).
fn ball(d: f64) -> Tool {
    Tool {
        kind: ToolKind::BallNose,
        diameter: d,
        corner_r: d * 0.5,
        tip_angle: 0.0,
        thread_form: Default::default(),
        pitch: 0.0,
        pitch_min: 0.0,
        thread_hand: Default::default(),
        cutter_hand: Default::default(),
        nose_radius: 0.0,
        width: 0.0,
        flute_len: 30.0,
        shank_d: d,
        shank_len: 30.0,
        holder_d: 20.0,
        holder_len: 20.0,
        material_group: "aluminum".into(),
        center_cutting: true,
        rpm: 10_000.0,
        feed: 500.0,
        tool_material: None,
        flutes: None,
        orientation: None,
        catalog: camcraft_tools::catalog_fields::ToolCatalog::default(),
        cutting: Vec::new(),
        outline: Vec::new(),
        turning: None,
        tip_form: Default::default(),
        tip_diameter: 0.0,
        form: None,
        indexable: None,
        manual_load: false,
        max_chip_load: None,
    }
}

#[test]
fn a_closed_mesh_is_read_and_an_open_one_is_not() {
    let s = stepped();
    assert!(closed(&s));
    assert!(StockField::build(&z_axis(), &s).is_some());
    let open = &s[..s.len() - 1];
    assert!(!closed(open));
    assert!(StockField::build(&z_axis(), open).is_none());
    assert!(!closed(&[]));
}

#[test]
fn no_stock_point_stands_above_its_cell() {
    let deg = |d: f64| d.to_radians();
    let key_poly: Vec<(f64, f64)> =
        (0..=8).map(|k| (6.0, deg(5.0 * k as f64))).chain((8..72).map(|k| (12.0, deg(5.0 * k as f64)))).collect();
    let hex: Vec<(f64, f64)> = (0..6).map(|k| (10.0, deg(60.0 * k as f64))).collect();
    type Inside = Box<dyn Fn(Point3) -> bool>;
    let cases: Vec<(&str, Vec<Triangle>, Inside)> = vec![
        ("stepped", stepped(), Box::new(|p: Point3| p.z.abs() < 20.0 && p.x.hypot(p.y) < if p.z < 0.0 { 6.0 } else { 12.0 } * (TAU / 192.0).cos())),
        ("keyed", keyed(), Box::new(move |p: Point3| p.z.abs() < 20.0 && in_poly(&key_poly, p.x, p.y))),
        ("hex", star_prism(&hex, -5.0, 5.0), Box::new({
            let hex = hex.clone();
            move |p: Point3| p.z.abs() < 5.0 && in_poly(&hex, p.x, p.y)
        })),
    ];
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    for (tag, mesh, inside) in cases {
        let f = StockField::build(&z_axis(), &mesh).unwrap_or_else(|| panic!("{tag}: closed"));
        let mut n = 0;
        while n < 20_000 {
            let p = gp(12.5 * rnd(), TAU * rnd(), 40.0 * rnd() - 20.0);
            if !inside(p) {
                continue;
            }
            n += 1;
            let m = cell_of(&f, p);
            assert!(m >= p.x.hypot(p.y) - 1e-9, "{tag}: a stock point at {p:?} stands {} over its cell", p.x.hypot(p.y) - m);
        }
    }
    // The envelope reads each step as itself, not the enclosing radius.
    let f = StockField::build(&z_axis(), &stepped()).expect("stepped");
    assert!(cell_of(&f, gp(3.0, 1.0, -5.0)) <= 6.0 + 1e-9);
    assert!(cell_of(&f, gp(3.0, 1.0, 5.0)) >= 12.0 * (TAU / 192.0).cos());
    // A flat reads its far corner (the mesh cannot tell a flat from a
    // chord of a round), and a round blank's facet its vertices' radius.
    let f = StockField::build(&z_axis(), &star_prism(&hex, -5.0, 5.0)).expect("hex");
    assert!(cell_of(&f, gp(1.0, deg(30.0), 0.0)) >= 10.0 - 1e-9);
    let f = StockField::build(&z_axis(), &revolved(12, &[(-5.0, 10.0), (5.0, 10.0)])).expect("12-gon");
    for k in 0..720 {
        assert!(cell_of(&f, gp(1.0, TAU * (k as f64 + 0.5) / 720.0, 0.0)) >= 10.0 - 1e-9, "the true round at {k}");
    }
}

#[test]
fn the_tool_is_read_in_pieces_from_the_ball_to_the_holder() {
    let mut t = ball(4.0);
    let col = Column::of(&t, 2.0).expect("a stated cutter");
    // Contiguous from the ball centre to the holder's end, each piece
    // no longer than the ball's radius, each the radius of its part.
    let total = (t.flute_len - 2.0) + t.shank_len + t.holder_len;
    assert_eq!(col.0[0].0, 0.0);
    assert!((col.0.last().expect("pieces").1 - total).abs() < 1e-9);
    for w in col.0.windows(2) {
        assert!((w[0].1 - w[1].0).abs() < 1e-12, "{:?}", w);
    }
    for &(t0, t1, rad) in &col.0 {
        assert!(t1 - t0 <= 2.0 + 1e-12 && t1 >= t0);
        let want = if t1 <= t.flute_len - 2.0 + 1e-9 { 2.0 } else if t1 <= t.flute_len - 2.0 + t.shank_len + 1e-9 { 0.5 * t.shank_d } else { 0.5 * t.holder_d };
        assert_eq!(rad, want, "{t0}..{t1}");
    }
    // A flute shorter than the ball's radius: the shank starts under
    // the ball centre, where the cutter stacks it, and the holder over
    // the shank's own length.
    let mut s = ball(4.0);
    (s.flute_len, s.shank_d, s.shank_len, s.holder_len) = (0.5, 8.0, 10.0, 10.0);
    let col = Column::of(&s, 2.0).expect("a short flute");
    assert_eq!(col.0[0].0, -1.5, "the column starts at the flute's end");
    for &(t0, t1, rad) in &col.0 {
        let want = if t1 <= -1.5 { 2.0 } else if t1 <= 8.5 + 1e-9 { 4.0 } else { 10.0 };
        assert_eq!(rad, want, "{t0}..{t1}");
    }
    assert!((col.0.last().expect("pieces").1 - 18.5).abs() < 1e-9);
    t.holder_d = f64::NAN;
    assert!(Column::of(&t, 2.0).is_none(), "an unread cutter reads no station");
    s.flute_len = -1.0;
    assert!(Column::of(&s, 2.0).is_none(), "a negative flute reads no station");
}

#[test]
fn a_lead_swings_the_shank_into_a_flange_the_radial_tool_misses() {
    // A hub of radius 6 with a flange of radius 40 over v 4..6; a move
    // along the axis at v -1..0, ball centre radius 9, posed radially.
    let f = StockField::build(&z_axis(), &revolved(96, &[(-20.0, 6.0), (4.0, 6.0), (4.0, 40.0), (6.0, 40.0), (6.0, 6.0), (20.0, 6.0)]))
        .expect("flanged");
    let (a, b) = (gp(9.0, 0.0, -1.0), gp(9.0, 0.0, 0.0));
    let n = [1.0, 0.0, 0.0];
    assert!(f.swept_clear(&column(), a, b, n, n, 0.0, 0.0, 2.0), "radial, the tool stays 2 mm short of the flange");
    // A 10 deg lead tips the shank's top along the axis by 26 sin 10 =
    // 4.5 mm, into the flange (read exactly) ...
    let lead = AxisControl { lead_deg: 10.0, lag_deg: 0.0, max_tilt_deg: None };
    let hits = [1.0, -1.0].iter().any(|&s| {
        let p = command_axis(Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 0.0, s), &lead).expect("pose");
        tool_points(a, p).iter().chain(tool_points(b, p).iter()).any(|q| (4.0..=6.0).contains(&q.z) && q.x.hypot(q.y) < 40.0 * (TAU / 192.0).cos())
    });
    assert!(hits, "the leaned shank never meets the flange");
    // ... so the swept read keeps the move. The pose blend alone (the
    // frames' turn plus twice the lean) is too small to reach it: the
    // tilt of the shank's height is the term that does.
    let lean = 10f64.to_radians();
    assert!(!f.swept_clear(&column(), a, b, n, n, 2.0 * lean, lean, 2.0), "the leaned shank is called air");
}

#[test]
fn under_a_lag_the_station_point_calls_air_where_the_leaned_tool_meets_a_step() {
    // A move round the axis at v -3, ball centre radius 9, over the low
    // step (radius 6) and 3 mm short of the high one (12).
    let f = StockField::build(&z_axis(), &stepped()).expect("stepped");
    let (a, b) = (gp(9.0, 0.0, -3.0), gp(9.0, 0.05, -3.0));
    let (na, nb) = ([1.0, 0.0, 0.0], [0.05f64.cos(), 0.05f64.sin(), 0.0]);
    let turn = 0.05;
    // The station point: the ball's lowest radius (7) stands over its
    // own cell (6) - the station read calls the move air.
    assert!(9.0 - 2.0 > cell_of(&f, a) + MARGIN && 9.0 - 2.0 > cell_of(&f, b) + MARGIN);
    // With no lean the swept tool agrees: the stations clear it, where
    // the enclosing cylinder (12) keeps it - the waste #7574 removes.
    assert!(f.swept_clear(&column(), a, b, na, nb, turn, 0.0, 2.0));
    // Under a 30 deg lag the swept tool does not clear it ...
    let lag = AxisControl { lead_deg: 0.0, lag_deg: 30.0, max_tilt_deg: None };
    let lean = 30f64.to_radians();
    assert!(!f.swept_clear(&column(), a, b, na, nb, turn + 2.0 * lean, lean, 2.0));
    // ... and rightly: the lag leans the tool over the high step, into
    // the stock (read exactly: radius under 12 at v >= 0).
    let t = Point3::new(b.x - a.x, b.y - a.y, b.z - a.z);
    let hits = [1.0, -1.0].iter().any(|&s| {
        let p = command_axis(Point3::new(na[0], na[1], na[2]), Point3::new(t.x * s, t.y * s, t.z * s), &lag).expect("pose");
        tool_points(a, p).iter().any(|q| q.z >= 0.0 && q.z < 20.0 && q.x.hypot(q.y) < 12.0 * (TAU / 192.0).cos())
    });
    assert!(hits, "the lagged tool never meets the high step");
}

#[test]
fn under_a_lead_the_station_point_calls_air_where_the_leaned_tool_meets_a_slot_wall() {
    // The keyed bar: a move along the axis over the slot (radius 6), at
    // 24 deg, ball centre radius 9; the slot's wall stands at 40 deg.
    let f = StockField::build(&z_axis(), &keyed()).expect("keyed");
    let th = 24f64.to_radians();
    let (a, b) = (gp(9.0, th, -2.0), gp(9.0, th, 2.0));
    let n = [th.cos(), th.sin(), 0.0];
    assert!(9.0 - 2.0 > cell_of(&f, a) + MARGIN && 9.0 - 2.0 > cell_of(&f, b) + MARGIN, "the station point reads air");
    assert!(f.swept_clear(&column(), a, b, n, n, 0.0, 0.0, 2.0), "radial, the tool clears the slot");
    let lean = 30f64.to_radians();
    assert!(!f.swept_clear(&column(), a, b, n, n, 2.0 * lean, lean, 2.0), "leaned 30 deg it may reach the wall");
    // A lead turns the tool about the binormal of the travel: with the
    // travel round the axis it leans toward the wall, into the stock.
    let lead = AxisControl { lead_deg: 30.0, lag_deg: 0.0, max_tilt_deg: None };
    let deg = |d: f64| d.to_radians();
    let poly: Vec<(f64, f64)> =
        (0..=8).map(|k| (6.0, deg(5.0 * k as f64))).chain((8..72).map(|k| (12.0, deg(5.0 * k as f64)))).collect();
    let tangent = Point3::new(-th.sin(), th.cos(), 0.0);
    let hits = [1.0, -1.0].iter().any(|&s| {
        let p = command_axis(Point3::new(n[0], n[1], n[2]), Point3::new(tangent.x * s, tangent.y * s, 0.0), &lead).expect("pose");
        tool_points(a, p).iter().any(|q| q.z.abs() < 20.0 && in_poly(&poly, q.x, q.y))
    });
    assert!(hits, "the leaned tool never meets the slot's wall");
}

#[test]
fn a_round_blank_reads_as_its_cylinder_and_a_graze_is_never_air() {
    let blank = revolved(96, &[(-7.0, 10.5), (7.0, 10.5)]);
    let f = StockField::build(&z_axis(), &blank).expect("round");
    assert!((f.top - 10.5).abs() < 1e-9);
    let r = 2.0;
    for k in 0..360 {
        let th = TAU * k as f64 / 360.0;
        // A ball whose lowest point stands a nanometre inside the blank's
        // radius, or right on it: never air.
        for low in [10.5 - 1e-9, 10.5, 10.5 + 0.5 * MARGIN] {
            let (a, b) = (gp(low + r, th, -1.0), gp(low + r, th, 1.0));
            let n = [th.cos(), th.sin(), 0.0];
            assert!(!f.swept_clear(&column(), a, b, n, n, 0.0, 0.0, r), "at {k} deg, low {low}");
        }
        // Past the stock's ends the end rows are read: no air there either.
        let (a, b) = (gp(12.0, th, 9.0), gp(12.0, th, 10.0));
        assert!(!f.swept_clear(&column(), a, b, [th.cos(), th.sin(), 0.0], [th.cos(), th.sin(), 0.0], 0.0, 0.0, r));
    }
}

#[test]
fn a_station_far_past_the_stock_or_not_a_number_reads_the_end_row_and_never_panics() {
    // #7955 review: a far station saturated the row's cast and the
    // padding overflowed. Every index is clamped before its padding now.
    let f = StockField::build(&z_axis(), &stepped()).expect("stepped");
    let n = [1.0, 0.0, 0.0];
    let read = |v: f64| {
        let a = gp(9.0, 0.0, v);
        f.swept_clear(&column(), a, a, n, n, 0.0, 0.0, 2.0)
    };
    // Past the high end (radius 12) the end row keeps the ball (low 7).
    for v in [100.0, 1e20, f64::MAX, f64::INFINITY] {
        assert!(!read(v), "station {v}: the high end row reads air");
    }
    // Past the low end (radius 6) the end row clears it, as at -100.
    let near = read(-100.0);
    for v in [-1e20, -f64::MAX] {
        assert_eq!(read(v), near, "station {v} reads unlike the end row");
    }
    // A station that is not a number, or not finite (its shadow across
    // the axis is then not a number), is never air.
    assert!(near, "the fixture must clear past the low end");
    for v in [f64::NAN, f64::NEG_INFINITY] {
        assert!(!read(v), "station {v} reads air");
    }
    // A move from the stock to a far station reads the rows between.
    let (a, b) = (gp(9.0, 0.0, -100.0), gp(9.0, 0.0, 1e20));
    assert!(!f.swept_clear(&column(), a, b, n, n, 0.0, 0.0, 2.0));
    // The azimuth side: far or unread azimuths clamp, or read the whole turn.
    for (lo, hi) in [(1e20, 1e20), (-1e20, -1e20), (f64::MAX, f64::MAX), (-f64::MAX, -f64::MAX)] {
        let c = StockField::cols(0.0, lo, hi).expect("a narrow arc");
        assert!(f.peak((0, 0), Some(c)).is_finite());
    }
    assert!(StockField::cols(f64::NAN, 0.0, 0.0).is_none());
    assert!(StockField::cols(0.0, f64::NEG_INFINITY, 0.0).is_none());
}
