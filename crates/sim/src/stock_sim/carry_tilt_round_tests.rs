//! The carry through a tilt and back (#5435): the body that comes home
//! from a turn by any angle is never smaller than the real one - checked
//! along every column's centre line against a block worked out here, a
//! slot, a pocket plunge and a deep hole in it, at every angle a fixture
//! sets about X and about Y and at two cell sizes. Main's side-on round
//! trips are held to the same line.
//! Provenance: our own made-up block, after the pre-review probe on #8297.

use super::super::carried::CarriedStock;
use super::super::carry_side::CarryTurn;
use super::super::cut::SimOp;
use super::super::dexel::Dexel;
use super::tests::{about_x, feed};
use super::*;

type Turn = ([[f64; 3]; 3], [f64; 3]);

fn about_y(a: f64) -> [[f64; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

/// The turn that undoes `(r, t)`: `p = r^T (p' - t)`.
fn back((r, t): Turn) -> Turn {
    let rt = [0, 1, 2].map(|i| [0, 1, 2].map(|j| r[j][i]));
    (rt, [0, 1, 2].map(|i| -(rt[i][0] * t[0] + rt[i][1] * t[1] + rt[i][2] * t[2])))
}

/// How far `p` stands inside the material (negative: outside): the
/// 40 x 30 x 20 block less a 4 wide slot along X down to 14, a 6 wide
/// plunge down to 8 and a 4 wide hole down to 2.
fn margin(p: [f64; 3]) -> f64 {
    let block = [p[0], 40.0 - p[0], p[1], 30.0 - p[1], p[2], 20.0 - p[2]].into_iter().fold(f64::INFINITY, f64::min);
    let slot = ((p[1] - 10.0).abs() - 2.0).max(14.0 - p[2]);
    let pocket = ((p[0] - 30.0).hypot(p[1] - 22.0) - 3.0).max(8.0 - p[2]);
    let hole = ((p[0] - 10.0).hypot(p[1] - 22.0) - 2.0).max(2.0 - p[2]);
    block.min(slot).min(pocket).min(hole)
}

/// That block in `cell` columns, its cuts retained.
fn cut_block(cell: f64) -> CarriedStock {
    let dex = Dexel::block(0.0, 0.0, 40.0, 30.0, 20.0, cell).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(dex, 0.0));
    let slot = [feed((-5.0, 10.0, 14.0), (45.0, 10.0, 14.0))];
    let pocket = [feed((30.0, 22.0, 25.0), (30.0, 22.0, 8.0))];
    let hole = [feed((10.0, 22.0, 25.0), (10.0, 22.0, 2.0))];
    for (moves, radius) in [(&slot[..], 2.0), (&pocket[..], 3.0), (&hole[..], 2.0)] {
        stock.simulate(&[SimOp { moves, radius, ball: false, cone: None, corner: None }]).expect("cut");
    }
    stock
}

/// Through `there`, then back home.
fn round_trip(cell: f64, there: Turn) -> Body {
    let mut stock = cut_block(cell);
    for (r, t) in [there, back(there)] {
        stock = stock.carry_through(&CarryTurn::from_matrix(r, t).expect("rigid")).expect("carried");
    }
    stock.into_body().expect("column body")
}

/// Along every column's centre line, 0.05 apart: the points more than
/// 0.01 inside the material the body does not hold, the first of them,
/// and how far the body reaches past the uncut block's box at most (its
/// top over the block's top, its floor under the block's floor, a column
/// that holds material outside the block's plan).
fn short(home: &Body) -> (usize, String, f64) {
    let d = &home.dex;
    let (mut bad, mut first, mut over) = (0, String::new(), 0.0f64);
    for k in 0..d.nx * d.ny {
        let c = d.center(k % d.nx, k / d.nx);
        let (floor, top) = if home.empty_at(k) { (f64::INFINITY, f64::NEG_INFINITY) } else { (home.floor_at(k), d.top_at(k)) };
        for i in -20..=440 {
            let z = f64::from(i) * 0.05;
            if margin([c.x, c.y, z]) <= 0.01 {
                continue;
            }
            if !(floor - 1e-9 <= z && z <= top + 1e-9) {
                bad += 1;
                if first.is_empty() {
                    first = format!("({:.2}, {:.2}) z {z:.2}: body {floor:.3}..{top:.3}", c.x, c.y);
                }
            }
        }
        if floor <= top {
            let out = (-c.x).max(c.x - 40.0).max(-c.y).max(c.y - 30.0).max(0.0);
            over = over.max(top - 20.0).max(-floor).max(out);
        }
    }
    (bad, first, over)
}

/// Every angle about one axis, there and back, at cells 1 and 0.5.
fn never_smaller(about: fn(f64) -> [[f64; 3]; 3], angles: &[f64]) {
    let mut fails = String::new();
    for cell in [1.0, 0.5] {
        for &deg in angles {
            let home = round_trip(cell, (about(deg.to_radians()), [5.0, -3.0, 2.0]));
            let (bad, first, over) = short(&home);
            println!("cell {cell}, {deg} degrees: {bad} short, reaches {over:.3} past the material");
            if bad > 0 {
                fails += &format!("cell {cell}, {deg} degrees and back: {bad} points short, first {first}\n");
            }
        }
    }
    assert!(fails.is_empty(), "the body came home smaller than the block:\n{fails}");
}

/// A trunnion's tilt about X and back: the slot walls, the plunge's rim
/// and the block's edges all come home whole.
#[test]
fn a_tilt_about_x_and_back_is_never_smaller() {
    never_smaller(about_x, &[30.0, 45.0, 60.0, 75.0]);
}

/// The same about Y: the floor at the corners stays down.
#[test]
fn a_tilt_about_y_and_back_is_never_smaller() {
    never_smaller(about_y, &[30.0, 45.0, 60.0, 75.0]);
}

/// Main's side-on carry, on its side and back, stays as it was: nothing
/// short.
#[test]
fn a_quarter_turn_on_its_side_and_back_is_never_smaller() {
    never_smaller(about_x, &[90.0, -90.0]);
    never_smaller(about_y, &[90.0]);
}

/// The column hull alone, read from the tilted body back to level with
/// no kept body to clip under (a return that is no lattice turn of home,
/// turned back and by 15 degrees in plan, has none): it reaches the faces
/// that slant between the tilted columns' centres at a rim.
#[test]
fn the_column_hull_home_from_a_tilt_is_never_smaller() {
    let mut fails = String::new();
    for (about, axis) in [(about_x as fn(f64) -> [[f64; 3]; 3], "X"), (about_y, "Y")] {
        for cell in [1.0, 0.5] {
            for deg in [30.0, 45.0, 60.0, 75.0] {
                let there = (about(f64::to_radians(deg)), [5.0, -3.0, 2.0]);
                let turn = CarryTurn::from_matrix(there.0, there.1).expect("rigid");
                let tilted = cut_block(cell).carry_through(&turn).expect("tilted").into_body().expect("column body");
                let (r, t) = back(there);
                let home = tilted.column_tilted(&TiltTurn::from_matrix(r, t).expect("rigid")).expect("hull");
                let (bad, first, over) = short(&home);
                println!("hull: cell {cell}, {deg} degrees about {axis}: {bad} short, reaches {over:.3} past the material");
                if bad > 0 {
                    fails += &format!("cell {cell}, {deg} about {axis}: {bad} points short, first {first}\n");
                }
            }
        }
    }
    assert!(fails.is_empty(), "the hull came home smaller than the block:\n{fails}");
}

/// `a`, then `b`.
fn then(a: Turn, b: Turn) -> Turn {
    let r = [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| b.0[i][k] * a.0[k][j]).sum()));
    (r, [0, 1, 2].map(|i| (0..3).map(|k| b.0[i][k] * a.1[k]).sum::<f64>() + b.1[i]))
}

/// A turn by `deg` about `axis`.
fn about(axis: [f64; 3], deg: f64) -> [[f64; 3]; 3] {
    let n = axis.iter().map(|v| v * v).sum::<f64>().sqrt();
    let [x, y, z] = axis.map(|v| v / n);
    let (s, c) = deg.to_radians().sin_cos();
    let k = 1.0 - c;
    [
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ]
}

/// Along every column's centre line of `body`, which `frame` turns the
/// block into, 0.05 apart: the points more than 0.01 inside the material
/// the body does not hold, and the first of them.
fn short_in(body: &Body, frame: Turn) -> (usize, String) {
    let (r, t) = back(frame);
    let d = &body.dex;
    let (mut bad, mut first) = (0, String::new());
    for k in 0..d.nx * d.ny {
        let c = d.center(k % d.nx, k / d.nx);
        let (floor, top) = if body.empty_at(k) { (f64::INFINITY, f64::NEG_INFINITY) } else { (body.floor_at(k), d.top_at(k)) };
        // The column's line in the block's frame: `a + s r e_z`.
        let a = [0, 1, 2].map(|i| r[i][0] * c.x + r[i][1] * c.y + t[i]);
        for i in -1200..=1200 {
            let s = f64::from(i) * 0.05;
            if margin([0, 1, 2].map(|j| a[j] + s * r[j][2])) > 0.01 && !(floor - 1e-9 <= s && s <= top + 1e-9) {
                bad += 1;
                if first.is_empty() {
                    first = format!("({:.2}, {:.2}) s {s:.2}: body {floor:.3}..{top:.3}", c.x, c.y);
                }
            }
        }
    }
    (bad, first)
}

/// Each sequence of turns, at cells 1 and 0.5, judged in the frame it
/// ends in: nothing short.
fn sequences_never_smaller(seqs: &[(&str, Vec<Turn>)]) {
    let mut fails = String::new();
    for cell in [1.0, 0.5] {
        for (name, seq) in seqs {
            let mut stock = cut_block(cell);
            let mut frame = (about([0.0, 0.0, 1.0], 0.0), [0.0; 3]);
            for &(r, t) in seq {
                stock = stock.carry_through(&CarryTurn::from_matrix(r, t).expect("rigid")).expect("carried");
                frame = then(frame, (r, t));
            }
            let (bad, first) = short_in(&stock.into_body().expect("column body"), frame);
            println!("cell {cell}, {name}: {bad} short");
            if bad > 0 {
                fails += &format!("cell {cell}, {name}: {bad} points short, first {first}\n");
            }
        }
    }
    assert!(fails.is_empty(), "the body came through smaller than the block:\n{fails}");
}

/// Tilted, home, tilted again: the second tilt reads the body the memory
/// clip brought home, so a clip that lets a top or a floor in past what
/// the overlapped read holds leaves the tilted body short at the walls.
#[test]
fn a_tilt_back_and_the_same_tilt_again_is_never_smaller() {
    let x30 = (about_x(30f64.to_radians()), [5.0, -3.0, 2.0]);
    sequences_never_smaller(&[("30X, back, 30X", vec![x30, back(x30), x30])]);
}

/// The same round trip twice, and a tilt, a quarter turn on its side,
/// then home: each return is clipped under the kept bodies again.
#[test]
fn repeated_and_chained_round_trips_are_never_smaller() {
    let y60 = (about_y(60f64.to_radians()), [5.0, -3.0, 2.0]);
    let c45 = (about([1.0, 2.0, 3.0], 45.0), [0.4, -1.1, 0.7]);
    let x30 = (about_x(30f64.to_radians()), [5.0, -3.0, 2.0]);
    let side = (about_x(90f64.to_radians()), [0.0, 0.0, 1.0]);
    sequences_never_smaller(&[
        ("60Y and back, twice", vec![y60, back(y60), y60, back(y60)]),
        ("compound 45 and back, twice", vec![c45, back(c45), c45, back(c45)]),
        ("30X, side, back", vec![x30, side, back(then(x30, side))]),
    ]);
}
