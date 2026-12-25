//! #4895 step a7, law `arc_fit`: the fit stage (`docs/design/path-kernel-k0-rev3.md` 4.6,
//! `docs/decisions/4895-a7-fit-round-runs.md`) on the finish laps of controls 1, 2 and 4 (the
//! finish of a6). Each lead in, each closing lap of a round wall and each lead out becomes arcs
//! only (no line move); the fit error is at most 0.005 (Hausdorff, sampled at 0.05 mm and at each
//! arc end, both ways); joints are tangent (break below 1 deg) where the run is smooth; each arc
//! sweeps at most a half turn. The lead out of control 1 is one G3 arc of 17.35 deg that rises by
//! the lift. A lap with straight walls (control 2, the T) is no round run: the fit refuses it by
//! name. The lap fit of #7776 takes the same runs as parts: a round run stays an arc (the same
//! decomposition), an exactly straight run becomes one line, and a lap of straight walls plans.
//! Not here: G1 only on the 2 plunges of control 4 (the recipe of a8 and b5 makes the plan).

use super::boundary_field::{circle, control1, control2, control4, p};
use super::finish_lap::{Clearing, LIFT, OVERLAPS, SWEEPS, input_out, lap_region, loop_clearing, run, spiral_clearing, t_pocket};
use camcraft_pathkernel::finish::{LEAD_OUT_SWEEP, LeadKind};
use camcraft_pathkernel::fit::{FIT_TOL, FitArc, FitPart, JOINT_BREAK, MAX_ARC_SWEEP, fit_lap, fit_round};
use camcraft_pathkernel::{KernelRegion, Point2, Stage};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The sample step (mm) of the measured fit error (4.6).
const SAMPLE: f64 = 0.05;

pub(super) fn flat(pts: &[Point2]) -> Vec<(Point2, f64)> {
    pts.iter().map(|q| (*q, 0.0)).collect()
}

fn seg(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

/// The distance from `q` to the arc `a` (its circle inside the sweep, else the nearer end).
fn arc_dist(a: &FitArc, q: Point2) -> f64 {
    let c = a.centre();
    let ang = (q.y - c.y).atan2(q.x - c.x);
    let phi = if a.ccw() { ang - a.start_angle() } else { a.start_angle() - ang }.rem_euclid(TAU);
    if phi <= a.sweep().abs() {
        ((q.x - c.x).hypot(q.y - c.y) - a.radius()).abs()
    } else {
        (q.x - a.from().x).hypot(q.y - a.from().y).min((q.x - a.to().x).hypot(q.y - a.to().y))
    }
}

/// The points of `a` at most [`SAMPLE`] apart, both ends included, with their depths.
fn arc_samples(a: &FitArc) -> Vec<(Point2, f64)> {
    let n = (a.radius() * a.sweep().abs() / SAMPLE).ceil().max(1.0) as usize;
    (0..=n).map(|k| a.point(k as f64 / n as f64)).collect()
}

/// The measured fit error, sampled (not a proof): the larger of the distance from each sample of
/// the arcs to the chords and the distance from each sample of the chords to the arcs, in XY; and
/// at each point of the run, its depth against the depth of the arc at its angle.
pub(super) fn fit_error(pts: &[(Point2, f64)], arcs: &[FitArc]) -> f64 {
    let to_chords = |q: Point2| pts.windows(2).map(|w| seg(q, w[0].0, w[1].0)).fold(f64::INFINITY, f64::min);
    let to_arcs = |q: Point2| arcs.iter().map(|a| arc_dist(a, q)).fold(f64::INFINITY, f64::min);
    let mut worst: f64 = 0.0;
    for a in arcs {
        worst = arc_samples(a).iter().map(|s| to_chords(s.0)).fold(worst, f64::max);
    }
    for w in pts.windows(2) {
        let n = ((w[1].0.x - w[0].0.x).hypot(w[1].0.y - w[0].0.y) / SAMPLE).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            worst = worst.max(to_arcs(p(w[0].0.x + t * (w[1].0.x - w[0].0.x), w[0].0.y + t * (w[1].0.y - w[0].0.y))));
        }
    }
    // The depth: each point of the run against the depth of its arc at its angle.
    let mut k = 0;
    for a in arcs {
        while k < pts.len() {
            let (q, z) = pts[k];
            let c = a.centre();
            let ang = (q.y - c.y).atan2(q.x - c.x);
            let phi = if a.ccw() { ang - a.start_angle() } else { a.start_angle() - ang }.rem_euclid(TAU);
            let t = if phi <= a.sweep().abs() + 1e-9 { phi / a.sweep().abs() } else { 0.0 };
            worst = worst.max((a.point(t).1 - z).abs());
            if q == a.to() {
                break;
            }
            k += 1;
        }
    }
    worst
}

fn turn(u: Point2, v: Point2) -> f64 {
    (u.x * v.y - u.y * v.x).atan2(u.x * v.x + u.y * v.y).abs()
}

/// The unit direction of motion of `a` at its end (`end`) or at its start.
fn tangent(a: &FitArc, end: bool) -> Point2 {
    let q = if end { a.to() } else { a.from() };
    let (c, s) = (a.centre(), a.sweep().signum());
    let (rx, ry) = ((q.x - c.x) / a.radius(), (q.y - c.y) / a.radius());
    p(-s * ry, s * rx)
}

/// The law on one fit: the arcs run from the first point to the last, joint to joint at points of
/// the run; each sweeps above 0 and at most a half turn; the fit error is at most 0.005; at each
/// joint where the run is smooth (turns below 1 deg), the arcs break below 1 deg.
pub(super) fn check(pts: &[(Point2, f64)], arcs: &[FitArc]) {
    assert!(!arcs.is_empty(), "no arc");
    assert_eq!(arcs[0].from(), pts[0].0, "the first arc starts at the run");
    assert_eq!(arcs[arcs.len() - 1].to(), pts[pts.len() - 1].0, "the last arc ends at the run");
    for a in arcs {
        let s = a.sweep().abs();
        assert!(s > 0.0 && s <= MAX_ARC_SWEEP + 1e-9, "sweep {s}");
        assert!([a.centre().x, a.centre().y, a.radius(), a.start_depth(), a.end_depth()].iter().all(|v| v.is_finite()), "{a:?}");
    }
    for w in arcs.windows(2) {
        assert_eq!(w[0].to(), w[1].from(), "the arcs meet");
        let k = pts.iter().position(|q| q.0 == w[0].to()).expect("a joint at a point of the run");
        let run_turn = turn(p(pts[k].0.x - pts[k - 1].0.x, pts[k].0.y - pts[k - 1].0.y), p(pts[k + 1].0.x - pts[k].0.x, pts[k + 1].0.y - pts[k].0.y));
        if run_turn < JOINT_BREAK {
            let b = turn(tangent(&w[0], true), tangent(&w[1], false));
            assert!(b < JOINT_BREAK, "a smooth joint breaks by {} deg", b.to_degrees());
        }
    }
    let e = fit_error(pts, arcs);
    assert!(e <= FIT_TOL, "the fit error {e}");
}

/// Fits the run and checks it; the arcs.
pub(super) fn fit_checked(pts: &[(Point2, f64)]) -> Vec<FitArc> {
    let v = fit_round(pts).unwrap_or_else(|r| panic!("{} ({:?})", r.reason(), r.place()));
    let arcs = v.out().expect("a fit").clone();
    check(pts, &arcs);
    arcs
}

/// The fits of the leads and laps of each probe: (lead in, lap, lead out) for each lap.
type LapFits = Vec<(Vec<FitArc>, Option<Vec<FitArc>>, Vec<FitArc>)>;

fn fits(lap: &KernelRegion, c: &Clearing, kind: LeadKind, out: Option<f64>, lift: f64, round_lap: bool) -> Vec<LapFits> {
    let mut all = Vec::new();
    for s in SWEEPS {
        for o in OVERLAPS {
            let v = run(lap, c, &input_out(kind, 5.0, s, out.unwrap_or(s), lift, o)).unwrap_or_else(|e| panic!("{}", e.text()));
            let f = v.out().expect("a finish").clone();
            let mut one = Vec::new();
            for l in &f.laps {
                let lead_in = fit_checked(&flat(l.lead_in()));
                let laps = round_lap.then(|| fit_checked(&flat(l.lap())));
                if !round_lap {
                    let r = fit_round(&flat(l.lap())).expect_err("a lap with straight walls is no round run");
                    assert_eq!(r.stage(), Stage::Fit, "{r:?}");
                }
                let lead_out = fit_checked(l.lead_out());
                one.push((lead_in, laps, lead_out));
            }
            all.push(one);
        }
    }
    all
}

#[test]
fn arc_fit_control_1_leads_and_the_closing_lap_are_arcs_within_0_005() {
    let (lap, c) = (lap_region(circle(p(0.0, 0.0), 25.0), vec![]), spiral_clearing(&control1(), p(0.0, 0.0), 0.0, 0.0));
    for probe in fits(&lap, &c, LeadKind::Arc, Some(LEAD_OUT_SWEEP), LIFT, true) {
        let (lead_in, laps, lead_out) = &probe[0];
        assert!(lead_in.len() == 1 && lead_in[0].ccw(), "the lead in is one G3 arc: {lead_in:?}");
        let laps = laps.as_ref().expect("a round lap");
        // The lap turns 360 deg (and on by the overlap): at most three half turns or less.
        assert!(laps.len() <= 3 && laps.iter().all(FitArc::ccw), "the lap: {} arcs", laps.len());
        let turned: f64 = laps.iter().map(|a| a.sweep()).sum();
        assert!(turned >= TAU - 1e-6, "the lap turns {} deg", turned.to_degrees());
        // The lead out: one G3 arc of 17.35 deg that rises from the floor by the lift.
        assert_eq!(lead_out.len(), 1, "{lead_out:?}");
        let o = lead_out[0];
        assert!(o.ccw() && (o.sweep() - LEAD_OUT_SWEEP).abs() <= 1e-6, "{o:?}");
        assert!(o.start_depth() == 0.0 && (o.end_depth() - LIFT).abs() <= 1e-12, "{o:?}");
    }
}

#[test]
fn arc_fit_control_2_s_leads_are_two_arcs_and_the_t_lap_is_refused_by_name() {
    let (lap, c) = (lap_region(t_pocket(), vec![]), spiral_clearing(&control2(), p(0.0, 28.0), 2.0, FRAC_PI_2));
    for probe in fits(&lap, &c, LeadKind::S, None, LIFT, false) {
        let (lead_in, _, lead_out) = &probe[0];
        assert!(lead_in.len() == 2 && !lead_in[0].ccw() && lead_in[1].ccw(), "the S-lead: G2 then G3: {lead_in:?}");
        assert!(lead_out.len() == 1 && lead_out[0].ccw(), "{lead_out:?}");
    }
}

#[test]
fn arc_fit_control_4_the_outer_lap_is_g3_arcs_and_the_island_lap_g2_arcs() {
    let lap = lap_region(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 5.0), 15.0)]);
    let c = loop_clearing(&control4());
    for probe in fits(&lap, &c, LeadKind::Arc, None, 0.0, true) {
        assert_eq!(probe.len(), 2, "the outer lap and the island lap");
        for (k, (lead_in, laps, lead_out)) in probe.iter().enumerate() {
            let laps = laps.as_ref().expect("a round lap");
            assert!(laps.len() <= 3 && laps.iter().all(|a| a.ccw() == (k == 0)), "lap {k}: {laps:?}");
            assert!(lead_in.len() == 1 && lead_out.len() == 1, "lap {k}");
            assert!(lead_out[0].start_depth() == 0.0 && lead_out[0].end_depth() == 0.0, "lift 0");
        }
    }
}

#[test]
fn arc_fit_the_lap_fit_takes_lines_on_a_square_and_the_same_arcs_on_a_round_wall() {
    // #7776: the lap fit splits a lap by what each run of chords proves. A
    // square lap is one line per edge, and the parts meet at the corners;
    // a round lap gives the same arcs as the round fit of #4895.
    let sq = flat(&[p(-16.0, -16.0), p(16.0, -16.0), p(16.0, 16.0), p(-16.0, 16.0), p(-16.0, -16.0)]);
    let parts = fit_lap(&sq).expect("a square lap plans").out().expect("a fit").clone();
    assert_eq!(parts.len(), 4, "one line per edge: {parts:?}");
    assert!(parts.iter().all(FitPart::is_line), "a square wall is all lines: {parts:?}");
    assert_eq!(parts[0].from(), sq[0].0, "the fit starts at the run");
    assert_eq!(parts[3].to(), sq[4].0, "the fit ends at the run");
    for w in parts.windows(2) {
        assert_eq!(w[0].to(), w[1].from(), "the parts meet at the corners");
    }
    let lap = lap_region(circle(p(0.0, 0.0), 25.0), vec![]);
    let pts: Vec<(Point2, f64)> = lap.planar().unwrap().center().loops()[0].points().iter().map(|q| (*q, 0.0)).collect();
    let round = fit_round(&pts).expect("a round lap is a round run").out().expect("a fit").clone();
    let parts = fit_lap(&pts).expect("a round lap plans").out().expect("a fit").clone();
    let arcs: Vec<FitArc> = parts.iter().filter_map(FitPart::arc).collect();
    assert_eq!(arcs.len(), parts.len(), "a round lap is all arcs: {parts:?}");
    assert_eq!(arcs, round, "the same decomposition as the round fit");
    check(&pts, &arcs);
}

#[test]
fn arc_fit_a_mixed_lap_gets_arcs_where_it_is_round_and_lines_where_it_is_straight() {
    // #7776: the round half of the lap is an arc and the straight run after
    // it is lines. A line part has no tangent, so the joint law does not
    // reach a line to an arc: an NC corner is legal.
    let mut pts: Vec<(Point2, f64)> = (0..=120_u32)
        .map(|k| {
            let a = std::f64::consts::PI * (1.0 - f64::from(k) / 120.0);
            (p(10.0 * a.cos(), 10.0 * a.sin()), 0.0)
        })
        .collect();
    pts.push((p(30.0, 0.0), 0.0));
    let parts = fit_lap(&pts).expect("a mixed lap plans").out().expect("a fit").clone();
    assert!(parts.iter().any(|x| x.arc().is_some()), "the round run is an arc: {parts:?}");
    assert!(parts.iter().any(FitPart::is_line), "the straight run is lines: {parts:?}");
    assert_eq!(parts[0].from(), pts[0].0, "the fit starts at the run");
    assert_eq!(parts[parts.len() - 1].to(), pts[pts.len() - 1].0, "the fit ends at the run");
    for w in parts.windows(2) {
        assert_eq!(w[0].to(), w[1].from(), "the parts meet");
    }
    assert!(parts.iter().filter_map(FitPart::arc).all(|a| !a.ccw()), "the upper half from -X to +X runs clockwise");
}
