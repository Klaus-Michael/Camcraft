//! #7472: Rotary Parallel's radial stepdown (`rotary_parallel_ladder`),
//! on a laid stepped bar (an r 6 foot, a shoulder cone, an r 4 neck, two
//! free end faces) in a round blank:
//! - every level keeps its floor ALONG each feed move, read on 33 points
//!   of the controller's blend of tip and pose, quiet and under a lag
//!   (#7380's change request of 2026-12-18: stations held is not a floor
//!   held);
//! - the level count reads each chord's nearest approach to the axis;
//! - no cut move lies wholly outside the stock, no level feeds again
//!   along a chord an earlier level cut, and no skip drops a chord with
//!   stock on it (each dropped chord of the held reference level is
//!   outside the blank, or a chord an earlier level cut);
//! - the links clear the stock; the stock to leave stands on every
//!   level; verify's radial field law, which carves move by move, finds
//!   no shank strike on the levels where one full-depth pass strikes;
//! - each refusal the ladder adds is named.
//!
//! Provenance: our own fixtures; nothing from vendor binaries.

use std::collections::HashSet;
use std::sync::OnceLock;

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{
    axis, rotary_parallel_held_level, rotary_parallel_ladder, rotary_parallel_leave, rotary_parallel_levels, AxisControl, Ladder, Levels,
    ParallelJob, RadialHeights,
};
use camcraft_sim::stock_sim::dist_seg_tri;
use camcraft_sim::verify::{rotary_hits, Cutter, RotaryAxis, RotaryLaw, Warning};

/// A solid of revolution about +x from `(rho, x)` stations.
fn revolved(meridian: &[(f64, f64)], n: usize) -> Vec<Triangle> {
    let v = |j: usize, r: f64, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut t = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, xa), (rb, xb)) = (seg[0], seg[1]);
        for j in 0..n {
            let (a1, a2, b1, b2) = (v(j, ra, xa), v(j + 1, ra, xa), v(j, rb, xb), v(j + 1, rb, xb));
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

/// The bar: an r 6 foot, a cone down to an r 4 neck, free end faces.
fn bar() -> Vec<Triangle> {
    revolved(&[(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (4.0, 6.0), (4.0, 12.0), (0.0, 12.0)], 48)
}

/// A round blank of radius `r` from station `x0` to `x1`.
fn blank_over(r: f64, x0: f64, x1: f64) -> Vec<Triangle> {
    revolved(&[(0.0, x0), (r, x0), (r, x1), (0.0, x1)], 48)
}

/// A round blank of radius `r` that ends with the bar.
fn blank(r: f64) -> Vec<Triangle> {
    blank_over(r, 0.0, 12.0)
}

const R: f64 = 2.0;

fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: Some(1.0),
        tool_diameter: 2.0 * R,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: 7.0,
        bottom_z: -7.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// The lowest radius the ball reaches on each non-rapid move, read on
/// 33 points of the controller's own blend of tip and pose.
fn lowest(path: &Toolpath, r: f64) -> f64 {
    let mut low = f64::INFINITY;
    let mut prev: Option<[f64; 3]> = None;
    for m in &path.moves {
        let a1 = m.axis.or(prev).unwrap_or([0.0, 0.0, 1.0]);
        let a0 = prev.unwrap_or(a1);
        prev = Some(a1);
        if m.kind == MoveKind::Rapid {
            continue;
        }
        for k in 0..=32 {
            let t = f64::from(k) / 32.0;
            let l = |a: f64, b: f64| a + (b - a) * t;
            let (px, py, pz) = (l(a0[0], a1[0]), l(a0[1], a1[1]), l(a0[2], a1[2]));
            let n = (px * px + py * py + pz * pz).sqrt();
            let c = Point3::new(l(m.from.x, m.to.x) + r * px / n, l(m.from.y, m.to.y) + r * py / n, l(m.from.z, m.to.z) + r * pz / n);
            low = low.min(c.y.hypot(c.z) - r);
        }
    }
    low
}


/// The chord budget of a held level: the dense law's sagitta (the
/// kernel's chord law, 0.01 mm) plus the pose drift of one dense chord.
const BUDGET: f64 = 0.0125;
const STOCK_R: f64 = 8.0;
const STEP: Ladder = Ladder { stepdown: 1.0, max_passes: None };

fn run<T>(stock: &[Triangle], p: &Finish3DParams, c: &AxisControl, leave: f64, f: impl FnOnce(&ParallelJob<'_>) -> T) -> T {
    let facets = bar();
    let ax = axis::fit(&facets).expect("the laid bar's axis");
    f(&ParallelJob { facets: &facets, stock: Some(stock), picked: None, ax, p, c, radial: RadialHeights::default(), leave, avoid: None })
}

/// The quiet ladder's levels at a 1 mm stepdown in the r 8 blank.
fn quiet() -> &'static Levels {
    static L: OnceLock<Levels> = OnceLock::new();
    L.get_or_init(|| run(&blank(STOCK_R), &finish(), &AxisControl::default(), 0.0, |j| rotary_parallel_levels(j, &STEP)).expect("the bar roughs in levels"))
}

fn rho(c: Point3) -> f64 {
    c.y.hypot(c.z)
}

/// The least distance from the chord `a..b` to the x axis.
fn near(a: Point3, b: Point3) -> f64 {
    let (dy, dz) = (b.y - a.y, b.z - a.z);
    let dd = dy * dy + dz * dz;
    let t = if dd > 1e-30 { (-(a.y * dy + a.z * dz) / dd).clamp(0.0, 1.0) } else { 0.0 };
    (a.y + dy * t).hypot(a.z + dz * t)
}

/// Each move's kind and its two ball centres (`tip + r * pose`).
fn centres(path: &Toolpath, r: f64) -> Vec<(MoveKind, Point3, Point3)> {
    let at = |t: Point3, a: [f64; 3]| Point3::new(t.x + r * a[0], t.y + r * a[1], t.z + r * a[2]);
    let mut prev: Option<[f64; 3]> = None;
    let mut out = Vec::new();
    for m in &path.moves {
        let a1 = m.axis.or(prev).unwrap_or([0.0, 0.0, 1.0]);
        out.push((m.kind, at(m.from, prev.unwrap_or(a1)), at(m.to, a1)));
        prev = Some(a1);
    }
    out
}

/// The cut chords of a program linked on the `hop` cylinder (ball
/// centre): every Feed but the relink's retracts (a Feed that ends on
/// the hop cylinder, into a rapid).
fn cuts(path: &Toolpath, r: f64, hop: f64) -> Vec<(Point3, Point3)> {
    let c = centres(path, r);
    let lift = |i: usize| (rho(c[i].2) - hop).abs() < 1e-6 && c.get(i + 1).is_some_and(|n| n.0 == MoveKind::Rapid);
    (0..c.len()).filter(|&i| c[i].0 == MoveKind::Feed && !lift(i)).map(|i| (c[i].1, c[i].2)).collect()
}

fn key(a: Point3, b: Point3) -> [i64; 6] {
    let q = |v: f64| (v * 1e6).round() as i64;
    [q(a.x), q(a.y), q(a.z), q(b.x), q(b.y), q(b.z)]
}

#[test]
fn every_level_keeps_its_floor_along_each_feed_move() {
    let lv = quiet();
    let floors: Vec<f64> = lv.cut.iter().filter_map(|(f, _)| *f).collect();
    assert_eq!(floors, [7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0, 0.0, -1.0], "one stepdown per level inside the r 8 stock");
    for (floor, path) in &lv.cut {
        let low = lowest(path, R);
        match floor {
            // The free end faces reach the axis, so every floor binds.
            Some(f) => assert!(low >= f - BUDGET && low <= f + 1e-6, "floor {f}: the ball reaches {low:.4}"),
            None => assert!(low < -1.0, "the last level is the plan itself, down the end faces: {low:.4}"),
        }
    }
}

#[test]
fn a_lagged_level_keeps_its_floor_within_its_pose_drift() {
    let c = AxisControl { lag_deg: 3.0, ..AxisControl::default() };
    let l = Ladder { stepdown: 2.5, max_passes: None };
    let lv = run(&blank(STOCK_R), &finish(), &c, 0.0, |j| rotary_parallel_levels(j, &l)).expect("a lag plans");
    // The blend of two poses 3 degrees off their radials drifts the
    // ball by r (1 - cos 3.3 deg) at most.
    let drift = R * (1.0 - 3.3f64.to_radians().cos());
    for (floor, path) in &lv.cut {
        if let Some(f) = floor {
            let low = lowest(path, R);
            assert!(low >= f - 0.01 - drift, "floor {f}: the ball reaches {low:.4}");
        }
    }
    assert_eq!(lv.cut.len(), 4);
}

#[test]
fn the_level_count_reads_the_lowest_place_the_plan_reaches() {
    let lv = quiet();
    let low = lowest(&lv.cut.last().expect("levels").1, R);
    assert_eq!(lv.cut.len(), ((STOCK_R - low) / STEP.stepdown).ceil() as usize, "the plan reaches {low:.4}");
    assert!(lv.notes[0].contains("radial stepdown 1.000 mm from the stock's 8.000 mm radius - 10 levels"), "{:?}", lv.notes);
    let capped = Ladder { max_passes: Some(9), ..STEP };
    let e = run(&blank(STOCK_R), &finish(), &AxisControl::default(), 0.0, |j| rotary_parallel_ladder(j, &capped)).expect_err("a cap under the count");
    assert!(e.to_string().contains("needs 10 levels, but max passes is 9"), "{e}");
}

#[test]
fn no_cut_move_lies_in_air_and_no_level_cuts_a_chord_twice() {
    let lv = quiet();
    let mut seen: HashSet<[i64; 6]> = HashSet::new();
    let mut skipped = 0usize;
    for (k, (_, path)) in lv.cut.iter().enumerate() {
        let cut = cuts(path, R, lv.hop);
        assert!(cut.len() > 20, "level {}: {} cut moves", k + 1, cut.len());
        for &(a, b) in &cut {
            assert!(near(a, b) - R <= STOCK_R, "level {}: a cut move wholly outside the stock at {a:?}", k + 1);
            assert!(!seen.contains(&key(a, b)), "level {}: the chord {a:?} -> {b:?} was cut by a level above", k + 1);
        }
        seen.extend(cut.iter().map(|&(a, b)| key(a, b)));
        let note = lv.notes.iter().find(|n| n.contains(&format!("level {} of 10", k + 1))).expect("each level's air note");
        skipped += note.split(" skipped ").nth(1).and_then(|t| t.split(' ').next()).and_then(|n| n.parse::<usize>().ok()).expect("a count");
    }
    assert!(skipped > 1000, "the deeper levels skip what the upper ones cut: {skipped}");
    // A blank under the foot's radius: the passes over the foot stand
    // outside it on every level, and are never fed.
    let small = run(&blank(5.5), &finish(), &AxisControl::default(), 0.0, |j| rotary_parallel_levels(j, &STEP)).expect("the neck is in stock");
    for (_, path) in &small.cut {
        for (a, b) in cuts(path, R, small.hop) {
            assert!(near(a, b) - R <= 5.5, "a cut move over the foot, outside the r 5.5 blank: {a:?} -> {b:?}");
        }
    }
    let plain = run(&blank(5.5), &finish(), &AxisControl::default(), 0.0, |j| rotary_parallel_leave(j.facets, j.stock, None, j.ax, j.p, j.c, j.radial, 0.0)).expect("one pass");
    assert!(cuts(&plain, R, f64::NAN).iter().any(|&(a, b)| near(a, b) - R > 5.5), "one pass does feed over the foot");
}

#[test]
fn no_air_skip_drops_a_chord_with_stock_on_it() {
    let l = Ladder { stepdown: 2.5, max_passes: None };
    let (p, c) = (finish(), AxisControl::default());
    let stock = blank(5.5);
    let lv = run(&stock, &p, &c, 0.0, |j| rotary_parallel_levels(j, &l)).expect("levels");
    let mut seen: HashSet<[i64; 6]> = HashSet::new();
    let mut dropped = 0usize;
    for (floor, path) in &lv.cut {
        let whole = run(&stock, &p, &c, 0.0, |j| rotary_parallel_held_level(j, &l, *floor)).expect("the held level, whole");
        let cut: HashSet<[i64; 6]> = cuts(path, R, lv.hop).into_iter().map(|(a, b)| key(a, b)).collect();
        for (a, b) in cuts(&whole, R, lv.hop) {
            if !cut.contains(&key(a, b)) {
                dropped += 1;
                // Outside the blank: the chord's nearest approach, less
                // the ball and the drift of the blend of its two radials.
                let turn = (a.y * b.z - a.z * b.y).abs().atan2(a.y * b.y + a.z * b.z);
                let outside = near(a, b) - R - R * (1.0 - (0.5 * turn).cos()) > 5.5;
                assert!(outside || seen.contains(&key(a, b)), "floor {floor:?}: dropped {a:?} -> {b:?}, in the blank and cut by no level above");
            }
        }
        seen.extend(cut);
    }
    assert!(dropped > 100, "the skip is exercised: {dropped} chords dropped");
}

#[test]
fn the_links_clear_the_stock_where_the_users_cylinders_do_not() {
    // A clearance of 7 mm (tip radius) clears the part's 6, not the
    // stock's 8: the links are raised to the stock plus the ball.
    let p = Finish3DParams { clearance_z: 7.0, ..finish() };
    let path = run(&blank(STOCK_R), &p, &AxisControl::default(), 0.0, |j| rotary_parallel_ladder(j, &STEP)).expect("the ladder");
    assert!(path.notes.iter().any(|n| n.contains("the stepdown links ride the 10.020 mm cylinder (ball centre), clear of the stock")), "{:?}", path.notes);
    // Every rapid but the program's last move (the kind's own radial
    // exit off the finished cut) keeps the ball outside the blank.
    let c = centres(&path, R);
    let (exit, links) = c.split_last().expect("moves");
    assert!(exit.0 == MoveKind::Rapid && (rho(exit.2) - 10.02).abs() < 1e-6, "the exit ends on the raised cylinder");
    let rapids: Vec<_> = links.iter().filter(|m| m.0 == MoveKind::Rapid).collect();
    assert!(rapids.len() > 100, "{} rapids", rapids.len());
    for (_, a, b) in rapids {
        assert!(near(*a, *b) - R >= STOCK_R, "a rapid's ball inside the blank: {a:?} -> {b:?}");
    }
}

/// The nearest each cut chord's ball centre comes to the part.
fn gap(a: Point3, b: Point3, facets: &[Triangle]) -> f64 {
    facets.iter().map(|t| dist_seg_tri(a, b, t)).fold(f64::INFINITY, f64::min)
}

#[test]
fn every_level_stands_its_stock_to_leave_off_the_part() {
    let (facets, s) = (bar(), 0.3);
    let l = Ladder { stepdown: 2.5, max_passes: None };
    let lv = run(&blank(STOCK_R), &finish(), &AxisControl::default(), s, |j| rotary_parallel_levels(j, &l)).expect("levels at 0.3 mm");
    assert_eq!(lv.cut.len(), 4, "8 - (0.3 - 1.94) over 2.5: {:?}", lv.notes);
    for (floor, path) in &lv.cut {
        let low = cuts(path, R, lv.hop).iter().map(|&(a, b)| gap(a, b, &facets)).fold(f64::INFINITY, f64::min);
        assert!(low >= R + s - finish().tolerance, "floor {floor:?}: the swept ball comes {:.4} mm off the bar", low - R);
        if let Some(f) = floor {
            let reach = lowest(path, R);
            assert!(reach >= f - BUDGET, "floor {f}: the real ball reaches {reach:.4}");
        }
    }
    let last = &lv.cut.last().expect("the plan").1;
    assert!(last.notes.iter().any(|n| n.contains("0.300 mm stock to leave")), "{:?}", last.notes);
}

/// A d4 ball with 2.5 mm of flute under a d4 shank: the shank's foot
/// stands 2.5 mm above the tip, as wide as the cut.
fn short_flute() -> Cutter {
    Cutter { radius: R, corner_r: R, tip_angle: 0.0, flute_len: 2.5, shank_radius: R, shank_len: 30.0, holder_radius: R, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

fn shank_strikes(path: &Toolpath, stock: &[Triangle]) -> usize {
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.05, rapid_allow: 0.1 };
    let w = rotary_hits(path, &ax, Some(stock), &bar(), &short_flute(), &law);
    w.iter().filter(|w| matches!(w, Warning::ShankHit { .. } | Warning::HolderHit { .. })).count()
}

#[test]
fn the_shank_is_judged_against_the_stock_each_level_left() {
    // Verify carves the stock move by move, so each level's shank is
    // read against what the levels before it left. 4 mm of stock over
    // the neck under 2.5 mm of flute: one full-depth pass buries the
    // shank; 1 mm levels, top first, never do.
    let stock = blank(STOCK_R);
    let (p, c) = (finish(), AxisControl::default());
    let plain = run(&stock, &p, &c, 0.0, |j| rotary_parallel_leave(j.facets, j.stock, None, j.ax, j.p, j.c, j.radial, 0.0)).expect("one pass");
    let full = shank_strikes(&plain, &stock);
    assert!(full > 50, "a full-depth pass strikes the shank: {full}");
    let path = run(&stock, &p, &c, 0.0, |j| rotary_parallel_ladder(j, &STEP)).expect("the ladder");
    assert_eq!(shank_strikes(&path, &stock), 0, "against {full} on one full-depth pass");
}

fn refusal(stock: Option<&[Triangle]>, p: &Finish3DParams, radial: RadialHeights, l: &Ladder) -> String {
    let facets = bar();
    let ax = axis::fit(&facets).expect("axis");
    let c = AxisControl::default();
    let job = ParallelJob { facets: &facets, stock, picked: None, ax, p, c: &c, radial, leave: 0.0, avoid: None };
    match rotary_parallel_ladder(&job, l) {
        Err(GenError::Invalid(m)) => m,
        other => panic!("a refusal by name, not {:?}", other.map(|p| p.moves.len())),
    }
}

#[test]
fn each_refusal_of_the_ladder_is_named() {
    let (p, none, stock) = (finish(), RadialHeights::default(), blank(STOCK_R));
    let no_stock = refusal(None, &p, none, &STEP);
    assert!(no_stock.starts_with("Rotary Parallel: a stepdown needs the setup's stock"), "{no_stock}");
    assert_eq!(refusal(Some(&[]), &p, none, &STEP), no_stock, "an empty stock is no stock");
    let mut bad = stock.clone();
    bad[0].a.x = f64::NAN;
    let m = refusal(Some(&bad), &p, none, &STEP);
    assert!(m.contains("the setup's stock has no finite radius about the axis"), "{m}");
    for band in [RadialHeights { top: Some(7.0), clearance: Some(20.0), ..none }, RadialHeights { bottom: Some(1.0), clearance: Some(20.0), ..none }] {
        let m = refusal(Some(&stock), &p, band, &STEP);
        assert!(m.contains("clear the radial Top and Bottom, or leave the stepdown empty"), "{m}");
    }
    let m = refusal(Some(&stock), &Finish3DParams { entry_ramp: true, ..p }, none, &STEP);
    assert!(m.contains("it needs a centre-cutting ball"), "{m}");
    // A thin stock that goes on past both ends: the end faces are left
    // (#2343), and every pass over the bar stands outside it.
    let m = refusal(Some(&blank_over(1.0, -10.0, 22.0)), &p, none, &STEP);
    assert!(m.contains("the stock never reaches the part - every pass at the 0.000 mm stock to leave lies outside the stock's 1.000 mm radius"), "{m}");
    for (l, why) in [
        (Ladder { stepdown: 0.0, max_passes: None }, "the stepdown must be a radial depth above 0 mm"),
        (Ladder { stepdown: f64::NAN, max_passes: None }, "the stepdown must be a radial depth above 0 mm"),
        (Ladder { stepdown: 1.0, max_passes: Some(0) }, "max passes must be 1 or more"),
    ] {
        let m = refusal(Some(&stock), &p, none, &l);
        assert!(m.starts_with("Rotary Parallel: ") && m.contains(why), "{m}");
    }
}
