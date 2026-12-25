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
use camcraft_pathkernel::fit::{FitArc, FitPart, fit_lap, fit_round};
use camcraft_pathkernel::plan::{FinishRun, FinishStep};
use camcraft_pathkernel::{PlanePoint, ToolShape, Verdict};
use std::f64::consts::{PI, TAU};

const FEEDS: (f64, f64, f64) = (1000.0, 300.0, 500.0);
/// The level is 2 under the stock top (setup Z 0); the lap is on the floor.
pub(super) const FLOOR: f64 = -2.0;

pub(super) fn p(x: f64, y: f64) -> Point2 {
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

pub(super) fn run(pts: Vec<PlanePoint>) -> FinishRun {
    let arcs = fit(&pts);
    FinishRun::new(pts, arcs).unwrap()
}

const LEAD: f64 = 5.0;
const RISE: f64 = 0.5;

/// The three runs of a lap R20 about the origin from (20, 0) counter-clockwise, with a lead in R5 from the inside and a lead out R5 that rises by 0.5.
pub(super) fn runs() -> [Vec<PlanePoint>; 3] {
    let o = p(20.0 - LEAD, 0.0);
    [circle(o, LEAD, -PI / 3.0, PI / 3.0, 0.0, 120), circle(p(0.0, 0.0), 20.0, 0.0, TAU, 0.0, 720), circle(o, LEAD, 0.0, PI / 6.0, RISE, 60)]
}

fn lap(a: Vec<PlanePoint>, b: Vec<PlanePoint>, c: Vec<PlanePoint>) -> FinishStep {
    FinishStep::new(run(a), run(b), run(c)).unwrap()
}

/// An air entry that ends at `at` on the floor, then `finish`, then the exit.
pub(super) fn plan_at(at: Point2, finish: FinishStep) -> Plan {
    plan_from(PlanePoint::flat(at).unwrap(), finish)
}

/// An air entry that ends at `at` (a depth over the floor), then `finish`, then the exit.
fn plan_from(at: PlanePoint, finish: FinishStep) -> Plan {
    let square = Region::new(vec![Loop::new(vec![p(-50.0, -50.0), p(50.0, -50.0), p(50.0, 50.0), p(-50.0, 50.0)]).unwrap()]).unwrap();
    let choice = EntryChoice::new(EntryKind::Air, 2.0, vec![]).unwrap();
    let tool = ToolShape::disc(4.0, 0.0, false, 20.0).unwrap();
    let e = Entry::new(EntryKind::Air, vec![], vec![at], Proof::InAir(Area::new(square).unwrap()), &choice, tool).unwrap();
    Plan::new(vec![Step::Entry(e), Step::Finish(finish), Step::Exit(Exit::new(None, 10.0 - FLOOR, -FLOOR).unwrap())]).unwrap()
}

pub(super) fn emit(plan: &Plan) -> Result<Emitted, EmitRefusal> {
    let f = EmitFeeds::new(FEEDS.0, FEEDS.1, FEEDS.2).unwrap();
    emit_plan(plan, WorkPlane::setup_xy(FLOOR).unwrap(), EmitHeights::new(10.0, 0.0).unwrap(), f)
}

pub(super) fn start() -> Point2 {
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
    let arcs: Vec<FitArc> = [f.lead_in(), f.lap(), f.lead_out()].iter().flat_map(|r| r.parts().iter().filter_map(|x| x.arc())).collect();
    assert!([f.lead_in(), f.lap(), f.lead_out()].iter().all(|r| r.parts().iter().all(|x| !x.is_line())), "a round lap has no line part");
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

/// The points of a line from `a` to `b`, one every 0.5 mm, at depth 0.
fn line(a: Point2, b: Point2) -> Vec<PlanePoint> {
    let n = ((b.x - a.x).hypot(b.y - a.y) / 0.5).ceil().max(1.0) as usize;
    (0..=n).map(|k| k as f64 / n as f64).map(|t| PlanePoint::flat(p(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)).unwrap()).collect()
}

/// #7800: a stadium lap from (20, 0) counter-clockwise: straight walls at
/// X +-20 joined by half circles R20 about (0, +-10); the lead in and the
/// lead out of [`runs`] fit it at (20, 0).
pub(super) fn stadium() -> Vec<PlanePoint> {
    let mut lap = line(p(20.0, 0.0), p(20.0, 10.0));
    let mut more = |v: Vec<PlanePoint>| lap.extend(v.into_iter().skip(1));
    more(circle(p(0.0, 10.0), 20.0, 0.0, PI, 0.0, 360));
    more(line(p(-20.0, 10.0), p(-20.0, -10.0)));
    more(circle(p(0.0, -10.0), 20.0, PI, PI, 0.0, 360));
    more(line(p(20.0, -10.0), p(20.0, 0.0)));
    lap
}

pub(super) fn lap_parts(pts: &[PlanePoint]) -> Vec<FitPart> {
    let run: Vec<(Point2, f64)> = pts.iter().map(|q| (q.at(), q.depth())).collect();
    match fit_lap(&run).unwrap() {
        Verdict::Done { out, .. } => out,
        other => panic!("the fit of a lap: {other:?}"),
    }
}

/// Law (#7800): each line part of a lap is one G1 move at the cut feed on
/// the floor, each arc part one G2/G3 move, in the order of the parts; the
/// moves run along the proved points of the lap.
#[test]
fn a_finish_lap_with_straight_walls_becomes_one_g1_move_for_each_line_part() {
    let [a, _, c] = runs();
    let pts = stadium();
    let parts = lap_parts(&pts);
    assert!(parts.iter().filter(|x| x.is_line()).count() >= 3 && parts.iter().any(|x| !x.is_line()), "{parts:?}");
    let f = FinishStep::new(run(a), FinishRun::with_parts(pts, parts.clone()).unwrap(), run(c)).unwrap();
    let out = emit(&plan_at(start(), f.clone())).unwrap();
    let moves = &out.path.moves[out.finish_moves[0].clone()];
    let n_in = f.lead_in().parts().len();
    let lap = &moves[n_in..n_in + parts.len()];
    for (m, part) in lap.iter().zip(&parts) {
        assert_eq!((m.kind, m.feed), (MoveKind::Feed, Some(FEEDS.0)), "{m:?}");
        assert!((m.from.z - FLOOR).abs() < 1e-9 && (m.to.z - FLOOR).abs() < 1e-9, "on the floor: {m:?}");
        assert!((m.to.x - part.to().x).hypot(m.to.y - part.to().y) < 1e-9, "ends where its part ends: {m:?}");
        assert_eq!(m.arc.is_none(), part.is_line(), "a line part is a G1 move, an arc part a G2/G3 move: {m:?}");
    }
    assert_eq!(moves.len(), n_in + parts.len() + f.lead_out().parts().len(), "one move for each part");
}

/// Law (refusal `FINISH_LINE_FIT`): a proved point 0.006 off its line part
/// (just over the fit tolerance 0.005) is not replaced by the line in silence.
#[test]
fn a_line_part_off_its_proved_points_is_refused_by_name() {
    let [a, _, c] = runs();
    let mut pts = stadium();
    let parts = lap_parts(&pts);
    let q = pts[5];
    pts[5] = PlanePoint::new(p(q.at().x - 0.006, q.at().y), q.depth()).unwrap();
    let f = FinishStep::new(run(a), FinishRun::with_parts(pts, parts).unwrap(), run(c)).unwrap();
    let r = emit(&plan_at(start(), f)).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (FINISH_LINE_FIT, Some(1)));
}

/// Law (refusal `FINISH_LINE_FIT`): a lap whose points do not hold the end
/// of a part (here the end of the first line part) is refused: no part is
/// written without the points that it replaces.
#[test]
fn a_part_that_ends_on_no_proved_point_is_refused_by_name() {
    let [a, _, c] = runs();
    let mut pts = stadium();
    let parts = lap_parts(&pts);
    let end = parts.iter().find(|x| x.is_line()).map(FitPart::to).unwrap();
    let k = pts.iter().position(|q| (q.at().x - end.x).hypot(q.at().y - end.y) < 1e-12).unwrap();
    assert!(k > 0 && k + 1 < pts.len(), "a line part that ends inside the lap");
    pts.remove(k);
    let f = FinishStep::new(run(a), FinishRun::with_parts(pts, parts).unwrap(), run(c)).unwrap();
    let r = emit(&plan_at(start(), f)).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (FINISH_LINE_FIT, Some(1)));
}

/// The fit parts of the lap and the lap with each point as given: the
/// plan of a lap whose points were changed after its fit.
pub(super) fn changed_lap(pts: Vec<PlanePoint>, parts: Vec<FitPart>) -> FinishStep {
    let [a, _, c] = runs();
    FinishStep::new(run(a), FinishRun::with_parts(pts, parts).unwrap(), run(c)).unwrap()
}

/// Law (refusal `FINISH_ARC_FIT`, #7800): in a lap with line parts, each arc
/// part is checked against the proved points it replaces: a point of the
/// first half circle 0.01 inside its arc is refused by the arc's name.
#[test]
fn an_arc_part_off_its_proved_points_among_lines_is_refused_by_name() {
    let mut pts = stadium();
    let parts = lap_parts(&pts);
    // The top of the first half circle, (0, 30), moved in towards (0, 10).
    let k = pts.iter().position(|q| q.at().x.abs() < 1e-9 && (q.at().y - 30.0).abs() < 1e-9).unwrap();
    pts[k] = PlanePoint::new(p(0.0, 29.99), pts[k].depth()).unwrap();
    let r = emit(&plan_at(start(), changed_lap(pts, parts))).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (FINISH_ARC_FIT, Some(1)));
}

/// Law (refusal `FINISH_ARC_FIT`, #7800): an arc part that ends on no
/// proved point (the end of the first half circle removed) is refused by
/// the arc's name, as a line part is by the line's.
#[test]
fn an_arc_part_that_ends_on_no_proved_point_is_refused_by_name() {
    let mut pts = stadium();
    let parts = lap_parts(&pts);
    let end = parts.iter().find(|x| !x.is_line()).map(FitPart::to).unwrap();
    let k = pts.iter().position(|q| (q.at().x - end.x).hypot(q.at().y - end.y) < 1e-12).unwrap();
    assert!(k > 0 && k + 1 < pts.len(), "an arc part that ends inside the lap");
    pts.remove(k);
    let r = emit(&plan_at(start(), changed_lap(pts, parts))).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (FINISH_ARC_FIT, Some(1)));
}

/// Law (refusal `FINISH_LINE_FIT`, #7800): proved points after the end of
/// the last part (out to (23, 0) and back) are not dropped in silence.
#[test]
fn proved_points_after_the_last_part_are_refused_by_name() {
    let mut pts = stadium();
    let parts = lap_parts(&pts);
    pts.extend([p(23.0, 0.0), p(20.0, 0.0)].map(|q| PlanePoint::flat(q).unwrap()));
    let r = emit(&plan_at(start(), changed_lap(pts, parts))).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (FINISH_LINE_FIT, Some(1)));
}

/// Law (#7800): a lap with line parts at a depth over the floor (0.3, with
/// its leads) writes each line move and each arc move of the lap at that
/// depth, and the moves of the finish lap are joined.
#[test]
fn the_line_moves_of_a_lap_over_the_floor_are_at_its_depth() {
    const UP: f64 = 0.3;
    let up = |v: Vec<PlanePoint>| v.into_iter().map(|q| PlanePoint::new(q.at(), q.depth() + UP).unwrap()).collect::<Vec<_>>();
    let [a, _, c] = runs();
    let pts = up(stadium());
    let parts = lap_parts(&pts);
    let f = FinishStep::new(run(up(a)), FinishRun::with_parts(pts, parts).unwrap(), run(up(c))).unwrap();
    let n_in = f.lead_in().parts().len();
    let n_lap = f.lap().parts().len();
    let out = emit(&plan_from(PlanePoint::new(start(), UP).unwrap(), f)).unwrap();
    let moves = &out.path.moves[out.finish_moves[0].clone()];
    let lap = &moves[n_in..n_in + n_lap];
    assert!(lap.iter().filter(|m| m.arc.is_none()).count() >= 3 && lap.iter().any(|m| m.arc.is_some()), "the lines of the walls and the arcs of the ends: {lap:?}");
    for m in lap {
        assert!((m.from.z - (FLOOR + UP)).abs() < 1e-9 && (m.to.z - (FLOOR + UP)).abs() < 1e-9, "a line or an arc at the depth of its run: {m:?}");
    }
    for w in moves.windows(2) {
        assert!((w[0].to.x - w[1].from.x).hypot(w[0].to.y - w[1].from.y).hypot(w[0].to.z - w[1].from.z) < 1e-6, "moves are joined: {w:?}");
    }
}

/// Law (#7800): a proved point 0.004 off its line part, inside the fit
/// tolerance 0.005, is replaced by the line: the lap is written, one G1
/// move for each line part.
#[test]
fn a_line_part_within_the_fit_tolerance_of_its_points_is_written() {
    let mut pts = stadium();
    let parts = lap_parts(&pts);
    let q = pts[5];
    pts[5] = PlanePoint::new(p(q.at().x - 0.004, q.at().y), q.depth()).unwrap();
    let f = changed_lap(pts, parts.clone());
    let n_in = f.lead_in().parts().len();
    let out = emit(&plan_at(start(), f)).unwrap();
    let moves = &out.path.moves[out.finish_moves[0].clone()];
    let lines = moves[n_in..n_in + parts.len()].iter().filter(|m| m.arc.is_none()).count();
    assert_eq!(lines, parts.iter().filter(|x| x.is_line()).count(), "one G1 move for each line part");
}

/// #7800: a lap from (20, 0) counter-clockwise that ends on an arc: a
/// quarter circle R10 about (10, 0), a wall at Y 10, a half circle R10
/// about (-10, 0), a wall at Y -10 and a quarter circle back to (20, 0).
fn pill() -> Vec<PlanePoint> {
    let mut lap = circle(p(10.0, 0.0), 10.0, 0.0, PI / 2.0, 0.0, 180);
    let mut more = |v: Vec<PlanePoint>| lap.extend(v.into_iter().skip(1));
    more(line(p(10.0, 10.0), p(-10.0, 10.0)));
    more(circle(p(-10.0, 0.0), 10.0, PI / 2.0, PI, 0.0, 360));
    more(line(p(-10.0, -10.0), p(10.0, -10.0)));
    more(circle(p(10.0, 0.0), 10.0, -PI / 2.0, PI / 2.0, 0.0, 180));
    lap
}

/// Law (refusal `FINISH_ARC_FIT`, #7800): proved points after the end of a
/// last part that is an arc are refused by the arc's name.
#[test]
fn proved_points_after_a_last_arc_part_are_refused_by_its_name() {
    let mut pts = pill();
    let parts = lap_parts(&pts);
    assert!(parts.iter().any(FitPart::is_line) && parts.last().is_some_and(|x| !x.is_line()), "a lap with lines that ends on an arc: {parts:?}");
    assert!(emit(&plan_at(start(), changed_lap(pts.clone(), parts.clone()))).is_ok(), "the lap as fitted is written");
    pts.extend([p(23.0, 0.0), p(20.0, 0.0)].map(|q| PlanePoint::flat(q).unwrap()));
    let r = emit(&plan_at(start(), changed_lap(pts, parts))).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (FINISH_ARC_FIT, Some(1)));
}
