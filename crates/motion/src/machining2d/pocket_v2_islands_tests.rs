//! #7791: a V2 2D Pocket with islands. The planner reads its own moves; the
//! laws here read them on a stock that the test builds: nothing stands where
//! the tool can reach, each island and each wall is whole, and the entry is
//! one helix.
//!
//! Expected values come from the inputs: the stated outlines, a 6 mm tool, a
//! stepover of 1.2 mm and floors at Z -2 and Z -3.

use super::tests::{circle, params};
use super::*;
use crate::geo2d::Loop as Ring;
use crate::quality::{QualitySpec, measure, rest_area, stock_for};

/// A rectangle with its centre at (`x`, 0), half sizes `a` and `b`, and
/// corners of radius `c`.
fn block(x: f64, a: f64, b: f64, c: f64) -> Vec<Point2> {
    let mut out = vec![];
    for (sx, sy, from) in [(1.0, -1.0, -90.0_f64), (1.0, 1.0, 0.0), (-1.0, 1.0, 90.0), (-1.0, -1.0, 180.0)] {
        for i in 0..=16 {
            let t = (from + 90.0 * f64::from(i) / 16.0).to_radians();
            out.push(Point2::new(x + sx * (a - c) + c * t.cos(), sy * (b - c) + c * t.sin()));
        }
    }
    out
}

/// A rectangle about the origin with sharp corners, half sizes `a` and `b`.
fn square(a: f64, b: f64) -> Vec<Point2> {
    vec![Point2::new(-a, -b), Point2::new(a, -b), Point2::new(a, b), Point2::new(-a, b)]
}

fn pocket(outer: Vec<Point2>, islands: Vec<Vec<Point2>>) -> Region {
    let mut loops = vec![Ring::new(outer).expect("outer")];
    loops.extend(islands.into_iter().map(|i| Ring::new(i.into_iter().rev().collect()).expect("island")));
    Region::new(loops).expect("region")
}

fn fine() -> PocketParams {
    PocketParams { stepover: 1.2, ..params(PocketStrategy::Waterline) }
}

/// The laws on a stock of the test's own; `leave` is the stock to leave.
fn holds(name: &str, walls: &Region, p: &PocketParams) {
    let t0 = std::time::Instant::now();
    let path = pocket_v2(p, walls, &CornerRelief::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
    println!("{name}: {} moves, {:.1} s, {:?}", path.moves.len(), t0.elapsed().as_secs_f64(), path.notes);
    for w in path.moves.windows(2) {
        assert_eq!(w[0].to, w[1].from, "{name}: one chain");
    }
    // No rapid under the top of the stock but straight up.
    for m in path.moves.iter().filter(|m| m.kind == crate::cl::MoveKind::Rapid) {
        let up = m.to.z >= m.from.z && m.to.x == m.from.x && m.to.y == m.from.y;
        assert!(up || m.from.z.min(m.to.z) >= 0.0, "{name}: a rapid in the stock: {m:?}");
    }
    let spec = QualitySpec::new(6.0);
    let grid = 1.5 * spec.cell;
    let around = walls.offset(4.0).expect("around");
    let mut stock = stock_for(&around, 0.0, p.bottom_z, 6.0, &spec).expect("stock");
    // The walls and the islands, read half way down before and after the cut.
    let stands = around.difference(&walls.offset(grid - p.stock_to_leave).expect("walls")).expect("stands");
    let before = rest_area(&stock, &stands, -1.0).expect("before");
    assert!((before - stands.area()).abs() < 0.03 * stands.area(), "{name}: the stock has the walls and the islands");
    measure(&path, &mut stock, &spec).expect("cut");
    let reach = walls.offset(-p.stock_to_leave - 3.0).expect("in").offset(3.0 - grid).expect("out");
    assert_eq!(rest_area(&stock, &reach, p.bottom_z).expect("rest"), 0.0, "{name}: stock left");
    assert_eq!(rest_area(&stock, &stands, -1.0).expect("after"), before, "{name}: a wall or an island is cut");
}

#[test]
fn pockets_with_islands_are_cleared_and_each_island_stands() {
    let two = PocketParams { bottom_z: -3.0, ..fine() };
    let left = PocketParams { stock_to_leave: 0.3, ..fine() };
    let cases = [
        ("a round pocket with a pin in its middle", pocket(circle(0.0, 20.0), vec![circle(0.0, 4.0)]), fine()),
        ("a round pocket with a pin off its middle", pocket(circle(0.0, 20.0), vec![circle(3.0, 6.0)]), fine()),
        ("a block with a sharp block in it", pocket(block(0.0, 30.0, 20.0, 5.0), vec![square(7.5, 5.0)]), fine()),
        ("two pins", pocket(block(0.0, 40.0, 25.0, 5.0), vec![circle(-15.0, 6.0), circle(15.0, 6.0)]), fine()),
        ("a channel of 10 mm round a block", pocket(block(0.0, 30.0, 20.0, 5.0), vec![block(0.0, 20.0, 10.0, 2.0)]), fine()),
        ("a coarse step", pocket(circle(0.0, 20.0), vec![circle(3.0, 6.0)]), PocketParams { stepover: 2.4, ..fine() }),
        ("two levels", pocket(circle(0.0, 20.0), vec![circle(3.0, 6.0)]), two),
        ("stock to leave", pocket(circle(0.0, 20.0), vec![circle(3.0, 6.0)]), left),
    ];
    std::thread::scope(|t| {
        for (name, walls, p) in &cases {
            t.spawn(move || holds(name, walls, p));
        }
    });
}

#[test]
fn an_overlap_with_an_island_and_a_lost_circle_are_seen() {
    let walls = pocket(circle(0.0, 20.0), vec![circle(3.0, 6.0)]);
    let path = pocket_v2(&fine(), &walls, &CornerRelief::default()).expect("plans");
    let areas = islands::Areas::new(&walls, 3.0).expect("areas");
    islands_check::covers(&areas, &path, -2.0).expect("the whole path");
    // The island one millimetre larger than the one that was planned.
    let larger = islands::Areas::new(&pocket(circle(0.0, 20.0), vec![circle(3.0, 7.0)]), 3.0).expect("areas");
    let e = islands_check::covers(&larger, &path, -2.0).expect_err("cuts the island").to_string();
    assert!(e.contains("into a wall or an island"), "{e}");
}

/// What no circle clears in the limit is refused by name and place.
#[test]
fn a_channel_that_closes_and_a_sharp_corner_are_refused_by_name() {
    let refused = |walls: &Region| pocket_v2(&fine(), walls, &CornerRelief::default()).expect_err("refused").to_string();
    // 15 - 8 - 4 = 3 mm between the island and the wall, for a tool of 6 mm.
    let e = refused(&pocket(circle(0.0, 15.0), vec![circle(8.0, 4.0)]));
    assert!(e.contains("does not plan an island so near to a wall"), "{e}");
    // The tool takes more than the limit in the corner (#7792).
    let e = refused(&pocket(square(25.0, 18.0), vec![circle(0.0, 6.0)]));
    assert!(e.contains("the tool is engaged") && e.contains("near X") && e.contains("the lowest of the steps"), "{e}");
}

/// The planner reads each path before it gives it out: a path that is
/// spoiled between the plan and the proofs is refused.
#[test]
fn the_planner_refuses_a_path_that_a_proof_does_not_pass() {
    use crate::cl::{MoveKind, Toolpath};
    let walls = pocket(circle(0.0, 20.0), vec![circle(3.0, 6.0)]);
    let refused = |made: &dyn Fn(Toolpath) -> Toolpath| islands::judged(&fine(), &walls, made).expect_err("refused").to_string();
    // The last cuts are gone: the finish laps leave their allowance.
    let e = refused(&|mut t| {
        let n = t.moves.len();
        t.moves[n - 1 - n / 20..].iter_mut().for_each(|m| m.kind = MoveKind::Rapid);
        t
    });
    assert!(e.contains("of material at Z"), "{e}");
    // A straight cut through the island.
    let e = refused(&|mut t| {
        let k = t.moves.iter().rposition(|m| m.kind == MoveKind::Feed && m.arc.is_some()).expect("an arc");
        t.moves[k].arc = None;
        t.moves[k].to.x = 3.0;
        t.moves[k].to.y = 0.0;
        t
    });
    assert!(e.contains("into a wall or an island"), "{e}");
    // Each second circle is gone: the next one takes two steps.
    let e = refused(&|mut t| {
        let mut i = 0;
        t.moves.retain(|m| {
            i += 1;
            m.to.z > -2.0 + 1e-9 || m.from.z > -2.0 + 1e-9 || i % 24 > 12
        });
        t
    });
    assert!(e.contains("the tool is engaged") && e.contains("above the limit"), "{e}");
}
