//! The lead column's gap law (#7985, ported with the law from #7479's
//! own column): the spans cover the tool from the ball centre to the top
//! of the holder with no stretch unread, for any flute length, ball
//! radius, stock to leave and link height; a stretch no band covers is
//! read at the wider neighbour; the stack runs on to the hop.

use super::*;

fn tool(radius: f64, flute_len: f64, shank_radius: f64) -> Cutter {
    Cutter {
        radius,
        corner_r: radius,
        tip_angle: 0.0,
        flute_len,
        shank_radius,
        shank_len: 30.0,
        holder_radius: 10.0,
        holder_len: 40.0,
        body: None,
        neck: None,
        undercut: None,
        pilot: None,
        outline: None,
    }
}

#[test]
fn the_column_leaves_no_stretch_unread_for_any_tool_or_link_height() {
    for r in [0.25, 1.0, 3.0, 6.0] {
        for flute_len in [0.1, 0.5, 2.0, 12.0, 15.0, 40.0] {
            for s in [0.0, 0.3, 1.0] {
                for ball_top in [-5.0, 0.0, 0.5, 2.0, 7.0, 14.0, 60.0, 200.0] {
                    let c = tool(r, flute_len, r * 0.8);
                    let got = run_on(spans(r, s, &c, ball_top), ball_top.max(0.0) + r);
                    assert!(uncovered(&got).is_empty(), "r {r} flute {flute_len} s {s} top {ball_top}: {got:?}");
                    let low = got.iter().map(|x| x.0.0).fold(f64::INFINITY, f64::min);
                    let high = got.iter().map(|x| x.0.1).fold(0.0, f64::max);
                    assert!(low <= 0.0, "the column starts at the centre: {got:?}");
                    let holder_top = c.flute_len + c.shank_len + c.holder_len - r;
                    assert!(high >= holder_top.max(ball_top + r) - 1e-9, "it reaches the holder top and the hop: {got:?}");
                    // The flute is read at its radius grown by s over all of
                    // its length, whatever the link height.
                    assert!(
                        got.iter().any(|x| x.2 == "flute" && x.0.0 <= 0.0 && x.0.1 >= flute_len - r - 1e-12 && (x.1 - (r + s)).abs() < 1e-12),
                        "{got:?}"
                    );
                    // Every shank and holder band is grown by s too.
                    assert!(got.iter().any(|x| x.2 == "holder" && (x.1 - (10.0 + s)).abs() < 1e-12), "{got:?}");
                }
            }
        }
    }
}

#[test]
fn a_shank_band_that_does_not_read_leaves_no_gap_in_the_column() {
    // A shank of radius 0 is dropped as a band: its stretch is read at the
    // wider neighbour (the holder), never left unread.
    let got = spans(1.0, 0.0, &tool(1.0, 15.0, 0.0), 2.0);
    assert!(uncovered(&got).is_empty(), "{got:?}");
    assert!(got.contains(&((14.0, 44.0), 10.0, "body")), "{got:?}");
}

#[test]
fn a_stretch_no_band_covers_is_read_at_the_wider_neighbour() {
    let raw = vec![((0.0, 2.0), 1.0, "flute"), ((5.0, 9.0), 1.5, "shank"), ((12.0, 20.0), 4.0, "holder")];
    let got = closed(raw);
    assert!(uncovered(&got).is_empty(), "{got:?}");
    assert!(got.contains(&((2.0, 5.0), 1.5, "body")), "{got:?}");
    assert!(got.contains(&((9.0, 12.0), 4.0, "body")), "{got:?}");
}

#[test]
fn a_stack_shorter_than_the_climb_to_the_hop_runs_on_at_its_top_radius() {
    // Flute 2, shank 3, holder 4 over a 1 mm ball: the holder tops out
    // 8 mm over the centre; the hop stands 20 mm over it.
    let mut c = tool(1.0, 2.0, 1.5);
    (c.shank_len, c.holder_len) = (3.0, 4.0);
    let got = run_on(spans(1.0, 0.0, &c, 20.0), 21.0);
    assert!(got.contains(&((8.0, 21.0), 10.0, "holder")), "{got:?}");
    // A stack that already reaches the hop is not touched.
    let tall = spans(1.0, 0.0, &tool(1.0, 15.0, 1.0), 2.0);
    assert_eq!(run_on(tall.clone(), 3.0), tall);
    // An endless flute leaves no stack span: the ball's radius runs on.
    let endless = run_on(spans(1.0, 0.0, &tool(1.0, f64::INFINITY, 1.0), 2.0), 3.0);
    assert!(endless.contains(&((2.0, 3.0), 1.0, "ball")), "{endless:?}");
}

fn plate(c: Point3, u: Point3, v: Point3) -> Vec<Triangle> {
    let at = |a: f64, b: f64| add(c, add(scale(u, a), scale(v, b)));
    vec![Triangle::new(at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0)), Triangle::new(at(-1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0))]
}

fn boxes(f: &[Triangle]) -> Vec<[f64; 6]> {
    let ext = |v: [f64; 3]| (v.iter().copied().fold(f64::INFINITY, f64::min), v.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    f.iter()
        .map(|t| {
            let ((x0, x1), (y0, y1), (z0, z1)) = (ext([t.a.x, t.b.x, t.c.x]), ext([t.a.y, t.b.y, t.c.y]), ext([t.a.z, t.b.z, t.c.z]));
            [x0, y0, z0, x1, y1, z1]
        })
        .collect()
}

/// One read about the X axis: a 2 mm ball on a 20 mm flute of its own
/// radius, the link cylinder at the chain's first centre.
fn read(chain: &[(Point3, [f64; 3])], join: Point3, facets: &[Triangle]) -> Result<(), Unproved> {
    let bx = boxes(facets);
    let c = tool(1.0, 20.0, 1.0);
    let col = Column { r: 1.0, s: 0.0, grown: 0.0, cutter: &c, tol: 0.01, model: (facets, &bx) };
    col.read(&|q| Some((q.y * q.y + q.z * q.z).sqrt()), chain, 10.0, Some(join))
}

/// The tool turns 60 degrees about its ball centre between two lead
/// points: a plate 15 mm up the pose half way round is in the fan, 7.5
/// mm off the axis at either end.
#[test]
fn a_plate_inside_the_fan_of_a_pose_blend_is_read() {
    let c = Point3::new(0.0, 10.0, 0.0);
    let (half, far) = (Point3::new(0.5, 0.75_f64.sqrt(), 0.0), Point3::new(100.0, 10.0, 0.0));
    let chain = [(c, [0.0, 1.0, 0.0]), (c, [0.75_f64.sqrt(), 0.5, 0.0])];
    assert!(read(&chain, far, &[]).is_ok(), "no part, no refusal");
    let hit = plate(add(c, scale(half, 15.0)), Point3::new(0.1 * half.y, -0.1 * half.x, 0.0), Point3::new(0.0, 0.0, 0.1));
    let (what, text) = read(&chain, far, &hit).expect_err("the fan sweeps the plate");
    assert_eq!(what, "flute", "{text}");
}

/// The same 60 degree turn reads a plate 0.0065 mm outside the fan, 1 mm
/// up beside the end pose, as clear: the whole turn is read first with
/// its whole charge, and only the pieces that come short are halved,
/// down to the pieces whose charge keeps within the 0.01 mm tolerance.
#[test]
fn a_plate_just_outside_the_fan_of_a_pose_blend_is_clear() {
    let c = Point3::new(0.0, 10.0, 0.0);
    let (end, out, far) = (Point3::new(0.75_f64.sqrt(), 0.5, 0.0), Point3::new(0.5, -(0.75_f64.sqrt()), 0.0), Point3::new(100.0, 10.0, 0.0));
    let chain = [(c, [0.0, 1.0, 0.0]), (c, [0.75_f64.sqrt(), 0.5, 0.0])];
    let near = plate(add(c, add(scale(end, 1.0), scale(out, 1.0065))), scale(end, 0.05), Point3::new(0.0, 0.0, 0.05));
    read(&chain, far, &near).expect("0.0065 mm outside the flute's radius at the end pose");
    let inside = plate(add(c, add(scale(end, 1.0), scale(out, 0.99))), scale(end, 0.05), Point3::new(0.0, 0.0, 0.05));
    assert!(read(&chain, far, &inside).is_err(), "inside the flute at the end pose");
}

/// The step that ends on the pass's station may come as near to a facet
/// as the station does, never nearer; any other facet keeps the radius.
#[test]
fn only_the_join_s_own_facet_is_let_nearer_than_the_radius() {
    let (a, join, up) = (Point3::new(-1.0, 10.0, 0.0), Point3::new(0.0, 10.0, 0.0), [0.0, 1.0, 0.0]);
    let chain = [(a, up), (join, up)];
    // Beside the join and past it, 0.99 mm off: no nearer the step than the join.
    let own = plate(Point3::new(0.02, 10.5, 0.99), Point3::new(0.02, 0.0, 0.0), Point3::new(0.0, 0.4, 0.0));
    read(&chain, join, &own).expect("the join's own facet is as near as the join");
    let (what, _) = read(&chain, Point3::new(100.0, 10.0, 0.0), &own).expect_err("off the join it is not excused");
    assert!(what == "flute" || what == "ball", "{what}");
    // Beside the middle of the step, 0.98 mm off: nearer than the join.
    let other = plate(Point3::new(-0.45, 10.5, 0.98), Point3::new(0.02, 0.0, 0.0), Point3::new(0.0, 0.4, 0.0));
    assert!(read(&chain, join, &other).is_err(), "a facet the join stands clear of keeps the full radius");
}

/// A cutter of radius 1: a 20 mm flute, a 1 mm shank, then a holder of
/// radius `holder` and length `len` 20 mm over the ball centre.
fn stub(holder: f64, len: f64) -> Cutter {
    Cutter { shank_len: 1.0, holder_radius: holder, holder_len: len, ..tool(1.0, 20.0, 1.0) }
}

fn read_with(c: &Cutter, chain: &[(Point3, [f64; 3])], facets: &[Triangle]) -> Result<(), Unproved> {
    let bx = boxes(facets);
    let col = Column { r: 1.0, s: 0.0, grown: 0.0, cutter: c, tol: 0.01, model: (facets, &bx) };
    col.read(&|q| Some((q.y * q.y + q.z * q.z).sqrt()), chain, 10.0, None)
}

/// A holder is a flat-ended cylinder (#8018's review): a face just under
/// its foot, beside the 1 mm shank, is not the holder's; a face just
/// over it is.
#[test]
fn a_face_under_a_wide_holder_s_flat_foot_is_not_read_as_the_holder() {
    let (c, up) = (Point3::new(0.0, 10.0, 0.0), [0.0, 1.0, 0.0]);
    let chain = [(c, up), (Point3::new(0.5, 10.0, 0.0), up)];
    let at = |h: f64| plate(Point3::new(0.0, 10.0 + h, 10.0), Point3::new(0.2, 0.0, 0.0), Point3::new(0.0, 0.0, 0.2));
    read_with(&stub(15.0, 20.0), &chain, &at(19.5)).expect("0.3 mm under the foot, 8.8 mm off the shank");
    let (what, _) = read_with(&stub(15.0, 20.0), &chain, &at(20.5)).expect_err("0.3 mm over the foot, inside the holder");
    assert_eq!(what, "holder");
}

/// A stock to leave lowers a flat foot as it widens the band (#8018's
/// second review): the grown holder is the real one's Minkowski sum. A
/// face 0.3 mm under the foot, inside the holder's rim, is read with
/// 0.5 mm to leave - stated as `s` on the real tool or as `grown` on the
/// tool already grown by it - and is clear with none.
#[test]
fn a_stock_to_leave_lowers_a_wide_holder_s_flat_foot() {
    let (c, up) = (Point3::new(0.0, 10.0, 0.0), [0.0, 1.0, 0.0]);
    let chain = [(c, up), (Point3::new(0.5, 10.0, 0.0), up)];
    let face = plate(Point3::new(0.0, 29.7, 10.0), Point3::new(0.2, 0.0, 0.0), Point3::new(0.0, 0.0, 0.2));
    let bx = boxes(&face);
    let real = stub(15.0, 20.0);
    let big = Cutter { radius: 1.5, corner_r: 1.5, flute_len: 20.5, shank_radius: 1.5, holder_radius: 15.5, ..real };
    let read = |c: &Cutter, (r, s, grown): (f64, f64, f64)| {
        let col = Column { r, s, grown, cutter: c, tol: 0.01, model: (&face, &bx) };
        col.read(&|q| Some((q.y * q.y + q.z * q.z).sqrt()), &chain, 10.0, None).map_err(|e| e.0)
    };
    assert_eq!(read(&real, (1.0, 0.0, 0.0)), Ok(()), "with no leave the face is under the foot");
    assert_eq!(read(&real, (1.0, 0.5, 0.0)), Err("holder"), "s on the real tool");
    assert_eq!(read(&big, (1.5, 0.0, 0.5)), Err("holder"), "the grown tool's own leave");
    assert_eq!(read(&big, (1.5, 0.0, 0.0)), Ok(()), "the grown radii alone leave it unread");
}

/// The foot plane of a piece is lowered by the tilt of its rim as the
/// pose blends on: a short wide holder turns 10 degrees about the ball
/// centre, and a plate just inside its rim at the end pose is read.
#[test]
fn a_wide_holder_s_rim_is_read_as_its_pose_turns() {
    let c = Point3::new(0.0, 10.0, 0.0);
    let (s, k) = (10f64.to_radians().sin(), 10f64.to_radians().cos());
    let chain = [(c, [0.0, 1.0, 0.0]), (c, [-s, k, 0.0])];
    let (up, side) = (Point3::new(-s, k, 0.0), Point3::new(k, s, 0.0));
    for e in [side, scale(side, -1.0)] {
        let p = add(c, add(scale(up, 20.1), scale(e, 29.9)));
        let hit = plate(p, Point3::new(0.0, 0.0, 0.05), scale(up, 0.05));
        let got = read_with(&stub(30.0, 2.0), &chain, &hit);
        assert_eq!(got.map_err(|e| e.0), Err("holder"), "the rim at {e:?}");
    }
}

/// A facet's edge that pierces either half of a sheet is at 0 from it,
/// far from the sheet's own edges.
#[test]
fn a_facet_through_either_half_of_a_sheet_is_at_zero() {
    let sq = [Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 10.0, 0.0), Point3::new(10.0, 10.0, 0.0), Point3::new(10.0, 0.0, 0.0)];
    for (x, y) in [(3.0, 7.0), (7.0, 3.0)] {
        let needle = Triangle::new(Point3::new(x, y, -1.0), Point3::new(x + 0.1, y, 1.0), Point3::new(x, y + 0.1, 1.0));
        assert_eq!(sheet_to(&sq, &needle), 0.0, "at {x} {y}");
    }
}

/// Non-finite input fails closed.
#[test]
fn a_sheet_that_is_not_finite_reads_zero() {
    let f = plate(Point3::new(0.0, 0.0, 50.0), Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0));
    let bx = boxes(&f);
    let mut sq = [Point3::new(0.0, 0.0, 0.0); 4];
    sq[2] = Point3::new(f64::NAN, 0.0, 0.0);
    assert_eq!(short(&sq, (&f, &bx), 1.0, (None, None), None), Some(0.0));
    let ok = [Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0), Point3::new(1.0, 1.0, 0.0), Point3::new(1.0, 0.0, 0.0)];
    assert_eq!(short(&ok, (&f, &bx), 1.0, (None, Some((Point3::new(0.0, 0.0, 1.0), f64::NAN))), None), Some(0.0));
    assert_eq!(short(&ok, (&f, &bx), 1.0, (None, None), None), None);
}
