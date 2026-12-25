//! The carry through any turn (#5435): the exact read along slanted
//! lines, and each ray read it leans on, checked against intersections
//! worked out here.
//! Provenance: our own made-up blocks, a slot, a bar and a clip grid.

use std::sync::Arc;

use super::super::carried::CarriedStock;
use super::super::carry_exact::Frame;
use super::super::carry_history::{History, SLANTED_MESH};
use super::super::carry_side::CarryTurn;
use super::super::cut::SimOp;
use super::super::dexel::Dexel;
use super::super::field_body::Lattice;
use super::super::{FieldBody, FIELD_BAND};
use super::*;
use crate::cl::{Move, MoveKind};
use crate::fixture_mesh::FixtureMesh;
use crate::geometry::Triangle;

pub(super) const D30: f64 = std::f64::consts::FRAC_PI_6;

/// A turn of `a` radians about X, row-major (`p' = r p + t`).
pub(super) fn about_x(a: f64) -> [[f64; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

pub(super) fn tilt(r: [[f64; 3]; 3], t: [f64; 3]) -> TiltTurn {
    TiltTurn::from_matrix(r, t).expect("a rigid turn")
}

/// The vertical line through (`x`, `y`) after the turn, back in the old
/// frame: `a + z d`, `z` the new height.
pub(super) fn line_back(r: [[f64; 3]; 3], t: [f64; 3], x: f64, y: f64) -> ([f64; 3], [f64; 3]) {
    let v = [x - t[0], y - t[1], -t[2]];
    ([0, 1, 2].map(|i| r[0][i] * v[0] + r[1][i] * v[1] + r[2][i] * v[2]), r[2])
}

/// Where the line `a + z d` runs inside the box `lo..hi`.
fn slab(a: [f64; 3], d: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> Option<(f64, f64)> {
    let (mut enter, mut exit) = (f64::NEG_INFINITY, f64::INFINITY);
    for i in 0..3 {
        if d[i].abs() < 1e-12 {
            if a[i] < lo[i] || a[i] > hi[i] {
                return None;
            }
        } else {
            let (u, v) = ((lo[i] - a[i]) / d[i], (hi[i] - a[i]) / d[i]);
            enter = enter.max(u.min(v));
            exit = exit.min(u.max(v));
        }
    }
    (enter <= exit).then_some((enter, exit))
}

/// `span` less `cut`.
fn less(span: (f64, f64), cut: Option<(f64, f64)>) -> Vec<(f64, f64)> {
    let Some((c0, c1)) = cut.filter(|c| c.1 > span.0 && c.0 < span.1) else { return vec![span] };
    [(span.0, c0), (c1, span.1)].into_iter().filter(|(a, b)| b > a).collect()
}

fn close(got: &[(f64, f64)], want: &[(f64, f64)], tol: f64) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g.0 - w.0).abs() <= tol && (g.1 - w.1).abs() <= tol)
}

pub(super) fn feed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(300.0))
}

/// A closed box, each face wound outward.
pub(super) fn box_facets(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| {
        Point3::new(
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        )
    };
    [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]
        .iter()
        .flat_map(|f| [Triangle::new(p(f[0]), p(f[1]), p(f[2])), Triangle::new(p(f[0]), p(f[2]), p(f[3]))])
        .collect()
}

#[test]
fn block_turned_30_about_x_reads_exact() {
    let (r, t) = (about_x(D30), [5.0, -3.0, 2.0]);
    let body = Body::on_floor(Dexel::block(0.0, 0.0, 40.0, 30.0, 20.0, 1.0).expect("block"), 0.0);
    let out = body.carry_tilted(&tilt(r, t)).expect("exact read");
    let mut full = 0;
    for iy in 0..out.dex.ny {
        for ix in 0..out.dex.nx {
            let (k, c) = (ix + iy * out.dex.nx, out.dex.center(ix, iy));
            let (a, d) = line_back(r, t, c.x, c.y);
            match slab(a, d, [0.0; 3], [40.0, 30.0, 20.0]) {
                Some((f, top)) => {
                    full += 1;
                    assert!(
                        (out.floor_at(k) - f).abs() <= 1e-6 && (out.dex.top_at(k) - top).abs() <= 1e-6,
                        "column ({ix}, {iy}) reads {}..{}, the turned block {f}..{top}",
                        out.floor_at(k),
                        out.dex.top_at(k)
                    );
                }
                None => assert!(out.empty_at(k), "column ({ix}, {iy}) is clear of the turned block"),
            }
        }
    }
    assert!(full > 1000, "{full} columns hold the block");
    // The boundary reads (#1580) take quarter-turn frames: the tilted
    // body keeps its exact columns, not the turned history.
    assert!(!out.has_continuous_history(), "a tilted body keeps no turned history");
}

#[test]
fn quarter_turns_keep_their_kinds() {
    let kind = |deg: f64| CarryTurn::from_matrix(about_x(deg.to_radians()), [0.0; 3]).expect("a rigid turn");
    assert!(matches!(kind(90.0), CarryTurn::Side(_)), "{:?}", kind(90.0));
    assert!(matches!(kind(180.0), CarryTurn::Lattice(_)), "{:?}", kind(180.0));
    let thirty = kind(30.0);
    assert!(matches!(thirty, CarryTurn::Tilted(_)), "{thirty:?}");
    assert!(thirty.re_read() && !thirty.side_on());
    assert!(kind(90.0).re_read() && !kind(180.0).re_read());
}

#[test]
fn mirror_refused() {
    let mut r = about_x(D30);
    r[0] = [-1.0, 0.0, 0.0];
    let err = CarryTurn::from_matrix(r, [0.0; 3]).expect_err("a mirror");
    assert_eq!(err, "the transform between the setups mirrors the part - no rigid re-clamp does that");
}

#[test]
fn not_rigid_refused() {
    let stretched = [[1.0, 0.0, 0.0], [0.0, 0.9, -0.5], [0.0, 0.5, 0.9]];
    let err = CarryTurn::from_matrix(stretched, [0.0; 3]).expect_err("not rigid");
    assert_eq!(err, "the transform between the setups is not a rigid turn");
    let doubled = [[1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    assert_eq!(TiltTurn::from_matrix(doubled, [0.0; 3]).expect_err("not rigid"), err);
    let mut lost = about_x(D30);
    lost[1][1] = f64::NAN;
    assert!(TiltTurn::from_matrix(lost, [0.0; 3]).expect_err("not finite").contains("not finite"));
}

#[test]
fn field_refuses_a_tilt_by_name() {
    let lat = Lattice { x0: 0.0, y0: 0.0, cell: 1.0, nx: 4, ny: 4 };
    let field = CarriedStock::Field(Box::new(FieldBody::block(lat, 0.0, 4.0, FIELD_BAND).expect("field block")));
    let turn = CarryTurn::from_matrix(about_x(D30), [0.0; 3]).expect("a tilt");
    assert_eq!(field.carry_through(&turn).expect_err("refused"), FIELD_TILT_CARRY_REFUSAL);
}

/// An upright bar D20 x 20 turned 30 degrees about X: a vertical line
/// runs slanted through it, in and out through its round wall.
#[test]
fn a_slanted_line_reads_the_bar_wall() {
    let (r, t) = (about_x(D30), [0.0; 3]);
    let mut h = History::block(-10.0, -10.0, 10.0, 10.0, 20.0, 1.0);
    h.lo.z = 0.0;
    h.cylinder = Some((0.0, 0.0, 10.0));
    let h = h.turned(Frame::tilted(&tilt(r, t)));
    for (x, y) in [(3.0, 4.0), (0.0, -5.0), (6.0, 12.0), (9.0, 2.0)] {
        let (a, d) = line_back(r, t, x, y);
        let (qa, qb, qc) = (d[0] * d[0] + d[1] * d[1], 2.0 * (a[0] * d[0] + a[1] * d[1]), a[0] * a[0] + a[1] * a[1] - 100.0);
        let disc = qb * qb - 4.0 * qa * qc;
        let wall = (disc >= 0.0).then(|| ((-qb - disc.sqrt()) / (2.0 * qa), (-qb + disc.sqrt()) / (2.0 * qa)));
        let want: Vec<(f64, f64)> = match (wall, slab(a, d, [-10.0, -10.0, 0.0], [10.0, 10.0, 20.0])) {
            (Some(w), Some(b)) if w.0.max(b.0) < w.1.min(b.1) => vec![(w.0.max(b.0), w.1.min(b.1))],
            _ => Vec::new(),
        };
        let got = h.spans(x, y).expect("read");
        assert!(close(&got, &want, 1e-9), "({x}, {y}) reads {got:?}, the bar holds {want:?}");
    }
}

/// The same bar turned 30 degrees in plan and stood on its side (a
/// quarter turn about X after it): every line runs level and across both
/// plan axes at once, in and out through the round wall.
#[test]
fn a_level_diagonal_line_reads_the_bar_wall() {
    let (s, c) = D30.sin_cos();
    // The quarter turn about X, exact, after 30 degrees about Z.
    let r = [[c, -s, 0.0], [0.0, 0.0, -1.0], [s, c, 0.0]];
    let t = [0.0, 25.0, 0.0];
    let mut h = History::block(-10.0, -10.0, 10.0, 10.0, 20.0, 1.0);
    h.lo.z = 0.0;
    h.cylinder = Some((0.0, 0.0, 10.0));
    let h = h.turned(Frame::tilted(&tilt(r, t)));
    let mut crossed = 0;
    for (x, y) in [(3.0, 15.0), (-4.0, 22.0), (7.5, 5.5), (0.0, 10.0), (-9.0, 18.0)] {
        let (a, d) = line_back(r, t, x, y);
        assert!(d[2] == 0.0 && d[0] != 0.0 && d[1] != 0.0, "the line runs level and diagonal: {d:?}");
        let (qa, qb, qc) = (d[0] * d[0] + d[1] * d[1], 2.0 * (a[0] * d[0] + a[1] * d[1]), a[0] * a[0] + a[1] * a[1] - 100.0);
        let disc = qb * qb - 4.0 * qa * qc;
        let wall = (disc >= 0.0).then(|| ((-qb - disc.sqrt()) / (2.0 * qa), (-qb + disc.sqrt()) / (2.0 * qa)));
        let want: Vec<(f64, f64)> = match (wall, slab(a, d, [-10.0, -10.0, 0.0], [10.0, 10.0, 20.0])) {
            (Some(w), Some(b)) if w.0.max(b.0) < w.1.min(b.1) => vec![(w.0.max(b.0), w.1.min(b.1))],
            _ => Vec::new(),
        };
        crossed += usize::from(!want.is_empty());
        let got = h.spans(x, y).expect("read");
        assert!(close(&got, &want, 1e-9), "({x}, {y}) reads {got:?}, the bar holds {want:?}");
    }
    assert!(crossed >= 3, "{crossed} lines cross the bar");
}

/// A 20 x 12 x 10 block with a D4 slot along X at y 6, 4 deep (the
/// channel y 4..8 from z 6 up), turned 30 degrees about X: each line
/// reads the block less the channel, and the body takes its ends.
#[test]
fn a_slanted_line_reads_the_slot_exact() {
    slot_read_exact(D30);
}

/// The same past 53 degrees, where a line runs closer to level than to
/// upright: it still reads the slot's floor, not the flat tool's plan
/// stretch (the level ray's shortcut) - a line under the floor keeps all.
#[test]
fn a_steep_slanted_line_reads_the_slot_exact() {
    slot_read_exact(2.0 * D30);
}

fn slot_read_exact(angle: f64) {
    let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, 0.5).expect("block"), 0.0));
    let slot = [feed((-5.0, 6.0, 6.0), (25.0, 6.0, 6.0))];
    stock.simulate(&[SimOp { moves: &slot, radius: 2.0, ball: false, cone: None, corner: None }]).expect("cut");
    let body = stock.into_body().expect("column body");
    let (r, t) = (about_x(angle), [0.0; 3]);
    let h = body.dex.history.as_ref().expect("retained cuts").turned(Frame::tilted(&tilt(r, t)));
    let out = body.carry_tilted(&tilt(r, t)).expect("exact read");
    let (mut across, mut ends) = (0, 0);
    for iy in 0..out.dex.ny {
        for ix in (0..out.dex.nx).step_by(7) {
            let (k, c) = (ix + iy * out.dex.nx, out.dex.center(ix, iy));
            let (a, d) = line_back(r, t, c.x, c.y);
            let want = slab(a, d, [0.0; 3], [20.0, 12.0, 10.0])
                .map_or_else(Vec::new, |b| less(b, slab(a, d, [-1e9, 4.0, 6.0], [1e9, 8.0, 1e9])));
            across += usize::from(want.len() == 2);
            let got = h.spans(c.x, c.y).expect("read");
            assert!(close(&got, &want, 1e-3), "column ({ix}, {iy}) reads {got:?}, the slotted block {want:?}");
            if let (Some(first), Some(last)) = (want.first(), want.last()) {
                ends += 1;
                assert!(
                    (out.floor_at(k) - first.0).abs() <= 1e-3 && (out.dex.top_at(k) - last.1).abs() <= 1e-3,
                    "column ({ix}, {iy}) holds {}..{}, the slotted block {}..{}",
                    out.floor_at(k),
                    out.dex.top_at(k),
                    first.0,
                    last.1
                );
            }
        }
    }
    assert!(across > 0 && ends > 50, "{across} lines cross the slot, {ends} hold material");
}

/// A 10 mm cube whose clip grid holds the y < 5 half down to z 5, turned
/// 30 degrees about X: a line loses what runs over the low half above 5.
#[test]
fn a_slanted_line_reads_the_clip() {
    let mut h = History::block(0.0, 0.0, 10.0, 10.0, 10.0, 1.0);
    h.lo.z = 0.0;
    let mut grid = Dexel::block(0.0, 0.0, 10.0, 10.0, 10.0, 1.0).expect("grid");
    for k in 0..grid.nx * grid.ny {
        if k / grid.nx < 5 {
            grid.set(k, 5.0);
        }
    }
    h.clip(&grid);
    let (r, t) = (about_x(D30), [0.0; 3]);
    let h = h.turned(Frame::tilted(&tilt(r, t)));
    for (x, y) in [(2.5, -3.0), (7.5, 0.5), (4.5, 1.5), (1.5, 6.0)] {
        let (a, d) = line_back(r, t, x, y);
        let want = slab(a, d, [0.0; 3], [10.0; 3])
            .map_or_else(Vec::new, |b| less(b, slab(a, d, [-1e9, -1e9, 5.0], [1e9, 5.0, 1e9])));
        let got = h.spans(x, y).expect("read");
        assert!(close(&got, &want, 1e-9), "({x}, {y}) reads {got:?}, the clipped cube {want:?}");
    }
}

/// The stock mesh is read along an axis only: a slanted line is refused
/// by name, so the carry takes the column hull.
#[test]
fn a_slanted_line_through_a_stock_mesh_is_refused_by_name() {
    let mesh = Arc::new(FixtureMesh::build(&box_facets([0.0; 3], [10.0; 3])).expect("a closed box"));
    let h = History::with_mesh(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0), 1.0, mesh);
    let h = h.turned(Frame::tilted(&tilt(about_x(D30), [0.0; 3])));
    assert_eq!(h.spans(5.0, 2.0).expect_err("refused"), SLANTED_MESH);
}
