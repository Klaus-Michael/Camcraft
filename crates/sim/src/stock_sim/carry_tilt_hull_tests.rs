//! The carry through any turn (#5435): the column hull, taken where the
//! exact read cannot be (no retained cuts, past its budgets, a stock mesh),
//! checked against the exact read and the turned box; and a hole drilled
//! before a tilt, open when the part tilts back.
//! Provenance: our own made-up blocks, pockets and walls.

use std::sync::Arc;

use super::super::carried::CarriedStock;
use super::super::carry_exact::{Frame, READ_BUDGET};
use super::super::carry_history::{History, SLANTED_MESH};
use super::super::carry_side::CarryTurn;
use super::super::cut::SimOp;
use super::super::dexel::Dexel;
use super::tests::{D30, about_x, box_facets, feed, line_back, tilt};
use super::*;
use crate::cl::Move;
use crate::fixture_mesh::FixtureMesh;

fn about_y(a: f64) -> [[f64; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

/// `a b`: turn by `b`, then by `a`.
fn times(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

/// 25 degrees about X, then 10 about Y, and a shift.
fn compound() -> ([[f64; 3]; 3], [f64; 3]) {
    (times(about_y(10f64.to_radians()), about_x(25f64.to_radians())), [3.0, -2.0, 1.5])
}

/// The box `lo..hi` turned: the bounds of its eight corners.
fn turned_box(turn: &TiltTurn, lo: [f64; 3], hi: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let (mut a, mut b) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for i in 0..8 {
        let pick = |bit: usize, j: usize| if i & bit == 0 { lo[j] } else { hi[j] };
        let p = turn.apply(Point3::new(pick(1, 0), pick(2, 1), pick(4, 2)));
        for (j, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            a[j] = a[j].min(v);
            b[j] = b[j].max(v);
        }
    }
    (a, b)
}

/// A 20 x 12 x 10 block of `cell` columns, each pass cut by a flat 4 mm
/// end mill, its cuts retained.
fn cut_block(cell: f64, passes: &[&[Move]]) -> Body {
    let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, cell).expect("block"), 0.0));
    for moves in passes {
        stock.simulate(&[SimOp { moves, radius: 2.0, ball: false, cone: None, corner: None }]).expect("cut");
    }
    stock.into_body().expect("column body")
}

/// An L pocket 4 deep, its ends round.
fn pocket() -> [Move; 2] {
    [feed((5.0, 4.0, 6.0), (5.0, 8.0, 6.0)), feed((5.0, 8.0, 6.0), (14.0, 8.0, 6.0))]
}

/// The block with the L pocket and a step 3 down along its front.
fn pocketed() -> Body {
    cut_block(0.5, &[&pocket(), &[feed((-5.0, 0.0, 7.0), (25.0, 0.0, 7.0))]])
}

fn bare(mut body: Body) -> Body {
    body.dex.history = None;
    body
}

/// Along every new column's centre line, each point inside an old
/// column's prism (its cell, floor to top) lies between the new floor
/// and top: the hull holds what the columns hold.
#[test]
fn hull_never_smaller() {
    let body = bare(pocketed());
    let (r, t) = compound();
    let out = body.carry_tilted(&tilt(r, t)).expect("column hull");
    let d = &body.dex;
    let held = |q: [f64; 3]| {
        let (fx, fy) = ((q[0] - d.x0) / d.cell, (q[1] - d.y0) / d.cell);
        if fx < 0.0 || fy < 0.0 || fx >= d.nx as f64 || fy >= d.ny as f64 {
            return false;
        }
        let k = fx as usize + fy as usize * d.nx;
        !body.empty_at(k) && body.floor_at(k) <= q[2] && q[2] <= d.top_at(k)
    };
    let (lo, hi) = turned_box(&tilt(r, t), [0.0; 3], [20.0, 12.0, 10.0]);
    let step = d.cell / 32.0;
    let steps = ((hi[2] - lo[2] + 2.0 * d.cell) / step) as usize;
    let mut points = 0;
    for iy in 0..out.dex.ny {
        for ix in 0..out.dex.nx {
            let (k, c) = (ix + iy * out.dex.nx, out.dex.center(ix, iy));
            let (a, dir) = line_back(r, t, c.x, c.y);
            for i in 0..=steps {
                let s = lo[2] - d.cell + i as f64 * step;
                if held([0, 1, 2].map(|j| a[j] + s * dir[j])) {
                    points += 1;
                    assert!(
                        out.floor_at(k) - 1e-9 <= s && s <= out.dex.top_at(k) + 1e-9,
                        "column ({ix}, {iy}) holds {}..{}, material stands at {s}",
                        out.floor_at(k),
                        out.dex.top_at(k)
                    );
                }
            }
        }
    }
    assert!(points > 100_000, "{points} points held");
}

/// A face level in the old frame lands exact: the block's bottom and
/// top, turned 20 degrees about X, read as their planes wherever a
/// column's centre line meets them inside the block.
#[test]
fn level_face_lands_exact() {
    let body = bare(Body::on_floor(Dexel::block(0.0, 0.0, 30.0, 24.0, 12.0, 1.0).expect("block"), 0.0));
    let (a20, t) = (20f64.to_radians(), [4.0, -6.0, 2.5]);
    let r = about_x(a20);
    let out = body.carry_tilted(&tilt(r, t)).expect("column hull");
    let (mut floors, mut tops) = (0, 0);
    for iy in 0..out.dex.ny {
        for ix in 0..out.dex.nx {
            let (k, c) = (ix + iy * out.dex.nx, out.dex.center(ix, iy));
            let (a, d) = line_back(r, t, c.x, c.y);
            for (h, got) in [(0.0, out.floor_at(k)), (12.0, out.dex.top_at(k))] {
                let s = (h - a[2]) / d[2];
                let (x, y) = (a[0] + s * d[0], a[1] + s * d[1]);
                if (1.0..=29.0).contains(&x) && (1.0..=23.0).contains(&y) {
                    // The plane z = h turned about X: z' = tz + h / cos + tan (y' - ty).
                    let want = t[2] + h / a20.cos() + a20.tan() * (c.y - t[1]);
                    assert!((got - want).abs() <= 1e-9, "column ({ix}, {iy}) reads {got} on the face at {want}");
                    if h == 0.0 {
                        floors += 1;
                    } else {
                        tops += 1;
                    }
                }
            }
        }
    }
    assert!(floors > 300 && tops > 300, "{floors} floors and {tops} tops on the faces");
}

#[test]
fn turned_body_stays_in_its_box() {
    let body = bare(pocketed());
    let turn = tilt(compound().0, compound().1);
    let out = body.carry_tilted(&turn).expect("column hull");
    let (lo, hi) = turned_box(&turn, [0.0; 3], [20.0, 12.0, 10.0]);
    let cell = out.dex.cell;
    assert_eq!(cell, body.dex.cell);
    let mut full = 0;
    for iy in 0..out.dex.ny {
        for ix in 0..out.dex.nx {
            let k = ix + iy * out.dex.nx;
            if out.empty_at(k) {
                continue;
            }
            full += 1;
            let c = out.dex.center(ix, iy);
            let (f, t) = (out.floor_at(k), out.dex.top_at(k));
            assert!(
                c.x - cell / 2.0 >= lo[0] - cell
                    && c.x + cell / 2.0 <= hi[0] + cell
                    && c.y - cell / 2.0 >= lo[1] - cell
                    && c.y + cell / 2.0 <= hi[1] + cell
                    && f >= lo[2] - cell
                    && t <= hi[2] + cell,
                "column ({ix}, {iy}) at {c:?} holds {f}..{t}, the turned box {lo:?}..{hi:?}"
            );
        }
    }
    assert!(full > 500, "{full} columns hold material");
}

/// A body whose tilted lattice would pass the per-axis limit is refused
/// by name on both paths, never allocated.
#[test]
fn too_tall_refused_by_name() {
    let body = Body::on_floor(Dexel::block(0.0, 0.0, 4.0, 4.0, 10_000.0, 1.0).expect("block"), 0.0);
    let turn = tilt(about_x(D30), [0.0; 3]);
    let exact = body.carry_tilted(&turn).expect_err("too tall to read");
    assert!(exact.contains("4096 cells"), "{exact}");
    let hull = bare(body).carry_tilted(&turn).expect_err("too tall for the hull");
    assert!(hull.contains("4096 cells"), "{hull}");
}

/// An exact read that cannot finish - its budget spent, or a stock mesh
/// it cannot read along a slanted line - takes the column hull.
#[test]
fn spent_budget_takes_the_hull() {
    let turn = tilt(about_x(D30), [0.0; 3]);
    let body = pocketed();
    let hull = bare(body.clone()).carry_tilted(&turn).expect("column hull");
    let mut over = body.clone();
    let h = Arc::make_mut(over.dex.history.as_mut().expect("retained cuts"));
    let cuts = h.cuts.clone();
    // The tilted lattice is 40 x 31 columns: 1240 x (cuts + 1) reads must pass 10 million.
    while h.cuts.len() <= 20_000 {
        h.cuts.extend(cuts.iter().cloned());
    }
    assert_eq!(over.exact_turned(Frame::tilted(&turn)).expect("retained cuts").err().as_deref(), Some(READ_BUDGET));
    let mesh = Arc::new(FixtureMesh::build(&box_facets([0.0; 3], [20.0, 12.0, 10.0])).expect("a closed box"));
    let mut meshed = bare(body);
    meshed.dex.history =
        Some(Arc::new(History::with_mesh(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 12.0, 10.0), 0.5, mesh)));
    assert_eq!(meshed.exact_turned(Frame::tilted(&turn)).expect("a stock mesh").err().as_deref(), Some(SLANTED_MESH));
    for (name, body) in [("spent budget", over), ("stock mesh", meshed)] {
        let carried = body.carry_tilted(&turn).unwrap_or_else(|e| panic!("{name}: the column hull, not {e}"));
        assert_eq!((carried.dex.nx, carried.dex.ny), (hull.dex.nx, hull.dex.ny), "{name}");
        assert!((carried.volume() - hull.volume()).abs() < 1e-9, "{name}: {} against {}", carried.volume(), hull.volume());
    }
}

/// A 20 x 12 x 10 block, 1 mm cells, with a slot cut 5 down whose near
/// wall stands 0.4 past a cell edge, between a full column's centre and a
/// cut one's (#5435 review): along Y the wall is at x 10.4, along X at y 6.4.
fn walled(along_x: bool) -> Body {
    let slot = if along_x { feed((-5.0, 8.4, 5.0), (25.0, 8.4, 5.0)) } else { feed((12.4, -5.0, 5.0), (12.4, 17.0, 5.0)) };
    cut_block(1.0, &[&[slot]])
}

/// Along every new column's centre line the hull holds what the exact
/// read of the same cuts holds: a wall whose real face stands between two
/// column centres, turned about Z and tilted about X, and the L pocket's
/// round ends and inside corner under the compound turn. The exact read
/// may sit up to its ray step (0.0001) outside the face. A feather
/// thinner than a cell between two cut centres is below the grid, as
/// before the turn: the pocketed block's step meets the pocket's round end
/// in such a cusp, so it is not judged here.
#[test]
fn hull_holds_the_exact_read() {
    let about_z = |a: f64| {
        let (s, c) = a.sin_cos();
        [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
    };
    let tol = 0.0001 + 1e-9;
    for (name, body, (r, t)) in [
        ("the wall along Y turned 30 about Z", walled(false), (about_z(D30), [2.0, -1.0, 0.0])),
        ("the wall along X tilted 30 about X", walled(true), (about_x(D30), [0.0, 0.0, 3.0])),
        ("the L pocket under the compound turn", cut_block(0.5, &[&pocket()]), compound()),
    ] {
        let turn = tilt(r, t);
        let exact = body.carry_tilted(&turn).expect("exact read");
        let hull = bare(body).carry_tilted(&turn).expect("column hull");
        let lattice = |b: &Body| (b.dex.x0, b.dex.y0, b.dex.nx, b.dex.ny);
        assert_eq!(lattice(&exact), lattice(&hull), "{name}: one lattice");
        let mut read = 0;
        for k in 0..exact.dex.nx * exact.dex.ny {
            if exact.empty_at(k) {
                continue;
            }
            read += 1;
            let (f, top) = (exact.floor_at(k), exact.dex.top_at(k));
            assert!(
                !hull.empty_at(k) && hull.floor_at(k) <= f + tol && top <= hull.dex.top_at(k) + tol,
                "{name}: column ({}, {}) holds {}..{} in the hull, {f}..{top} read exact",
                k % exact.dex.nx,
                k / exact.dex.nx,
                hull.floor_at(k),
                hull.dex.top_at(k)
            );
        }
        assert!(read > 200, "{name}: {read} columns read");
    }
}

/// Material never comes back through tilted turns either: a hole drilled
/// before a 30 degree tilt whose read takes the column hull is open when
/// the part tilts back, and the block beside it stands whole.
#[test]
fn a_hole_drilled_before_a_tilt_is_open_when_the_part_tilts_back() {
    let body = bare(cut_block(0.5, &[&[feed((10.0, 6.0, 12.0), (10.0, 6.0, 4.0))]]));
    let there = CarriedStock::Column(body).carry_through(&CarryTurn::Tilted(tilt(about_x(D30), [0.0; 3]))).expect("tilted");
    let home = there
        .carry_through(&CarryTurn::Tilted(tilt(about_x(-D30), [0.0; 3])))
        .expect("tilted back")
        .into_body()
        .expect("column body");
    let d = &home.dex;
    let top = |x: f64, y: f64| {
        let k = d.col(crate::geo2d::Point2::new(x, y)).expect("on the lattice");
        if home.empty_at(k) { f64::NEG_INFINITY } else { d.top_at(k) }
    };
    for (x, y) in [(10.25, 6.25), (9.25, 5.25), (10.75, 6.75)] {
        assert!(top(x, y) <= 4.0 + 1e-9, "the hole is filled at ({x}, {y}): top {}", top(x, y));
    }
    for (x, y) in [(3.25, 3.25), (16.75, 9.25), (5.25, 6.25)] {
        assert!(top(x, y) >= 10.0 - 1e-9, "the block lost material at ({x}, {y}): top {}", top(x, y));
    }
}
