//! #4895 step a6, law `finish_lap`: the finish stage (`docs/design/path-kernel-k0-rev3.md` 4.5,
//! `docs/decisions/4895-leave-bound.md`, `docs/decisions/4895-convex-corner-place.md`,
//! `docs/decisions/4895-finish-leads.md`). On controls 1, 2 and 4 each lap covers 720 of 720
//! samples of its loop; the outer lap runs counter-clockwise and the island lap clockwise; the lap
//! closes on itself and runs on by the overlap; the leads are tangent within 1 deg and stay in the
//! cutter-centre area and in cleared material; the lead out is an arc of R5 that turns left (G3)
//! and rises by the lift. The leave bounds read 0.2 on the walls, and 1.111 in the convex corner
//! places of control 2 (the probe of design 6.2).
//!
//! The controls: tool D8 (R 4), leave 0.2, the helix D6 (r0 = 3), the step 1.6. Controls 1 and 2
//! clear with the morphing spiral of a4; control 4 (milestone b clears it with fronts) clears here
//! with its two clearing loops, the cut that the leave asks for. The design pins no lead sweep, no
//! overlap and no lead radius but R5 (`docs/decisions/4895-a6-leave-finish.md`): each law holds for
//! each probe of [`SWEEPS`] and [`OVERLAPS`]; these are probes, not design numbers.

use super::boundary_field::{STEP, TOL, circle, control1, control2, control4, field_of, p, pick, poly};
use super::common::{square_region, tool};
use camcraft_pathkernel::boundary::CornerPlace;
use camcraft_pathkernel::finish::{
    FINISH_FIT_TOL, Finish, FinishInput, FinishRefusal, LEAD_OUT_SWEEP, LEAVE_LOW_MARGIN, LEAVE_LOW_TOL, LeadIn, LeadKind, LeadOut, finish,
};
use camcraft_pathkernel::guide::spiral::{SpiralInput, spiral_guide};
use camcraft_pathkernel::{Bounds, KernelRegion, Loop, MaterialSide, Point2, Region, Selection, Verdict, WorkPlane, region};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const LEAVE: f64 = 0.2;
/// Probes of the lead sweep (rad).
pub(super) const SWEEPS: [f64; 3] = [PI / 12.0, PI / 4.0, FRAC_PI_2];
/// Probes of the overlap (mm).
pub(super) const OVERLAPS: [f64; 2] = [0.0, 1.0];
/// The lead out of controls 1 to 3: R5, lift 0.5 (design 6, "lead-in and lead-out").
pub(super) const OUT_R: f64 = 5.0;
pub(super) const LIFT: f64 = 0.5;

/// The clearing that the finish reads: the cuts, the region that their tool centre swept, the places.
pub(super) struct Clearing {
    pub cuts: Vec<Vec<Point2>>,
    pub swept: Region,
    pub places: Vec<CornerPlace>,
}

/// The cutter-centre area at leave 0 of a pocket: its loops are the laps.
pub(super) fn lap_region(outer: Vec<Point2>, holes: Vec<Vec<Point2>>) -> KernelRegion {
    let bounds = Bounds::new(Some(square_region(-60.0, -60.0, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
    let sel = Selection::face(outer, holes).unwrap();
    region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(4.0, false), 0.0).unwrap()
}

pub(super) fn t_pocket() -> Vec<Point2> {
    poly(&[(-15.0, -50.0), (15.0, -50.0), (15.0, 20.0), (50.0, 20.0), (50.0, 50.0), (-50.0, 50.0), (-50.0, 20.0), (-15.0, 20.0)])
}

pub(super) fn center(r: &KernelRegion) -> &Region {
    r.planar().unwrap().center()
}

/// The spiral of a4 on `r` from `at`, with the corner round `round`: its swept region is the disc
/// of its closing lap.
pub(super) fn spiral_clearing(r: &KernelRegion, at: Point2, round: f64, start: f64) -> Clearing {
    let f = field_of(r, &pick(r, at, 3.0), None, round, STEP);
    let v = spiral_guide(r, &f, &SpiralInput::new(STEP, start, TOL).unwrap()).unwrap();
    let m = v.out().unwrap();
    let lap = m.closing();
    let swept = Region::new(vec![Loop::new(lap[..lap.len() - 1].to_vec()).unwrap()]).unwrap();
    Clearing { cuts: vec![m.pts().to_vec()], swept, places: f.places().to_vec() }
}

/// The loops of `r` as closed polylines.
pub(super) fn loops_of(r: &Region) -> Vec<Vec<Point2>> {
    r.loops().iter().map(|l| l.points().iter().chain(l.points().first()).copied().collect()).collect()
}

/// A clearing that cuts the loops of the clearing region `r` (leave 0.2) and sweeps its area.
pub(super) fn loop_clearing(r: &KernelRegion) -> Clearing {
    Clearing { cuts: loops_of(center(r)), swept: center(r).clone(), places: vec![] }
}

pub(super) fn input(kind: LeadKind, r_in: f64, sweep: f64, lift: f64, overlap: f64) -> FinishInput {
    input_out(kind, r_in, sweep, sweep, lift, overlap)
}

/// As [`input`], with the sweep of the lead out `out` apart from the sweep of the lead in.
pub(super) fn input_out(kind: LeadKind, r_in: f64, sweep: f64, out: f64, lift: f64, overlap: f64) -> FinishInput {
    FinishInput::new(LEAVE, TOL, LeadIn::new(kind, r_in, sweep).unwrap(), LeadOut::new(OUT_R, out, lift).unwrap(), overlap).unwrap()
}

pub(super) fn run(lap: &KernelRegion, c: &Clearing, i: &FinishInput) -> Result<Verdict<Finish>, FinishRefusal> {
    finish(lap, &c.swept, &c.cuts, &c.places, i)
}

pub(super) fn dist_to(q: Point2, pl: &[Point2]) -> f64 {
    pl.windows(2).map(|w| seg(q, w[0], w[1])).fold(f64::INFINITY, f64::min)
}

fn seg(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

/// The angle (deg) between the moves `a`-`b` and `b`-`c`.
fn turn(a: Point2, b: Point2, c: Point2) -> f64 {
    let (u, v) = ((b.x - a.x, b.y - a.y), (c.x - b.x, c.y - b.y));
    (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1).abs().to_degrees()
}

/// 720 samples by length on the closed polyline `pl`.
fn samples(pl: &[Point2]) -> Vec<Point2> {
    let lens: Vec<f64> = pl.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).collect();
    let total: f64 = lens.iter().sum();
    let (mut out, mut k, mut acc) = (Vec::new(), 0, 0.0);
    for j in 0..720 {
        let s = total * f64::from(j) / 720.0;
        while k + 1 < lens.len() && acc + lens[k] < s {
            (acc, k) = (acc + lens[k], k + 1);
        }
        let t = if lens[k] > 0.0 { ((s - acc) / lens[k]).clamp(0.0, 1.0) } else { 0.0 };
        out.push(p(pl[k].x + t * (pl[k + 1].x - pl[k].x), pl[k].y + t * (pl[k + 1].y - pl[k].y)));
    }
    out
}

fn signed_area(pl: &[Point2]) -> f64 {
    0.5 * pl.windows(2).map(|w| w[0].x * w[1].y - w[1].x * w[0].y).sum::<f64>()
}

/// The circumradius of three points.
fn circumradius(a: Point2, b: Point2, c: Point2) -> f64 {
    let (ab, bc, ca) = ((b.x - a.x).hypot(b.y - a.y), (c.x - b.x).hypot(c.y - b.y), (a.x - c.x).hypot(a.y - c.y));
    let cross = ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs();
    ab * bc * ca / (2.0 * cross)
}

/// The bound of the rest at `q`: the leave plus the fit tolerance, or the corner bound in a place.
fn bound_at(c: &Clearing, q: Point2) -> f64 {
    let corner = |pl: &CornerPlace| {
        let ([t0, _], v, ce) = (pl.tangents(), pl.vertex(), pl.centre());
        let rho = (ce.x - t0.x).hypot(ce.y - t0.y);
        // The round is tangent to both walls: sin(theta / 2) = rho / |v c|.
        let s = rho / (v.x - ce.x).hypot(v.y - ce.y);
        (LEAVE + rho) / s - rho
    };
    c.places.iter().filter(|pl| pl.place().contains(q)).map(corner).fold(LEAVE, f64::max) + FINISH_FIT_TOL
}

/// Each law of `finish_lap` on one finished plan (climb).
pub(super) fn check_laps(lap: &KernelRegion, c: &Clearing, f: &Finish, overlap: f64, lift: f64) {
    check_laps_way(lap, c, f, overlap, lift, false);
}

/// As [`check_laps`]; `conventional` (#7775, #8539) reverses the turn of each lap and of the lead out.
pub(super) fn check_laps_way(lap: &KernelRegion, c: &Clearing, f: &Finish, overlap: f64, lift: f64, conventional: bool) {
    let loops = loops_of(center(lap));
    assert_eq!(f.laps.len(), loops.len(), "one lap for each wall loop");
    for l in &f.laps {
        let pts = l.lap();
        let home = loops.iter().find(|lp| pts.iter().all(|q| dist_to(*q, lp) <= 1e-9)).expect("each lap runs on one loop");
        // Coverage: 720 of 720 samples of the loop are on the lap.
        let covered = samples(home).iter().filter(|s| dist_to(**s, pts) <= TOL).count();
        assert_eq!(covered, 720, "the lap covers its loop");
        // Direction: the outer lap CCW, the island lap CW (the other way for conventional).
        let back = pts.iter().skip(1).position(|q| (q.x - pts[0].x).hypot(q.y - pts[0].y) <= 1e-9).expect("the lap closes on itself") + 1;
        let a = signed_area(&pts[..=back]);
        assert!(if l.island() != conventional { a < 0.0 } else { a > 0.0 }, "direction: island {} area {a}", l.island());
        let run_on: f64 = pts[back..].windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
        assert!((run_on - overlap).abs() <= 1e-9, "the lap runs on by the overlap: {run_on}");
        // Tangent leads: each joint breaks by less than 1 deg.
        let (li, lo): (&[Point2], Vec<Point2>) = (l.lead_in(), l.lead_out().iter().map(|q| q.0).collect());
        assert!(li.len() >= 2 && lo.len() >= 2);
        assert!((li[li.len() - 1].x - pts[0].x).hypot(li[li.len() - 1].y - pts[0].y) <= 1e-9, "the lead in ends at the lap start");
        assert!((lo[0].x - pts[pts.len() - 1].x).hypot(lo[0].y - pts[pts.len() - 1].y) <= 1e-9, "the lead out starts at the lap end");
        assert!(turn(li[li.len() - 2], pts[0], pts[1]) < 1.0, "the lead in is tangent");
        assert!(turn(pts[pts.len() - 2], lo[0], lo[1]) < 1.0, "the lead out is tangent");
        for w in li.windows(3).chain(lo.windows(3)) {
            assert!(turn(w[0], w[1], w[2]) < 1.0, "a lead is smooth");
        }
        // The lead out: an arc of R5 that turns left (G3; right, G2, for conventional) and rises by the lift.
        for w in lo.windows(3) {
            assert!((circumradius(w[0], w[1], w[2]) - OUT_R).abs() <= 1e-6, "lead out R5");
            assert!(((w[1].x - w[0].x) * (w[2].y - w[1].y) - (w[1].y - w[0].y) * (w[2].x - w[1].x) > 0.0) != conventional, "lead out G3 (G2 conventional)");
        }
        let rise: Vec<f64> = l.lead_out().iter().map(|q| q.1).collect();
        assert!(rise[0] == 0.0 && (rise[rise.len() - 1] - lift).abs() <= 1e-12 && rise.windows(2).all(|w| w[1] >= w[0]), "lift {rise:?}");
        // The leads stay in the cutter-centre area and in cleared material.
        let edge = loops_of(center(lap));
        for q in li.iter().chain(&lo) {
            assert!(center(lap).contains(*q) || edge.iter().any(|e| dist_to(*q, e) <= TOL), "the lead stays in the area: {q:?}");
            let rest = if c.swept.contains(*q) { 0.0 } else { loops_of(&c.swept).iter().map(|e| dist_to(*q, e)).fold(f64::INFINITY, f64::min) };
            assert!(rest <= bound_at(c, *q), "the lead stays in cleared material: {q:?} rest {rest}");
        }
    }
    let r = f.reading;
    assert!(r.rest <= LEAVE + FINISH_FIT_TOL && r.kept >= LEAVE - LEAVE_LOW_MARGIN, "the leave bounds: {r:?}");
}

/// The rest on the walls alone, read by the law: for 720 samples of each lap loop, 0 in the swept
/// region, else the distance to its edge (the stage reading holds the leads too).
fn wall_rest(lap: &KernelRegion, c: &Clearing) -> f64 {
    let edge = loops_of(&c.swept);
    let read = |q: &Point2| if c.swept.contains(*q) { 0.0 } else { edge.iter().map(|e| dist_to(*q, e)).fold(f64::INFINITY, f64::min) };
    loops_of(center(lap)).iter().flat_map(|l| samples(l)).map(|q| read(&q)).fold(0.0, f64::max)
}

/// Each probe of the free inputs on one control; the lead out sweeps `out`, or as the lead in.
fn each_probe(lap: &KernelRegion, c: &Clearing, kind: LeadKind, r_in: f64, out_sweep: Option<f64>, lift: f64) -> Vec<Finish> {
    let mut out = Vec::new();
    for s in SWEEPS {
        for o in OVERLAPS {
            let v = run(lap, c, &input_out(kind, r_in, s, out_sweep.unwrap_or(s), lift, o)).unwrap_or_else(|e| panic!("sweep {s} overlap {o}: {}", e.text()));
            assert!(v.postable(), "{v:?}");
            let f = v.out().unwrap().clone();
            check_laps(lap, c, &f, o, lift);
            out.push(f);
        }
    }
    out
}

#[test]
fn finish_lap_control_1_one_ccw_lap_with_tangent_leads_and_the_leave_of_0_2() {
    let (lap, c) = (lap_region(circle(p(0.0, 0.0), 25.0), vec![]), spiral_clearing(&control1(), p(0.0, 0.0), 0.0, 0.0));
    // The walls read the leave, and with the lead out of 17.35 deg the leads read no more.
    let wall = wall_rest(&lap, &c);
    assert!((wall - LEAVE).abs() <= 0.001, "the wall rest {wall}");
    // The lead out sweeps 17.35 deg (recommended; the maintainer decides).
    for (k, f) in each_probe(&lap, &c, LeadKind::Arc, OUT_R, Some(LEAD_OUT_SWEEP), LIFT).iter().enumerate() {
        // A lead of 15 deg starts 0.17 in from the lap, inside the leave: no plunge point there.
        assert!(!f.laps[0].island() && f.laps[0].plunge().is_some() == (k >= OVERLAPS.len()), "plunge {k}");
        let r = f.reading;
        assert!((r.rest - LEAVE).abs() <= 0.001 && (r.kept - LEAVE).abs() <= 0.001 && r.rest_in_places == 0.0, "{r:?}");
    }
}

#[test]
fn finish_lap_control_2_one_ccw_lap_with_an_s_lead_and_1_111_in_the_corner_places() {
    let (lap, c) = (lap_region(t_pocket(), vec![]), spiral_clearing(&control2(), p(0.0, 28.0), 2.0, FRAC_PI_2));
    assert_eq!(c.places.len(), 6, "the six T corners");
    let corner = (LEAVE + 2.0) / (PI / 4.0).sin() - 2.0;
    for f in each_probe(&lap, &c, LeadKind::S, OUT_R, None, LIFT) {
        let r = f.reading;
        assert!(r.rest <= LEAVE + FINISH_FIT_TOL && r.rest >= LEAVE - 0.01, "outside the places: {r:?}");
        // The concave rounds of the T are chords up to ARC_TOL nearer than the exact round: the
        // clearing keeps less than the leave minus LEAVE_LOW_TOL there, within LEAVE_LOW_MARGIN.
        assert!(r.kept >= LEAVE - LEAVE_LOW_MARGIN && r.kept < LEAVE - LEAVE_LOW_TOL, "kept {r:?}");
        assert!((r.rest_in_places - corner).abs() <= 0.005, "inside the places {} (bound {corner})", r.rest_in_places);
    }
}

#[test]
fn finish_lap_control_4_the_outer_lap_ccw_then_the_island_lap_cw() {
    let lap = lap_region(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 5.0), 15.0)]);
    let c = loop_clearing(&control4());
    let wall = wall_rest(&lap, &c);
    assert!((wall - LEAVE).abs() <= 0.001, "the wall rest {wall}");
    // Control 4 lifts 0 at the lead out (recommended; the maintainer decides).
    for f in each_probe(&lap, &c, LeadKind::Arc, OUT_R, None, 0.0) {
        assert_eq!(f.laps.iter().map(|l| l.island()).collect::<Vec<_>>(), vec![false, true], "outer first, then the island");
        // The walls read the leave; the stage reading holds the leads too, which read the distance
        // to a clearing cut where it is below the bound (high, never low): 0.2031 at 45 and 90 deg.
        let r = f.reading;
        assert!(r.rest <= LEAVE + FINISH_FIT_TOL && r.rest >= wall - 0.001 && (r.kept - LEAVE).abs() <= 0.001, "{r:?}");
    }
}
