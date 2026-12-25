//! #3371: the column engine cuts a flat- or ball-tip tapered mill as
//! itself - a ball of `c` (or a flat face of `w`) tangent to a cone of
//! slope `cot` up to the tool radius - where it cut the pointed cone
//! before. Each cut is held against the tool's own geometry, written
//! here independently of `taper_tip` (the circle tangent to the flank,
//! a groove's width and depth by formula, a dense scan over the move),
//! so a wrong answer is caught, not only a disagreement. The field
//! engine refuses the tip by name until it carries the same solid, and
//! the old atoms keep their stock bit for bit (a fingerprint for each
//! measured platform). The oblique chord, the XY arcs and the old atoms
//! against a scan (each platform) are in `stock_taper_tip_sweeps`.
//! Provenance: elementary plane geometry and the swept-volume law (the
//! lowest steel over a column is the minimum over the move of the
//! tool's bottom above it); our own self-made programs and numbers.
//!
//! Gate map (M4.4): covers camcraft_sim::stock_sim::{taper_tip,
//! dexel_tip}, and the tip arms of camcraft_sim::stock_sim::{cut,
//! dexel_arc, backend, display, layer_play, field_rotary}.

use camcraft_sim::cl::{ArcMove, ArcPlane, Move, MoveKind};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::{cube, Point3, Triangle};
use camcraft_sim::stock_sim::{deviate, layer_tool, simulate, Backend, Dexel, SimOp, Stock, DEV_TOL, FIELD_BAND};

pub(super) fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

pub(super) fn feed(from: Point3, to: Point3) -> Move {
    Move { rotary: None, kind: MoveKind::Feed, from, to, feed: Some(500.0), arc: None, axis: None }
}

pub(super) fn arc(from: Point3, to: Point3, center: Point2, ccw: bool) -> Move {
    Move { arc: Some(ArcMove { center, ccw, plane: ArcPlane::Xy }), ..feed(from, to) }
}

/// cot of a half-angle of `deg` degrees from the axis.
pub(super) fn cot(deg: f64) -> f64 {
    1.0 / deg.to_radians().tan()
}

/// The catalog's tapered ball nose `TB-0160-01-R05`: a 0.5 mm ball,
/// 1 degree per side, 1.6 mm across.
const TB: (f64, f64, f64) = (0.5, 1.0, 0.8);

/// A tapered ball: the bottom above the tip at `rho` from the axis -
/// the sphere below the circle where the flank is tangent to it, the
/// flank above, the circle at `c cos a` out and `c (1 - sin a)` up.
pub(super) fn ball_bottom(rho: f64, c: f64, half_deg: f64) -> f64 {
    let a = half_deg.to_radians();
    let (rt, zt) = (c * a.cos(), c * (1.0 - a.sin()));
    if rho <= rt { c - (c * c - rho * rho).sqrt() } else { zt + (rho - rt) / a.tan() }
}

/// A flat-tip taper with a square corner: flat to `w`, the flank after.
pub(super) fn flat_bottom(rho: f64, w: f64, half_deg: f64) -> f64 {
    (rho - w).max(0.0) / half_deg.to_radians().tan()
}

pub(super) fn tapered_ball(moves: &[Move], c: f64, half_deg: f64, r: f64) -> SimOp<'_> {
    SimOp { moves, radius: r, ball: true, cone: Some(cot(half_deg)), corner: Some(c) }
}

pub(super) fn flat_tip(moves: &[Move], w: f64, half_deg: f64, r: f64) -> SimOp<'_> {
    SimOp { moves, radius: r, ball: false, cone: Some(cot(half_deg)), corner: Some(w) }
}

/// Every column of `dex` against `want(q)` (`None`: untouched, the top
/// stays `top`), within `eps`; the count of columns the tool reached.
fn each_column(dex: &Dexel, top: f64, eps: f64, want: impl Fn(Point2) -> Option<f64>) -> usize {
    let mut cut = 0;
    for iy in 0..dex.ny {
        for ix in 0..dex.nx {
            let q = dex.center(ix, iy);
            let got = dex.top_at(ix + iy * dex.nx);
            let w = want(q).map_or(top, |w| w.min(top));
            assert!((got - w).abs() <= eps, "{q:?}: {got} vs {w}");
            cut += usize::from(w < top);
        }
    }
    cut
}

#[test]
fn a_tapered_ball_plunge_leaves_its_ball_and_flank() {
    // A 10-degree flank, so the flank reaches stock inside the block.
    let (c, half, r, top) = (1.0, 10.0, 3.0, 20.0);
    let moves = [feed(p(0.0, 0.0, 30.0), p(0.0, 0.0, 10.0))];
    let mut dex = Dexel::block(-4.0, -4.0, 4.0, 4.0, top, 0.1).expect("block");
    simulate(&mut dex, &[tapered_ball(&moves, c, half, r)]).expect("a tapered ball is cut, not refused");
    let n = each_column(&dex, top, 1e-9, |q| {
        let rho = q.x.hypot(q.y);
        (rho <= r).then(|| 10.0 + ball_bottom(rho, c, half))
    });
    assert!(n > 2000, "{n} columns cut");
    // The catalog tool at the plan's three radii: 0.010, 0.100, 0.282 above the tip.
    let (c, half, r) = TB;
    let mut dex = Dexel::block(-1.0, -1.0, 1.0, 1.0, 11.0, 0.05).expect("block");
    simulate(&mut dex, &[tapered_ball(&moves, c, half, r)]).expect("cut");
    for (x, want) in [(0.10, 0.010_102), (0.30, 0.1), (0.45, 0.282_055)] {
        let k = dex.col(Point2::new(x + 0.001, 0.025 - 0.001)).expect("in the block");
        let q = dex.center(k % dex.nx, k / dex.nx);
        let exact = 10.0 + ball_bottom(q.x.hypot(q.y), c, half);
        assert!((dex.top_at(k) - exact).abs() < 1e-9, "{q:?}: {} vs {exact}", dex.top_at(k));
        assert!((ball_bottom(x, c, half) - want).abs() < 1e-6, "the formula at {x}");
    }
}

#[test]
fn a_flat_tip_plunge_leaves_its_face_and_flank() {
    // The catalog's TE-0250-03-F10: a 1 mm face, 3 degrees per side, 2.5 mm across.
    let (w, half, r, top) = (0.5, 3.0, 1.25, 12.0);
    let moves = [feed(p(0.0, 0.0, 20.0), p(0.0, 0.0, 10.0))];
    let mut dex = Dexel::block(-2.0, -2.0, 2.0, 2.0, top, 0.02).expect("block");
    simulate(&mut dex, &[flat_tip(&moves, w, half, r)]).expect("a flat tip is cut, not refused");
    let n = each_column(&dex, top, 1e-9, |q| {
        let rho = q.x.hypot(q.y);
        (rho <= r).then(|| 10.0 + flat_bottom(rho, w, half))
    });
    // The face alone: every column within 0.5 mm of the axis is at the tip.
    assert!(n > 1900, "{n} columns cut");
}

/// The width of the cut across `x = 0` (columns below `top`), mm.
fn width_at_x0(dex: &Dexel, top: f64) -> f64 {
    let ix = dex.col(Point2::new(0.0, dex.y0 + 0.5 * dex.cell)).expect("in the block") % dex.nx;
    let cells = (0..dex.ny).filter(|&iy| dex.top_at(ix + iy * dex.nx) < top - 1e-9).count();
    cells as f64 * dex.cell
}

#[test]
fn a_level_groove_is_as_wide_and_deep_as_the_tool() {
    // The plan's pin: TB-0160-01-R05 0.3 mm deep cuts a groove
    // 2 sqrt(0.5^2 - 0.2^2) = 0.917 mm wide, where the pointed cone the
    // plan swept before left a slit 0.0105 mm wide.
    let (c, half, r) = TB;
    let (top, z, cell) = (10.5, 10.2, 0.005);
    let moves = [feed(p(-1.0, 0.0, z), p(1.0, 0.0, z))];
    let mut dex = Dexel::block(-1.5, -0.75, 1.5, 0.75, top, cell).expect("block");
    simulate(&mut dex, &[tapered_ball(&moves, c, half, r)]).expect("cut");
    let width = width_at_x0(&dex, top);
    let exact = 2.0 * (c * c - (c - (top - z)).powi(2)).sqrt();
    assert!((exact - 0.9165).abs() < 1e-4, "{exact}");
    assert!((width - exact).abs() <= cell + 1e-9, "groove {width} mm wide, the tool cuts {exact}");
    let floor = dex.tops().fold(f64::INFINITY, f64::min);
    assert!(floor >= z && floor <= z + ball_bottom(cell, c, half), "groove floor {floor}");
    // The same move through a pointed cone: the slit the sim saw before.
    let mut cone = Dexel::block(-1.5, -0.75, 1.5, 0.75, top, cell).expect("block");
    simulate(&mut cone, &[SimOp { moves: &moves, radius: r, ball: false, cone: Some(cot(half)), corner: None }]).expect("cut");
    assert!(width_at_x0(&cone, top) <= 2.0 * cell, "a pointed cone cuts a slit");
    // A flat tip: the face's width plus the flank's, by formula.
    let (w, fh, fr) = (0.5, 3.0, 1.25);
    let mut flat = Dexel::block(-1.5, -1.5, 1.5, 1.5, top, cell).expect("block");
    simulate(&mut flat, &[flat_tip(&moves, w, fh, fr)]).expect("cut");
    let exact = 2.0 * (w + (top - z) * fh.to_radians().tan());
    assert!((width_at_x0(&flat, top) - exact).abs() <= cell + 1e-9, "flat groove {} vs {exact}", width_at_x0(&flat, top));
}

/// A self-made box part, 30 x 30, its top at `z`.
fn box_part(z: f64) -> Vec<Triangle> {
    cube(p(-15.0, -15.0, 0.0), p(15.0, 15.0, z)).facets.to_vec()
}

#[test]
fn one_parallel_pass_set_removes_the_stock_on_the_rows() {
    // The plan's measurement: one Parallel pass set of TB-0160-01-R05 at
    // the part top, rows 0.8 mm apart, stock 0.5 mm over a 30 x 30 box.
    // The sim must leave 0 on the rows and at most the scallop
    // c - sqrt(c^2 - 0.4^2) = 0.2 mm between them (it left 0.5 mm on
    // all 90,000 cells when it swept the pointed cone).
    let (c, half, r) = TB;
    let rows: Vec<Move> = (0..38).map(|i| -14.8 + 0.8 * f64::from(i)).map(|y| feed(p(-16.0, y, 10.0), p(16.0, y, 10.0))).collect();
    let mut dex = Dexel::block(-15.0, -15.0, 15.0, 15.0, 10.5, 0.05).expect("block");
    simulate(&mut dex, &[tapered_ball(&rows, c, half, r)]).expect("cut");
    let d = deviate(&dex, &box_part(10.0), DEV_TOL).expect("deviate");
    assert_eq!(d.gouge_cells, 0, "a pass at the part top cuts nothing below it");
    // The cell centres stand 0.025 mm off the half step: the worst is at 0.375.
    let scallop = c - (c * c - 0.4_f64.powi(2)).sqrt();
    assert!((scallop - 0.2).abs() < 1e-12, "{scallop}");
    let worst = ball_bottom(0.375, c, half);
    assert!(d.max_rest <= scallop && (d.max_rest - worst).abs() < 1e-9, "max rest {} vs scallop {scallop}", d.max_rest);
    for iy in 0..dex.ny {
        let y = dex.center(0, iy).y;
        let off = ((y + 14.8) / 0.8).round() * 0.8 - 14.8 - y;
        let want = ball_bottom(off.abs(), c, half);
        for ix in 0..dex.nx {
            let got = dex.top_at(ix + iy * dex.nx) - 10.0;
            assert!((got - want.min(0.5)).abs() < 1e-9, "({}, {y}): rest {got} vs {want}", dex.center(ix, iy).x);
        }
    }
    assert!(d.rest_volume < 0.25 * 30.0 * 30.0 * 0.5, "rest volume {}", d.rest_volume);
}

#[test]
fn a_tapered_ball_flank_gouge_is_seen_by_the_verdict() {
    // The flank, not the ball, reaches the wall: a 1 mm ball, 10 degrees
    // per side, 3 mm radius, tip on the floor 1.5 mm from a 5 mm wall.
    // The flank's radius at height h is 0.8391 + h tan(10): it meets the
    // wall from h = 3.748 and stands 0.221 mm into it at the top. The
    // pointed cone the plan swept before reached 0.882 mm at the top.
    let (c, half, r) = (1.0, 10.0, 3.0);
    let mut part = cube(p(-6.0, -6.0, -1.0), p(6.0, 6.0, 0.0)).facets.to_vec();
    part.extend(cube(p(1.5, -6.0, -1.0), p(6.0, 6.0, 5.0)).facets.iter().cloned());
    let moves = [feed(p(0.0, -3.0, 0.0), p(0.0, 3.0, 0.0))];
    let mut dex = Dexel::block(-6.0, -6.0, 6.0, 6.0, 5.0, 0.02).expect("block");
    simulate(&mut dex, &[tapered_ball(&moves, c, half, r)]).expect("cut");
    let d = deviate(&dex, &part, DEV_TOL).expect("deviate");
    let reach = 0.8391 + 5.0 * half.to_radians().tan();
    assert!((reach - 1.7208).abs() < 1e-3, "{reach}");
    assert!(d.gouge_cells > 0, "the flank's gouge is seen");
    let deepest = 5.0 - ball_bottom(1.5, c, half);
    assert!(d.max_gouge <= deepest + 1e-9 && d.max_gouge > deepest - 0.2, "max gouge {} vs {deepest}", d.max_gouge);
    let at = d.max_gouge_at.expect("located");
    assert!(at.x > 1.5 && at.x < reach, "gouge at {at:?}");
    // The pointed cone sees none.
    let mut cone = Dexel::block(-6.0, -6.0, 6.0, 6.0, 5.0, 0.02).expect("block");
    simulate(&mut cone, &[SimOp { moves: &moves, radius: r, ball: false, cone: Some(cot(half)), corner: None }]).expect("cut");
    assert_eq!(deviate(&cone, &part, DEV_TOL).expect("deviate").gouge_cells, 0);
}

#[test]
fn a_bad_tip_is_refused_by_name_and_old_pairs_stay_refused() {
    let moves = [feed(p(0.0, 0.0, 1.0), p(1.0, 0.0, 1.0))];
    let mut dex = Dexel::block(-3.0, -3.0, 3.0, 3.0, 5.0, 0.5).expect("block");
    // A ball whose tangent circle lies outside the tool.
    let err = simulate(&mut dex, &[tapered_ball(&moves, 3.0, 10.0, 2.0)]).expect_err("too wide");
    assert!(err.to_string().contains("tapered tip meets its cone"), "{err}");
    let err = simulate(&mut dex, &[flat_tip(&moves, -0.5, 10.0, 2.0)]).expect_err("negative face");
    assert!(err.to_string().contains("tapered tip needs"), "{err}");
    let ball_cone = SimOp { moves: &moves, radius: 2.0, ball: true, cone: Some(1.0), corner: None };
    assert!(simulate(&mut dex, &[ball_cone]).expect_err("ball + cone").to_string().contains("a ball and a cone at once"));
    let ball_corner = SimOp { moves: &moves, radius: 2.0, ball: true, cone: None, corner: Some(0.5) };
    assert!(simulate(&mut dex, &[ball_corner]).expect_err("ball + corner").to_string().contains("bull-nose corner on a ball"));
    assert!(dex.tops().all(|v| v == 5.0), "a refusal lowers no column");
}

#[test]
fn the_field_engine_refuses_a_tapered_tip_by_name() {
    let moves = [feed(p(-2.0, 0.0, 4.0), p(2.0, 0.0, 4.0))];
    for op in [tapered_ball(&moves, 0.5, 5.0, 1.0), flat_tip(&moves, 0.3, 5.0, 1.0)] {
        let mut field = Stock::block(Backend::Field { band: FIELD_BAND }, -5.0, -5.0, 5.0, 5.0, 5.0, 0.25).expect("field");
        // The verdict's cut, the display cut and the layer playback each
        // have their own guard: without it the picture shows another tool.
        let said = [
            ("simulate", field.simulate(&[op]).expect_err("the field has no tip atom yet")),
            ("simulate_display", field.simulate_display(&[op]).expect_err("nor has the display cut")),
            ("layer_tool", layer_tool(&op, &field).expect_err("nor has the layer playback")),
        ];
        for (door, err) in said {
            assert!(err.to_string().contains("field engine does not cut a flat- or ball-tip tapered mill"), "{door}: {err}");
        }
        let mut column = Stock::block(Backend::Column, -5.0, -5.0, 5.0, 5.0, 5.0, 0.25).expect("column");
        column.simulate(&[op]).expect("the column engine cuts it");
    }
}

/// FNV-1a over every column top's bits: a fingerprint of the stock.
#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
fn fingerprint(dex: &Dexel) -> u64 {
    dex.tops().fold(0xcbf2_9ce4_8422_2325, |h, v| v.to_bits().to_le_bytes().iter().fold(h, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)))
}

/// The old atoms' program: a straight ramp, a helical XY arc and a level arc.
pub(super) fn old_atom_moves() -> [Move; 3] {
    [
        feed(p(-6.0, -3.0, 9.0), p(5.0, 2.0, 7.5)),
        arc(p(5.0, 0.0, 9.5), p(0.0, 5.0, 8.0), Point2::new(0.0, 0.0), true),
        arc(p(4.0, 0.0, 9.0), p(-4.0, 0.0, 9.0), Point2::new(0.0, 0.0), false),
    ]
}

/// Disc, ball, chamfer cone, bull nose and drill cone on `moves`.
pub(super) fn old_atoms(moves: &[Move]) -> [SimOp<'_>; 5] {
    [
        SimOp { moves, radius: 1.5, ball: false, cone: None, corner: None },
        SimOp { moves, radius: 1.5, ball: true, cone: None, corner: None },
        SimOp { moves, radius: 2.0, ball: false, cone: Some(cot(30.0)), corner: None },
        SimOp { moves, radius: 2.0, ball: false, cone: None, corner: Some(0.5) },
        SimOp { moves, radius: 1.0, ball: false, cone: Some(cot(59.0)), corner: None },
    ]
}

// Compiled only where the prints were measured. The last bits of `tan`,
// `sin`, `asin` and `atan2` come from the platform's math library, so a
// print holds for its own platform only. NOT measured: Windows, Linux
// aarch64 and macOS x86_64. There (and everywhere)
// `stock_taper_tip_sweeps::the_old_atoms_stand_on_the_scan` holds the same
// five atoms against their own geometry.
#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
#[test]
fn the_old_atoms_keep_their_stock_bit_for_bit() {
    // The fingerprints were taken with main's sim sources and must not move.
    let moves = old_atom_moves();
    let mut prints = Vec::new();
    for op in old_atoms(&moves) {
        let mut dex = Dexel::block(-9.0, -9.0, 9.0, 9.0, 10.0, 0.13).expect("block");
        simulate(&mut dex, &[op]).expect("cut");
        prints.push(fingerprint(&dex));
    }
    assert_eq!(prints, OLD_ATOM_PRINTS, "an old atom's stock moved");
}

/// Linux x86_64: taken on `origin/main` before #3371 (the same test, same build).
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const OLD_ATOM_PRINTS: [u64; 5] =
    [8_860_182_750_105_655_660, 10_527_821_911_467_269_775, 1_699_560_957_539_131_678, 2_923_084_123_348_582_889, 7_738_080_658_661_568_426];

/// macOS aarch64: taken with the sim sources of `main` `5f8a9adc8` (the same test).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const OLD_ATOM_PRINTS: [u64; 5] =
    [14_619_500_581_368_503_461, 9_674_849_215_178_376_261, 14_924_554_661_117_449_117, 18_413_941_589_895_347_592, 8_650_530_843_537_376_141];
