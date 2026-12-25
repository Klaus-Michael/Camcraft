//! The carry through any turn (#5435) on main's carried-cut index (#7307):
//! a turned read meets every cut and pays for each, a slanted ray never
//! takes a level section's chord, the hull past the read's budget holds
//! the exact read, and a mirror is refused at any angle.
//! Provenance: our own made-up blocks, a slot, a plunge, an arc and the
//! issue's 60 x 60 x 20 block, checked against intersections worked out
//! here.

use std::sync::Arc;

use super::super::carried::CarriedStock;
use super::super::carry_exact::{Frame, READ_BUDGET};
use super::super::carry_history::Cut;
use super::super::carry_side::CarryTurn;
use super::super::cut::SimOp;
use super::super::dexel::Dexel;
use super::tests::{D30, about_x, feed, line_back, tilt};
use super::*;
use crate::cl::{ArcMove, Move};
use crate::geo2d::Point2;

/// A block on its floor, each pass cut by a flat end mill of radius `r`,
/// its cuts retained.
fn cut_block(lo: [f64; 2], hi: [f64; 3], cell: f64, passes: &[(&[Move], f64)]) -> Body {
    let dex = Dexel::block(lo[0], lo[1], hi[0], hi[1], hi[2], cell).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(dex, 0.0));
    for (moves, r) in passes {
        stock.simulate(&[SimOp { moves, radius: *r, ball: false, cone: None, corner: None }]).expect("cut");
    }
    stock.into_body().expect("column body")
}

/// A 40 x 30 x 20 block: a slot along X, a plunge and a short far cut.
fn three_cuts() -> Body {
    let slot = [feed((-5.0, 10.0, 14.0), (45.0, 10.0, 14.0))];
    let plunge = [feed((30.0, 22.0, 25.0), (30.0, 22.0, 8.0))];
    let far = [feed((4.0, 26.0, 19.0), (8.0, 26.0, 19.0))];
    cut_block([0.0, 0.0], [40.0, 30.0, 20.0], 1.0, &[(&slot, 2.0), (&plunge, 3.0), (&far, 1.0)])
}

/// Upright, the index reads a region only the cuts that can reach it.
/// Turned 30 degrees about X, a cut's reach runs off its signed
/// permutation, so it is open: every region reads every cut and pays for
/// each, and each column read through the index is the read of every cut.
#[test]
fn a_tilted_read_through_the_cut_index_meets_every_cut() {
    let body = three_cuts();
    let upright = body.dex.history.as_ref().expect("retained cuts");
    let n = upright.cuts.len();
    assert!(n >= 3, "{n} cuts");
    let near_plunge = upright.region_cut_ids(29.0, 31.0, 21.0, 23.0).len();
    assert!(near_plunge >= 1 && near_plunge < n, "upright, the plunge's region reads {near_plunge} of {n} cuts");
    let turn = tilt(about_x(D30), [0.0; 3]);
    let h = upright.turned(Frame::tilted(&turn));
    assert!(h.cuts.iter().all(|c| c.reach() == Cut::OPEN), "a tilted cut's reach is open");
    let every: Vec<usize> = (0..n).rev().collect();
    for (x0, x1, y0, y1) in [(29.0, 31.0, 0.0, 2.0), (-50.0, -40.0, -50.0, -40.0), (5.0, 5.0, 20.0, 20.0)] {
        assert_eq!(h.region_cut_ids(x0, x1, y0, y1), every, "the region {x0}..{x1} x {y0}..{y1} reads every cut");
    }
    let out = body.carry_tilted(&turn).expect("exact read");
    let mut read = 0;
    for iy in 0..out.dex.ny {
        for ix in 0..out.dex.nx {
            let (k, c) = (ix + iy * out.dex.nx, out.dex.center(ix, iy));
            let via = h.spans(c.x, c.y).expect("read through the index");
            assert_eq!(via, h.spans_among(c.x, c.y, None).expect("read of every cut"), "column ({ix}, {iy})");
            if let (Some(first), Some(last)) = (via.first(), via.last()) {
                read += 1;
                assert!(
                    (out.floor_at(k) - first.0).abs() <= 1e-9 && (out.dex.top_at(k) - last.1).abs() <= 1e-9,
                    "column ({ix}, {iy}) holds {}..{}, the index reads {}..{}",
                    out.floor_at(k),
                    out.dex.top_at(k),
                    first.0,
                    last.1
                );
            }
        }
    }
    assert!(read > 1000, "{read} columns hold material");
}

/// The distance in plan from `(x, y)` to the arc of radius 5 about
/// (15, 15) from bearing 0 to 180 degrees.
fn from_arc(x: f64, y: f64) -> f64 {
    let (u, v) = (x - 15.0, y - 15.0);
    if v >= 0.0 {
        (u.hypot(v) - 5.0).abs()
    } else {
        (u - 5.0).hypot(v).min((u + 5.0).hypot(v))
    }
}

/// A 30 x 30 x 10 block with a flat D4 arc cut 4 down round (15, 15),
/// turned 30 degrees about X: its level section's chord (#7363) holds
/// along a level ray only. A slanted line leaves the section's band, so
/// it is read by subdivision: every point under the arc's floor or clear
/// of its sweep stays material, and every point inside the sweep is cut.
#[test]
fn a_slanted_line_through_a_level_flat_arc_keeps_what_stands_under_it() {
    let mut arc = feed((20.0, 15.0, 6.0), (10.0, 15.0, 6.0));
    arc.arc = Some(ArcMove::xy(Point2::new(15.0, 15.0), true));
    let body = cut_block([0.0, 0.0], [30.0, 30.0, 10.0], 0.5, &[(&[arc], 2.0)]);
    let upright = body.dex.history.as_ref().expect("retained cuts");
    // Only a level flat arc piece has a section to read (#8026).
    let level_flat = |c: &Cut| c.level_flat_keep((0.0, 1.0), Point3::new(0.0, 0.0, 6.0), [1.0, 0.0, 0.0]).is_some();
    assert!(upright.cuts.iter().any(level_flat), "the arc reads as a level flat section");
    let (r, t) = (about_x(D30), [0.0; 3]);
    let h = upright.turned(Frame::tilted(&tilt(r, t)));
    let out = body.carry_tilted(&tilt(r, t)).expect("exact read");
    let m = 0.01;
    let (mut kept, mut cut) = (0, 0);
    for iy in (0..out.dex.ny).step_by(2) {
        for ix in (0..out.dex.nx).step_by(2) {
            let c = out.dex.center(ix, iy);
            let (a, d) = line_back(r, t, c.x, c.y);
            let got = h.spans(c.x, c.y).expect("read");
            let held = |s: f64| got.iter().any(|&(lo, hi)| lo - 1e-9 <= s && s <= hi + 1e-9);
            for i in -800..=800 {
                let s = f64::from(i) * 0.05;
                let p = [0, 1, 2].map(|j| a[j] + s * d[j]);
                let inside = (0..3).all(|j| p[j] > m && p[j] < [30.0, 30.0, 10.0][j] - m);
                if !inside {
                    continue;
                }
                let e = from_arc(p[0], p[1]);
                if p[2] < 6.0 - m || e > 2.0 + m {
                    kept += 1;
                    assert!(held(s), "column ({ix}, {iy}) drops material at {p:?}: {got:?}");
                } else if p[2] > 6.0 + m && e < 2.0 - m {
                    cut += 1;
                    assert!(!held(s), "column ({ix}, {iy}) keeps the cut at {p:?}: {got:?}");
                }
            }
        }
    }
    assert!(kept > 10_000 && cut > 500, "{kept} points kept, {cut} cut");
}

/// The issue's block (#5435): 60 x 60 x 20, its front half faced 1 down,
/// a hole plunged 12 deep, turned 30 degrees about X. The read of these
/// cuts is exact. Past the read's budget the same cuts take the column
/// hull, which fails closed: every column the exact read holds, the hull
/// holds at least as tall and as deep.
#[test]
fn past_its_budget_the_turned_read_takes_a_hull_never_smaller() {
    let face: Vec<Move> = (0..10).map(|i| f64::from(i) * 3.0 - 30.0).map(|y| feed((-35.0, y, 19.0), (35.0, y, 19.0))).collect();
    let hole = [feed((10.0, 10.0, 25.0), (10.0, 10.0, 8.0))];
    let body = cut_block([-30.0, -30.0], [30.0, 30.0, 20.0], 1.0, &[(&face, 2.0), (&hole, 3.0)]);
    let turn = tilt(about_x(D30), [0.0; 3]);
    assert!(body.exact_turned(Frame::tilted(&turn)).expect("retained cuts").is_ok(), "within its budget the read is exact");
    let exact = body.carry_tilted(&turn).expect("exact read");
    let mut over = body.clone();
    let h = Arc::make_mut(over.dex.history.as_mut().expect("retained cuts"));
    let cuts = h.cuts.clone();
    // The turned lattice is 60 x 62 columns: 3720 x (cuts + 1) reads pass 10 million.
    while h.cuts.len() <= 3_000 {
        h.cuts.extend(cuts.iter().cloned());
    }
    h.reach_cache.clear();
    assert_eq!(over.exact_turned(Frame::tilted(&turn)).expect("retained cuts").err().as_deref(), Some(READ_BUDGET));
    let carried = over.carry_tilted(&turn).expect("the column hull");
    let hull = over.column_tilted(&turn).expect("column hull");
    let columns = |b: &Body| {
        let n = b.dex.nx * b.dex.ny;
        ((b.dex.x0, b.dex.y0, b.dex.nx, b.dex.ny), (0..n).map(|k| (b.floor_at(k), b.dex.top_at(k))).collect::<Vec<_>>())
    };
    assert!(columns(&carried) == columns(&hull), "past its budget the carry is the column hull");
    assert_eq!(columns(&carried).0, columns(&exact).0, "one lattice");
    let tol = 0.0001 + 1e-9;
    let mut read = 0;
    for k in 0..exact.dex.nx * exact.dex.ny {
        if exact.empty_at(k) {
            continue;
        }
        read += 1;
        let (f, top) = (exact.floor_at(k), exact.dex.top_at(k));
        assert!(
            !carried.empty_at(k) && carried.floor_at(k) <= f + tol && top <= carried.dex.top_at(k) + tol,
            "column ({}, {}) holds {}..{} in the hull, {f}..{top} read exact",
            k % exact.dex.nx,
            k / exact.dex.nx,
            carried.floor_at(k),
            carried.dex.top_at(k)
        );
    }
    assert!(read > 3000, "{read} columns read");
    assert!(carried.volume() >= exact.volume(), "the hull holds {} against {}", carried.volume(), exact.volume());
}

/// No rigid re-clamp mirrors the part: a mirror is refused by name at a
/// quarter turn, side-on and at any tilt, so it never reaches a carry.
#[test]
fn a_mirror_is_refused_at_any_angle() {
    const MIRROR: &str = "the transform between the setups mirrors the part - no rigid re-clamp does that";
    let flip_x = |mut r: [[f64; 3]; 3]| {
        r[0] = r[0].map(|v| -v);
        r
    };
    for (name, deg) in [("upright", 0.0), ("a half turn", 180.0), ("side-on", 90.0), ("tilted", 30.0), ("tilted back", -55.0)] {
        let r = flip_x(about_x(f64::to_radians(deg)));
        let err = CarryTurn::from_matrix(r, [1.0, 2.0, 3.0]).expect_err(name);
        assert_eq!(err, MIRROR, "{name}");
    }
    assert_eq!(TiltTurn::from_matrix(flip_x(about_x(D30)), [0.0; 3]).expect_err("a mirror"), MIRROR);
}

/// An upright bar D20 x 20 under a compound turn (25 degrees about X,
/// then 10 about Y): a vertical line's plan runs across both old axes, so
/// its way in and out through the round wall is the line-circle
/// quadratic, checked against the one worked out here.
#[test]
fn a_line_slanted_across_both_axes_reads_the_bar_wall() {
    use super::super::carry_history::History;
    let (sy, cy) = 10f64.to_radians().sin_cos();
    let y = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let x = about_x(25f64.to_radians());
    let r: [[f64; 3]; 3] = [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| y[i][k] * x[k][j]).sum()));
    let t = [1.0, -2.0, 0.5];
    let mut h = History::block(-10.0, -10.0, 10.0, 10.0, 20.0, 1.0);
    h.lo.z = 0.0;
    h.cylinder = Some((0.0, 0.0, 10.0));
    let h = h.turned(Frame::tilted(&tilt(r, t)));
    let mut crossed = 0;
    for (px, py) in [(3.0, 4.0), (0.0, -5.0), (6.0, 12.0), (9.0, 2.0), (-7.0, 6.0), (2.0, 9.5)] {
        let (a, d) = line_back(r, t, px, py);
        assert!(d[0].abs() > 0.1 && d[1].abs() > 0.1, "the line runs across both axes: {d:?}");
        let (qa, qb, qc) = (d[0] * d[0] + d[1] * d[1], 2.0 * (a[0] * d[0] + a[1] * d[1]), a[0] * a[0] + a[1] * a[1] - 100.0);
        let disc = qb * qb - 4.0 * qa * qc;
        let wall = (disc >= 0.0).then(|| ((-qb - disc.sqrt()) / (2.0 * qa), (-qb + disc.sqrt()) / (2.0 * qa)));
        // The block's slab along the line, by hand.
        let (mut enter, mut exit) = (f64::NEG_INFINITY, f64::INFINITY);
        for (i, (lo, hi)) in [(-10.0, 10.0), (-10.0, 10.0), (0.0, 20.0)].into_iter().enumerate() {
            let (u, v) = ((lo - a[i]) / d[i], (hi - a[i]) / d[i]);
            enter = enter.max(u.min(v));
            exit = exit.min(u.max(v));
        }
        let want: Vec<(f64, f64)> = match wall {
            Some(w) if w.0.max(enter) < w.1.min(exit) => vec![(w.0.max(enter), w.1.min(exit))],
            _ => Vec::new(),
        };
        crossed += usize::from(want.first().is_some_and(|s| s.0 > enter + 1e-6 || s.1 < exit - 1e-6));
        let got = h.spans(px, py).expect("read");
        let close = got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| (g.0 - w.0).abs() <= 1e-9 && (g.1 - w.1).abs() <= 1e-9);
        assert!(close, "({px}, {py}) reads {got:?}, the bar holds {want:?}");
    }
    assert!(crossed >= 2, "{crossed} lines pass through the round wall");
}

/// Material never comes back across a quarter turn either: a hole drilled
/// before a 30 degree tilt whose read takes the column hull, then a
/// quarter turn about Z, is open when one turn brings the part home - the
/// quarter turn carries what the body remembers.
#[test]
fn a_hole_stays_open_through_a_tilt_and_a_quarter_turn_home() {
    let mut body = cut_block([0.0, 0.0], [20.0, 12.0, 10.0], 0.5, &[(&[feed((10.0, 6.0, 12.0), (10.0, 6.0, 4.0))], 2.0)]);
    body.dex.history = None;
    let z90 = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let x30 = about_x(D30);
    let turn = |r: [[f64; 3]; 3]| CarryTurn::from_matrix(r, [0.0; 3]).expect("a rigid turn");
    // Home: (z90 x30)^-1 = x30^T z90^T.
    let home_r: [[f64; 3]; 3] = [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| x30[k][i] * z90[j][k]).sum()));
    assert!(matches!(turn(z90), CarryTurn::Lattice(_)) && matches!(turn(home_r), CarryTurn::Tilted(_)));
    let home = CarriedStock::Column(body)
        .carry_through(&turn(x30))
        .and_then(|s| s.carry_through(&turn(z90)))
        .and_then(|s| s.carry_through(&turn(home_r)))
        .expect("carried home")
        .into_body()
        .expect("column body");
    let d = &home.dex;
    let top = |x: f64, y: f64| {
        let k = d.col(Point2::new(x, y)).expect("on the lattice");
        if home.empty_at(k) { f64::NEG_INFINITY } else { d.top_at(k) }
    };
    for (x, y) in [(10.25, 6.25), (9.25, 5.25), (10.75, 6.75)] {
        assert!(top(x, y) <= 4.0 + 1e-6, "the hole is filled at ({x}, {y}): top {}", top(x, y));
    }
    for (x, y) in [(3.25, 3.25), (16.75, 9.25), (5.25, 6.25)] {
        assert!(top(x, y) >= 10.0 - 1e-6, "the block lost material at ({x}, {y}): top {}", top(x, y));
    }
}

/// The exact read stands on the stock box turned through all eight of its
/// corners: under a compound turn (25 degrees about X, then 10 about Y)
/// the new height axis leans on all three old axes, and the read's stock
/// top is the highest turned corner.
#[test]
fn the_turned_box_takes_all_eight_corners() {
    let body = cut_block([0.0, 0.0], [20.0, 12.0, 10.0], 0.5, &[(&[feed((10.0, 6.0, 12.0), (10.0, 6.0, 8.0))], 2.0)]);
    let (sy, cy) = 10f64.to_radians().sin_cos();
    let y = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let x = about_x(25f64.to_radians());
    let r: [[f64; 3]; 3] = [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| y[i][k] * x[k][j]).sum()));
    let turn = tilt(r, [3.0, -2.0, 1.5]);
    let out = body.carry_tilted(&turn).expect("exact read");
    let top = (0..8)
        .map(|i| turn.apply(Point3::new([0.0, 20.0][i & 1], [0.0, 12.0][(i >> 1) & 1], [0.0, 10.0][(i >> 2) & 1])).z)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!((out.dex.stock_z - top).abs() < 1e-9, "the read's stock top {} against the turned box's {top}", out.dex.stock_z);
}
