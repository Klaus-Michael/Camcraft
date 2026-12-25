//! #7523: the move proof of the seated flat and bull-nose passes, read
//! from the RESULT. A few hand-written ball moves go through the seat,
//! and every emitted feed is then read densely between its points by a
//! checker of its own: a cloud of points on the bar's surface against
//! the cutter's own shape, with none of the drop's code.
//!
//! Provenance: our own fixture; the depth of a point under the skin of a
//! cylinder with a rounded corner is elementary geometry.

use super::super::rotary_shaped_geom::slerp;
use super::*;
use crate::multiaxis::rotary_shaped_drop::tests::turned_bar;

const R: f64 = 3.0;
const DEEP: f64 = 0.002;

fn axis_x() -> Axis {
    Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) }
}

/// The points of the facets' edges, no further apart than `gap`.
fn cloud(bar: &[Triangle], gap: f64) -> Vec<Point3> {
    let mut out = Vec::new();
    for t in bar {
        for (a, b) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            let n = (dist(a, b) / gap).ceil().max(1.0) as usize;
            out.extend((0..n).map(|k| lerp(a, b, k as f64 / n as f64)));
        }
    }
    out
}

/// How deep `p` lies under the skin of the cutter standing at `tip`
/// along `a`: 0 outside it. A shank wider than the cutter is a flat of
/// its own radius from the flute length up.
fn under_skin(cut: &ShapedCutter, tip: Point3, a: Point3, p: Point3) -> f64 {
    let d = p - tip;
    let z = d.dot(a);
    let q = (d.dot(d) - z * z).max(0.0).sqrt();
    let shank = if cut.shank_radius > cut.radius { (cut.shank_radius - q).min(z - cut.flute_len).max(0.0) } else { 0.0 };
    let (side, flat) = (cut.radius - q, cut.radius - cut.corner);
    if z <= 0.0 || side <= 0.0 {
        return shank;
    }
    if q > flat && z < cut.corner {
        return (cut.corner - (q - flat).hypot(cut.corner - z)).max(shank);
    }
    side.min(z).max(shank)
}

/// The feeds of `path` that `s` does not prove from the pose the move
/// before each left the cutter in: its emitted start, not the seat's.
fn unproved(s: &Seat, path: &[Move]) -> Vec<usize> {
    use rayon::prelude::*;
    (0..path.len())
        .into_par_iter()
        .filter(|&i| {
            let m = &path[i];
            let to = m.axis.map(p3).expect("posed");
            let from = i.checked_sub(1).and_then(|k| path[k].axis).map_or(to, p3);
            m.kind != MoveKind::Rapid && !s.march((m.from, from), (m.to, to), 0.0).expect("march")
        })
        .collect()
}

/// The deepest any point of `cloud` lies in the cutter over the moves of
/// `path`, each read every `gap` of travel and turn.
fn deepest(cut: &ShapedCutter, path: &[Move], cloud: &[Point3], gap: f64) -> f64 {
    use rayon::prelude::*;
    (0..path.len())
        .into_par_iter()
        .map(|i| {
            let m = &path[i];
            let to = m.axis.map(p3).expect("posed");
            let from = i.checked_sub(1).and_then(|k| path[k].axis).map_or(to, p3);
            let n = ((dist(m.from, m.to) + 10.0 * dist(from, to)) / gap).ceil().clamp(2.0, 4000.0) as usize;
            let mut worst = 0.0f64;
            for k in 0..=n {
                let u = k as f64 / n as f64;
                let (tip, a) = (lerp(m.from, m.to, u), slerp(from, to, u));
                worst = cloud.iter().map(|&p| under_skin(cut, tip, a, p)).fold(worst, f64::max);
            }
            worst
        })
        .reduce(|| 0.0, f64::max)
}

/// A ball centre at station `x`, `h` from the axis at azimuth `az`.
fn ball(x: f64, h: f64, az: f64) -> (Point3, Point3) {
    let n = Point3::new(0.0, az.sin(), az.cos());
    (Point3::new(x, h * n.y, h * n.z), n)
}

/// The ball program that comes in over the first of `at`, feeds through
/// them all and lifts off the last.
fn feeds(at: &[(Point3, Point3)]) -> Toolpath {
    let tip = |(c, n): (Point3, Point3), h: f64| along(c, [n.x, n.y, n.z], h - R);
    let step = |kind, from, to, n: Point3| {
        let mut m = Move::new(kind, from, to, (kind == MoveKind::Feed).then_some(500.0));
        m.axis = Some([n.x, n.y, n.z]);
        m
    };
    let (first, last) = (at[0], at[at.len() - 1]);
    let mut moves = vec![step(MoveKind::Rapid, tip(first, 20.0), tip(first, 20.0), first.1), step(MoveKind::Feed, tip(first, 20.0), tip(first, 0.0), first.1)];
    moves.extend(at.windows(2).map(|w| step(MoveKind::Feed, tip(w[0], 0.0), tip(w[1], 0.0), w[1].1)));
    moves.push(step(MoveKind::Feed, tip(last, 0.0), tip(last, 20.0), last.1));
    Toolpath::new(moves)
}

fn cutter(corner: f64) -> ShapedCutter {
    ShapedCutter { radius: R, corner, shank_radius: R, flute_len: 20.0 }
}

fn seat<'a>(d: &'a ShapedDrop, ax: &'a Axis, cut: &'a ShapedCutter, mesh: &[Triangle], (budget, depth): (f64, f64)) -> Seat<'a> {
    Seat { drop: d, ax, r: R, budget, cut, rho: part_rho(mesh, ax), depth, kind: KIND, law: None }
}

/// A pose at azimuth `t` and a point at `(x, y, z)`.
fn az(t: f64) -> Point3 {
    Point3::new(0.0, t.sin(), t.cos())
}

fn at(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The emitted feeds stay within the proved depth all the way: up the
/// shoulder, over the end edge with a turn and back out, in from the air,
/// and across the facets' edges, with a flat, a bull nose and a bull nose
/// on a wider shank. The chord budget is a hundred times the depth, so
/// only the move proof splits them; each feed is also proved again from
/// the pose the move before it left.
#[test]
fn every_emitted_feed_stays_within_the_proved_depth_between_its_points() {
    let (bar, ax) = (turned_bar(64), axis_x());
    let points = cloud(&bar, 0.5);
    let wide = ShapedCutter { radius: R, corner: 1.0, shank_radius: 4.5, flute_len: 3.0 };
    for cut in [cutter(0.0), cutter(1.0), wide] {
        let corner = cut.corner;
        let d = ShapedDrop::new(&bar, &ax, &cut).expect("drop");
        for (name, program) in [
            ("up the shoulder", [ball(34.0, 10.0, 0.0), ball(15.0, 13.0, 0.0)]),
            ("up the shoulder with a turn", [ball(34.0, 10.0, 0.0), ball(15.0, 13.0, 0.3)]),
            ("onto the end edge with a turn", [ball(-3.2, 9.0, 0.0), ball(2.0, 13.0, 0.4)]),
            ("off the end edge with a turn", [ball(2.0, 13.0, 0.1), ball(-4.0, 6.0, 0.5)]),
            ("over the end in the air", [ball(-3.2, 9.0, 0.0), ball(-1.0, 13.5, 0.4)]),
            ("across the facets", [ball(10.0, 13.0, 0.02), ball(10.0, 13.0, 0.42)]),
        ] {
            let s = seat(&d, &ax, &cut, &bar, (100.0 * DEEP, DEEP));
            let path = s.path(&feeds(&program)).expect(name);
            let got = deepest(&cut, &path.moves, &points, 0.05);
            assert!(got <= DEEP + 1.01e-4, "{name}, corner {corner}, shank {}: {got} mm into the part", cut.shank_radius);
            assert_eq!(unproved(&s, &path.moves), Vec::<usize>::new(), "{name}, corner {corner}, shank {}", cut.shank_radius);
        }
    }
}

/// The swing of a turned piece is taken off its room: a flat turned about
/// its tip digs its rim in at both ends of the turn, not at the middle
/// pose the piece is read at.
#[test]
fn a_turned_piece_leaves_room_for_its_swing() {
    let ax = axis_x();
    let slab = [Triangle::new(at(-4.0, -4.0, 10.0), at(4.0, -4.0, 10.0), at(4.0, 4.0, 10.0)), Triangle::new(at(-4.0, -4.0, 10.0), at(4.0, 4.0, 10.0), at(-4.0, 4.0, 10.0))];
    let cut = cutter(0.0);
    let d = ShapedDrop::new(&slab, &ax, &cut).expect("drop");
    let turned = |z: f64| seat(&d, &ax, &cut, &slab, (0.1, 0.1)).march((at(0.0, 0.0, z), az(-0.00775)), (at(0.0, 0.0, z), az(0.00775)), 0.0).expect("radial");
    // The rim goes 3 sin(0.00775) = 0.023 deeper than the tip.
    assert!(!turned(9.92), "0.103 mm in at the ends");
    assert!(turned(9.96), "0.063 mm in at the ends");
}

/// The lever of a turn reaches up the cutter to the part's top: a wall
/// beside it 10 mm over the tip is met by the side at the end of the turn.
#[test]
fn a_turn_is_read_with_the_height_of_the_part_over_the_tip() {
    let ax = axis_x();
    let cut = cutter(0.0);
    let turned = |y: f64| {
        let wall = [Triangle::new(at(0.0, y, 12.0), at(1.0, 8.0, 12.0), at(-1.0, 8.0, 12.0))];
        let d = ShapedDrop::new(&wall, &ax, &cut).expect("drop");
        let tip = at(0.0, 0.0, 2.0);
        seat(&d, &ax, &cut, &wall, (0.1, 0.1)).march((tip, az(-0.025)), (tip, az(0.025)), 0.0).expect("radial")
    };
    assert!(!turned(3.12), "0.13 mm in at the end of the turn");
    assert!(turned(3.3), "clear by 0.05 mm at the end of the turn");
}

/// A rapid is proved clear, not to the depth a cut may have: one that ends
/// a micron inside the bar is refused, turning or not.
#[test]
fn a_rapid_a_micron_inside_the_part_is_refused() {
    let (bar, ax) = (turned_bar(64), axis_x());
    let cut = cutter(0.0);
    let d = ShapedDrop::new(&bar, &ax, &cut).expect("drop");
    let s = seat(&d, &ax, &cut, &bar, (0.01, DEEP));
    // An edge of the facets stands at R 10 every 1/64 of a turn.
    for turn in [0.0, std::f64::consts::TAU / 64.0] {
        let start = Pt { c: at(9.0, 0.0, 13.5), tip: at(9.0, 0.0, 10.5), pose: az(0.0), contact: false };
        let to = |h: f64| (at(10.0, h * turn.sin(), h * turn.cos()), az(turn));
        let e = s.clear_rapid(0, &start, to(9.999)).expect_err("a micron in");
        assert!(e.to_string().contains("would carry the cutter into the part"), "{e}");
        s.clear_rapid(0, &start, to(10.001)).expect("a micron over the bar");
    }
}

/// A sampled move steps no further than the clearance it found: a post
/// that the rim passes over for 1.5 mm of a 40 mm rapid is never stepped
/// over, wherever the samples fall.
#[test]
fn a_sampled_move_never_steps_over_a_post_under_the_rim() {
    let ax = axis_x();
    let post = [Triangle::new(at(0.0, 2.9, 15.0), at(0.0, 40.0, -40.0), at(1.0, 40.0, -40.0))];
    let cut = cutter(0.0);
    let d = ShapedDrop::new(&post, &ax, &cut).expect("drop");
    let s = seat(&d, &ax, &cut, &post, (0.01, DEEP));
    for k in 0..24 {
        let x = 20.0 + 0.25 * f64::from(k);
        let clear = |y: f64| s.march((at(-x, y, 10.0), az(0.0)), (at(20.0, y, 10.0), az(0.001)), DEEP).expect("radial");
        assert!(!clear(0.0), "the rim goes 0.1 mm into the post, from -{x}");
        assert!(clear(-0.2), "the rim passes 0.1 mm beside it, from -{x}");
    }
}

/// The way across of a step is proved like any move: a post in it refuses
/// the move by name.
#[test]
fn a_step_whose_way_across_meets_the_part_is_refused_by_name() {
    let ax = axis_x();
    let mut bar = turned_bar(64);
    let up = |x: f64, h: f64, contact: bool| Pt { c: at(x, 0.0, h + R), tip: at(x, 0.0, h), pose: az(0.0), contact };
    let across = |bar: &[Triangle]| {
        let cut = cutter(0.0);
        let d = ShapedDrop::new(bar, &ax, &cut).expect("drop");
        seat(&d, &ax, &cut, bar, (0.01, DEEP)).step(0, up(34.0, 7.0, true), up(46.0, 8.0, false), &mut Vec::new())
    };
    across(&bar).expect("over the bare bar");
    bar.push(Triangle::new(at(40.0, 0.0, 9.0), at(40.0, 0.5, 6.0), at(40.5, 0.0, 6.0)));
    let e = across(&bar).expect_err("a post of R 9 in the way");
    assert!(e.to_string().contains("cannot be followed within"), "{e}");
}

/// The seat runs as parts: the program is the same on one thread and on
/// four, a set cancel flag ends it, and each ball move is one step of the
/// progress it announced.
#[test]
fn the_seat_is_the_same_on_any_thread_count_and_can_be_cancelled() {
    use std::sync::{atomic::AtomicBool, Arc};
    let (bar, ax) = (turned_bar(64), axis_x());
    let cut = cutter(1.0);
    let d = ShapedDrop::new(&bar, &ax, &cut).expect("drop");
    let s = seat(&d, &ax, &cut, &bar, (0.02, DEEP));
    let around: Vec<_> = (0..40).map(|k| ball(15.0 + 0.4 * f64::from(k), 13.0, 0.03 * f64::from(k))).collect();
    let program = feeds(&around);
    let on = |threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().expect("pool");
        pool.install(|| s.path(&program)).expect("seated").moves
    };
    let one = on(1);
    assert!(one.len() > program.moves.len(), "the proof splits the moves: {}", one.len());
    assert_eq!(format!("{one:?}"), format!("{:?}", on(4)));

    let sink = Arc::new(crate::progress::Progress::new());
    {
        let _p = crate::progress::Scope::install(Arc::clone(&sink));
        s.path(&program).expect("seated");
    }
    let read = sink.reading();
    assert_eq!((read.steps, read.total), (program.moves.len() as u64, program.moves.len() as u64));

    let _c = crate::cancel::Scope::install(Arc::new(AtomicBool::new(true)));
    assert!(matches!(s.path(&program), Err(GenError::Cancelled)));
}

/// A move is proved from where the one before it was SEATED: down the
/// taper, where the ball's own tips stand inside the part, each short ball
/// move is one straight slide of the rim, joined end to end.
#[test]
fn each_move_starts_from_the_seat_the_one_before_it_reached() {
    let (bar, ax) = (turned_bar(64), axis_x());
    let cut = cutter(0.0);
    let d = ShapedDrop::new(&bar, &ax, &cut).expect("drop");
    let tip = |x: f64| ball(x, 13.0 - 0.3 * (x - 20.0), 0.0);
    let program = feeds(&[tip(24.0), tip(25.2), tip(26.4)]);
    let path = seat(&d, &ax, &cut, &bar, (0.02, DEEP)).path(&program).expect("seated");
    assert_eq!(path.moves.len(), program.moves.len(), "{:?}", path.moves);
    for w in path.moves.windows(2) {
        assert!(dist(w[0].to, w[1].from) == 0.0, "{w:?}");
    }
    // The rim's high side stands 3 mm up the taper: 0.9 mm over the tip.
    assert!((path.moves[2].to.z - (10.0 - 0.3 * 2.2)).abs() < 1e-3, "{:?}", path.moves[2]);
}

#[path = "rotary_parallel_shaped_law_tests.rs"]
mod laws;
