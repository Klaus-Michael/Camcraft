//! Laws of the finish lap of the converter (#7613, #4895 step a7 and the fit
//! stage): the lead in, the lap and the lead out of one finish step are one
//! G2/G3 move for each fit arc, at the cut feed, each within the fit
//! tolerance 0.005 of its kernel arc; a lap that cannot be shown within the
//! tolerance, that would be a straight move, or that does not start where
//! the tool stands is refused by name and gives no toolpath.

use super::entry_arcs::ENTRY_FIT_TOL;
use super::*;
use crate::cl::MoveKind;
use crate::geo2d::{Loop, Point2, Region};
use camcraft_pathkernel::entry::{Area, Entry, EntryChoice, EntryKind, Exit, Proof};
use camcraft_pathkernel::fit::{FitArc, fit_round};
use camcraft_pathkernel::plan::{FinishRun, FinishStep};
use camcraft_pathkernel::{PlanePoint, ToolShape, Verdict};
use std::f64::consts::{PI, TAU};

const FEEDS: (f64, f64, f64) = (1000.0, 300.0, 500.0);
/// The level is 2 under the stock top (setup Z 0); the lap is on the floor.
const FLOOR: f64 = -2.0;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// The points of a circle (centre `c`, radius `r`) from angle `a0` over `sweep` in `n` chords, rising by `rise` over the sweep.
fn circle(c: Point2, r: f64, a0: f64, sweep: f64, rise: f64, n: usize) -> Vec<PlanePoint> {
    (0..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let a = a0 + sweep * t;
            PlanePoint::new(p(c.x + r * a.cos(), c.y + r * a.sin()), rise * t).unwrap()
        })
        .collect()
}

fn fit(pts: &[PlanePoint]) -> Vec<FitArc> {
    let run: Vec<(Point2, f64)> = pts.iter().map(|q| (q.at(), q.depth())).collect();
    match fit_round(&run).unwrap() {
        Verdict::Done { out, .. } => out,
        other => panic!("the fit of a round run: {other:?}"),
    }
}

fn run(pts: Vec<PlanePoint>) -> FinishRun {
    let arcs = fit(&pts);
    FinishRun::new(pts, arcs).unwrap()
}

const LEAD: f64 = 5.0;
const RISE: f64 = 0.5;

/// The three runs of a lap R20 about the origin from (20, 0) counter-clockwise, with a lead in R5 from the inside and a lead out R5 that rises by 0.5.
fn runs() -> [Vec<PlanePoint>; 3] {
    let o = p(20.0 - LEAD, 0.0);
    [circle(o, LEAD, -PI / 3.0, PI / 3.0, 0.0, 120), circle(p(0.0, 0.0), 20.0, 0.0, TAU, 0.0, 720), circle(o, LEAD, 0.0, PI / 6.0, RISE, 60)]
}

fn lap(a: Vec<PlanePoint>, b: Vec<PlanePoint>, c: Vec<PlanePoint>) -> FinishStep {
    FinishStep::new(run(a), run(b), run(c)).unwrap()
}

/// An air entry that ends at `at` on the floor, then `finish`, then the exit.
fn plan_at(at: Point2, finish: FinishStep) -> Plan {
    let square = Region::new(vec![Loop::new(vec![p(-50.0, -50.0), p(50.0, -50.0), p(50.0, 50.0), p(-50.0, 50.0)]).unwrap()]).unwrap();
    let choice = EntryChoice::new(EntryKind::Air, 2.0, vec![]).unwrap();
    let tool = ToolShape::disc(4.0, 0.0, false, 20.0).unwrap();
    let e = Entry::new(EntryKind::Air, vec![], vec![PlanePoint::flat(at).unwrap()], Proof::InAir(Area::new(square).unwrap()), &choice, tool).unwrap();
    Plan::new(vec![Step::Entry(e), Step::Finish(finish), Step::Exit(Exit::new(None, 10.0 - FLOOR, -FLOOR).unwrap())]).unwrap()
}

fn emit(plan: &Plan) -> Result<Emitted, EmitRefusal> {
    let f = EmitFeeds::new(FEEDS.0, FEEDS.1, FEEDS.2).unwrap();
    emit_plan(plan, WorkPlane::setup_xy(FLOOR).unwrap(), EmitHeights::new(10.0, 0.0).unwrap(), f)
}

fn start() -> Point2 {
    runs()[0][0].at()
}

fn standard() -> (Plan, FinishStep) {
    let [a, b, c] = runs();
    let f = lap(a, b, c);
    (plan_at(start(), f.clone()), f)
}

/// Law: each fit arc of the lead in, the lap and the lead out is one G2/G3
/// move at the cut feed, in order, with no line move among them; each is
/// within 0.005 of its kernel arc (measured here at 1000 fractions of the
/// sweep, independently of the converter's own bound), in the sense of the
/// kernel arc, and the lead out rises on its arc by its lift.
#[test]
fn a_finish_lap_becomes_one_g2_g3_move_for_each_arc() {
    let (plan, f) = standard();
    let out = emit(&plan).unwrap();
    assert_eq!((out.finishes, out.finish_moves.len(), out.entries, out.exits), (1, 1, 1, 1));
    let moves = &out.path.moves[out.finish_moves[0].clone()];
    let arcs: Vec<&FitArc> = f.lead_in().arcs().iter().chain(f.lap().arcs()).chain(f.lead_out().arcs()).collect();
    assert!(arcs.len() >= 4, "a lead in, a lap of two or three arcs, a lead out: {}", arcs.len());
    assert_eq!(moves.len(), arcs.len(), "one move for each arc");
    for (m, a) in moves.iter().zip(&arcs) {
        let arc = m.arc.unwrap_or_else(|| panic!("a line move among the finish arcs: {m:?}"));
        assert_eq!((m.kind, m.feed, arc.ccw), (MoveKind::Feed, Some(FEEDS.0), a.sweep() > 0.0));
        let mut worst = 0.0f64;
        for k in 0..=1000 {
            let t = f64::from(k) / 1000.0;
            let q = arc.point_at(m.from, m.to, t).unwrap();
            let (at, d) = a.point(t);
            worst = worst.max((q.x - at.x).hypot(q.y - at.y).hypot(q.z - (d + FLOOR)));
        }
        assert!(worst <= ENTRY_FIT_TOL, "an arc move {worst} off its kernel arc");
    }
    let last = moves.last().unwrap().to;
    assert!((last.z - (FLOOR + RISE)).abs() < 1e-9, "the lead out rises by its lift: {last:?}");
    assert!(moves[0].from.x == start().x && (moves[0].from.y - start().y).abs() < 1e-9, "the lap starts at the lead in start");
    for w in moves.windows(2) {
        assert!((w[0].to.x - w[1].from.x).hypot(w[0].to.y - w[1].from.y).hypot(w[0].to.z - w[1].from.z) < 1e-6, "moves are joined");
    }
    assert!(out.path.moves.last().unwrap().to.z >= 10.0 - 1e-9, "the exit ends clear");
}

/// Law (refusal `FINISH_ARC_FIT`): a lap whose proved points are coarse
/// chords (every 10 degrees: 0.076 off the R20 arc) is not replaced by the
/// arcs in silence: the arcs would leave the proved moves by more than 0.005.
#[test]
fn a_finish_lap_proved_as_coarse_chords_is_refused_by_name() {
    let [a, b, c] = runs();
    let coarse: Vec<PlanePoint> = b.iter().step_by(20).copied().chain(b.last().copied()).collect();
    let arcs = fit(&b);
    let f = FinishStep::new(run(a), FinishRun::new(coarse, arcs).unwrap(), run(c)).unwrap();
    let r = emit(&plan_at(start(), f)).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (FINISH_ARC_FIT, Some(1)));
}

/// Law (refusal `FINISH_ARC_FIT`): the same refusal for the lead in and for
/// the lead out, and for a run that holds a point off its arc by 0.01.
#[test]
fn a_lead_off_its_arcs_is_refused_by_name() {
    let [a, b, c] = runs();
    for which in 0..2 {
        let (mut x, mut z) = (a.clone(), c.clone());
        let bad = if which == 0 { &mut x } else { &mut z };
        let k = bad.len() / 2;
        let q = bad[k];
        bad[k] = PlanePoint::new(p(q.at().x + 0.01, q.at().y), q.depth()).unwrap();
        let arcs = if which == 0 { fit(&a) } else { fit(&c) };
        let (x, z) = if which == 0 { (FinishRun::new(x, arcs).unwrap(), run(c.clone())) } else { (run(a.clone()), FinishRun::new(z, arcs).unwrap()) };
        let f = FinishStep::new(x, run(b.clone()), z).unwrap();
        let r = emit(&plan_at(start(), f)).map(|_| ()).unwrap_err();
        assert_eq!((r.reason(), r.step()), (FINISH_ARC_FIT, Some(1)), "lead {which}");
    }
}

/// Law (refusal `FINISH_ARC_CHORD`): an arc that the path would hold as a
/// straight move (0.9 of a half turn of radius 0.0004 is a chord under the
/// 0.001 arc floor) is refused, never a silent chord.
#[test]
fn a_finish_arc_the_path_would_write_as_a_line_is_refused_by_name() {
    let [_, b, c] = runs();
    let tiny = circle(p(20.0 - 0.0004, 0.0), 0.0004, -0.9 * PI, 0.9 * PI, 0.0, 12);
    let f = lap(tiny.clone(), b, c);
    let r = emit(&plan_at(tiny[0].at(), f)).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (FINISH_ARC_CHORD, Some(1)));
}

/// Law (refusal `STEP_OFF_TOOL`): a lap whose lead in does not start where
/// the tool stands is refused at the finish step; no move is written.
#[test]
fn a_finish_lap_off_the_tool_is_refused_by_name() {
    let (_, f) = standard();
    let r = emit(&plan_at(p(start().x + 0.1, start().y), f)).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (STEP_OFF_TOOL, Some(1)));
}

/// Law: the finish lap is checked at its true place (#4559): a plane that is
/// not the setup XY plane is refused, as for each other step.
#[test]
fn a_finish_lap_in_a_tilted_plane_is_refused_by_name() {
    let (plan, _) = standard();
    let f = EmitFeeds::new(FEEDS.0, FEEDS.1, FEEDS.2).unwrap();
    let tilted = WorkPlane::planar([0.0, 0.0, FLOOR], [0.0, 0.6, 0.8], [1.0, 0.0, 0.0]).unwrap();
    let r = emit_plan(&plan, tilted, EmitHeights::new(10.0, 0.0).unwrap(), f).map(|_| ()).unwrap_err();
    assert_eq!(r.reason(), NOT_SETUP_XY);
}
