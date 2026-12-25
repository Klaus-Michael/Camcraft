//! Pins of the envelope's carve (#7511): a cell is lowered only where the
//! real tool, read densely along its real motion, stood over every point
//! between the old radius and the new one; and what does not surely cut
//! lowers nothing.

use super::super::super::axis::Axis;
use super::*;
use crate::geometry::Triangle;

const TAU: f64 = std::f64::consts::TAU;
const BAR_R: f64 = 12.0;
const UP_X: [f64; 3] = [1.0, 0.0, 0.0];

fn gp(r: f64, th: f64, v: f64) -> Point3 {
    Point3::new(r * th.cos(), r * th.sin(), v)
}

/// The envelope of a closed round bar about Z, radius 12, v -10 to 10.
fn bar() -> StockField {
    let (n, c) = (96, |v: f64| Point3::new(0.0, 0.0, v));
    let at = |k: usize, v: f64| gp(BAR_R, TAU * (k % n) as f64 / n as f64, v);
    let mut f = Vec::new();
    for k in 0..n {
        let (a, b, d, e) = (at(k, -10.0), at(k + 1, -10.0), at(k + 1, 10.0), at(k, 10.0));
        f.extend([Triangle::new(a, b, d), Triangle::new(a, d, e), Triangle::new(c(-10.0), b, a), Triangle::new(c(10.0), e, d)]);
    }
    let ax = Axis { origin: c(0.0), dir: c(1.0) };
    StockField::build(&ax, &f).expect("a closed bar")
}

fn feed(from: Point3, to: Point3, pose: Option<[f64; 3]>) -> Move {
    Move::new(MoveKind::Feed, from, to, Some(300.0)).attach_axis(pose)
}

fn cut(moves: Vec<Move>, radius: f64, corner: f64) -> PriorCut {
    PriorCut { moves, radius, corner, flute_len: 12.0 }
}

/// The +X side slot along Z at the tip radius `x`.
fn slot(x: f64, y: f64) -> Vec<Move> {
    let (a, b) = (Point3::new(x, y, -14.0), Point3::new(x, y, 14.0));
    vec![Move::new(MoveKind::Rapid, a, a, None).attach_axis(Some(UP_X)), feed(a, b, Some(UP_X))]
}

/// The envelope in the cell of the point at azimuth `deg`, station `v`.
fn at(f: &StockField, deg: f64, v: f64) -> f64 {
    let ((x, y), v) = f.develop(gp(5.0, deg.to_radians(), v));
    let col = (y.atan2(x) / (TAU / TURN_CELLS as f64)).floor() as isize;
    let row = ((v - f.v0) / f.dv).floor() as usize;
    f.peak((row, row), Some((col, col)))
}

/// Whether the REAL tool of `c` (not read small) stood over `p`, by dense
/// steps along each cutting move's true path.
fn really_cut(c: &PriorCut, p: Point3) -> bool {
    let over = |tip: Point3, n: Point3| {
        let w = sub(p, tip);
        let h = w.dot(n);
        let q = along(w, n, -h);
        let rho = q.dot(q).sqrt();
        let drop = (c.corner - h).max(0.0);
        (0.0..=c.flute_len).contains(&h) && rho <= c.radius - c.corner + (c.corner * c.corner - drop * drop).max(0.0).sqrt()
    };
    let mut n = Point3::new(0.0, 0.0, 1.0);
    c.moves.iter().any(|m| {
        n = m.axis.and_then(pose).unwrap_or(n);
        m.kind != MoveKind::Rapid
            && m.segments3(1e-5).into_iter().any(|(a, b)| {
                let d = sub(b, a);
                let steps = (d.dot(d).sqrt() / 0.01).ceil().max(1.0) as usize;
                (0..=steps).any(|k| over(along(a, d, k as f64 / steps as f64), n))
            })
    })
}

/// Every point of the bar above its carved cell was really cut; how many
/// such points were read.
fn sound(tag: &str, f: &StockField, c: &PriorCut) -> usize {
    let mut read = 0;
    for i in 0..180 {
        for j in 0..40 {
            let (deg, v) = (2.0 * i as f64 + 0.03 * j as f64, -9.95 + 0.49 * j as f64);
            let m = at(f, deg, v);
            for k in 0..4 {
                let r = m + (BAR_R - m) * k as f64 / 3.0;
                if r > m + 1e-9 || (k == 0 && m < BAR_R - 1e-9) {
                    read += 1;
                    assert!(really_cut(c, gp(r + 1e-7, deg.to_radians(), v)), "{tag}: stock at radius {r} over the cell's {m} ({deg} deg, v {v})");
                }
            }
        }
    }
    read
}

#[test]
fn a_cell_is_lowered_only_where_the_real_tool_cut() {
    let tilted = {
        let s = 0.5f64.sqrt();
        let (a, b) = (Point3::new(10.0, -14.0, 3.0), Point3::new(10.0, 14.0, 3.0));
        vec![Move::new(MoveKind::Rapid, a, a, None).attach_axis(Some([s, 0.0, s])), feed(a, b, Some([s, 0.0, s]))]
    };
    let arc = {
        let (a, b) = (Point3::new(9.0, 0.0, 5.0), Point3::new(-9.0, 0.0, 5.0));
        let m = Move::new(MoveKind::Feed, a, b, Some(300.0)).with_arc(crate::geo2d::Point2::new(0.0, 0.0), true);
        vec![Move::new(MoveKind::Rapid, a, a, None), m]
    };
    for (tag, moves) in [("radial", slot(9.0, 0.0)), ("beside", slot(8.0, 5.0)), ("tilted", tilted), ("upright arc", arc)] {
        for (tool, corner) in [("flat", 0.0), ("bull", 1.0), ("ball", 4.0)] {
            let tag = format!("{tag}, {tool}");
            let c = cut(moves.clone(), 4.0, corner);
            let mut f = bar();
            assert_eq!(f.carve(std::slice::from_ref(&c), 100.0).expect("not cancelled"), 1, "{tag}: the cut must lower a cell");
            assert!(sound(&tag, &f, &c) > 100, "{tag}");
        }
    }
}

#[test]
fn the_slot_is_read_near_its_floor_and_a_ledge_stands() {
    let mut f = bar();
    // Two slots of 8 mm, their walls 1 mm apart about the azimuth 0.
    assert_eq!(f.carve(&[cut(slot(9.0, 4.5), 4.0, 0.0), cut(slot(9.0, -4.5), 4.0, 0.0)], 100.0), Ok(2));
    let floor = |deg: f64| at(&f, deg, 0.3) * deg.to_radians().cos();
    for deg in [-20.1, 20.1] {
        assert!((9.0..9.1).contains(&floor(deg)), "the slot's floor at {deg}: {}", floor(deg));
    }
    for deg in [-1.9, -0.1, 0.1, 1.9, 90.1] {
        assert!((at(&f, deg, 0.3) - BAR_R).abs() < 1e-9, "the ledge at {deg} stands");
    }
}

#[test]
fn what_does_not_surely_cut_lowers_nothing() {
    let slotted = slot(9.0, 0.0);
    let edit = |g: &dyn Fn(&mut Vec<Move>)| {
        let mut m = slotted.clone();
        g(&mut m);
        m
    };
    let flat = |m: Vec<Move>| cut(m, 4.0, 0.0);
    let a = Point3::new(9.0, 0.0, -14.0);
    let cases = [
        ("a rapid", flat(edit(&|m| (m[1].kind, m[1].feed) = (MoveKind::Rapid, None)))),
        ("a pose not known yet", flat(vec![feed(a, slotted[1].to, None), Move::new(MoveKind::Rapid, slotted[1].to, a, None).attach_axis(Some(UP_X))])),
        // Off the bar at both ends: only the way between them would cut.
        ("a move that turns", flat(edit(&|m| m[1].axis = Some([0.0, 1.0, 0.0])))),
        ("a stated C angle", flat(edit(&|m| m[1].rotary = Some(10.0)))),
        ("a gap before the move", flat(edit(&|m| m[0].to.z -= 1.0))),
        ("a first move", flat(slotted[1..].to_vec())),
        ("flutes that end under the skin", PriorCut { flute_len: 2.0, ..flat(slotted.clone()) }),
        ("a tool that is no size", PriorCut { radius: f64::NAN, ..flat(slotted.clone()) }),
        ("a corner over the radius", PriorCut { corner: 5.0, ..flat(slotted.clone()) }),
    ];
    let whole = bar();
    for (tag, c) in cases {
        let mut f = bar();
        assert_eq!(f.carve(&[c], 100.0), Ok(0), "{tag}");
        assert!(f.m == whole.m && f.top == whole.top, "{tag}");
    }
    let mut f = bar();
    assert_eq!(f.carve(&[flat(slotted)], 100.0), Ok(1), "the slot itself cuts");
}

#[test]
fn a_turning_move_counts_at_its_ends_only() {
    // A quarter turn about the bar in one move, the tip at radius 9.
    let (a, b) = (gp(9.0, 0.0, 0.0), gp(9.0, 0.25 * TAU, 0.0));
    let moves = vec![Move::new(MoveKind::Rapid, a, a, None).attach_axis(Some(UP_X)), feed(a, b, Some([0.0, 1.0, 0.0]))];
    let c = cut(moves, 4.0, 0.0);
    let mut f = bar();
    assert_eq!(f.carve(&[c], 100.0), Ok(1));
    for (deg, cuts) in [(0.1, true), (45.1, false), (90.1, true)] {
        assert_eq!(at(&f, deg, 0.1) < 9.1, cuts, "{deg} deg: {}", at(&f, deg, 0.1));
    }
}

#[test]
fn a_cell_is_never_read_deeper_than_the_reach() {
    let c = [cut(slot(9.0, 0.0), 4.0, 0.0)];
    for (reach, low) in [(1.0, 11.0), (2.5, 9.5)] {
        let mut f = bar();
        assert_eq!(f.carve(&c, reach), Ok(1));
        assert!((at(&f, 0.1, 0.3) - low).abs() < 1e-9, "reach {reach}: {}", at(&f, 0.1, 0.3));
    }
    for reach in [0.0, -1.0, f64::NAN] {
        let mut f = bar();
        assert_eq!(f.carve(&c, reach), Ok(0), "reach {reach}");
    }
}

#[test]
fn close_standing_tools_are_read_once_and_the_result_is_the_same_on_one_thread() {
    // Rings of 0.25 deg a move: far more ends than the cells can tell.
    let at = |k: usize| (gp(10.0, TAU * k as f64 / 1440.0, 0.0), k as f64 * TAU / 1440.0);
    let moves: Vec<Move> = (0..=1440).map(|k| feed(at(k.max(1) - 1).0, at(k).0, Some([at(k).1.cos(), at(k).1.sin(), 0.0]))).collect();
    let kept = motions(&moves, 0.5).len();
    assert!((120..=720).contains(&kept), "{kept} of 1441 ends kept");
    let c = [cut(moves, 4.0, 0.0)];
    let mut f = bar();
    assert_eq!(f.carve(&c, 100.0), Ok(1));
    for deg in 0..360 {
        assert!(at_ring(&f, deg) < 10.1, "{deg} deg: {}", at_ring(&f, deg));
    }
    let mut one = bar();
    let _task = crate::parallel::BatchScope::install();
    assert_eq!(one.carve(&c, 100.0), Ok(1));
    assert!(one.m == f.m, "one thread and many give the same envelope");
}

fn at_ring(f: &StockField, deg: i32) -> f64 {
    at(f, f64::from(deg) + 0.1, 0.1)
}

#[test]
fn a_posed_path_lowers_nothing_before_its_first_stated_pose() {
    // The feed would cut the bar if it were read upright; the pose comes
    // only after it, so what the machine did before is not known.
    let (a, b) = (Point3::new(9.0, 0.0, -14.0), Point3::new(9.0, 0.0, 14.0));
    let unknown = vec![Move::new(MoveKind::Rapid, a, a, None), feed(a, b, None), Move::new(MoveKind::Rapid, b, b, None).attach_axis(Some(UP_X))];
    let mut f = bar();
    assert_eq!(f.carve(&[cut(unknown.clone(), 4.0, 0.0)], 100.0), Ok(0));
    assert!(f.m == bar().m, "no cell is lowered");
    // The same moves with no pose stated anywhere are an upright path, and cut.
    let upright: Vec<Move> = unknown.into_iter().map(|m| Move { axis: None, ..m }).collect();
    assert_eq!(bar().carve(&[cut(upright, 4.0, 0.0)], 100.0), Ok(1));
}
