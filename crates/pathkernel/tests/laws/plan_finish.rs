//! #7613: the finish step of a plan. One finish lap (lead in, lap, lead out)
//! is one step, held as the proved points and the arcs of the fit stage. It
//! takes the place of a cut in the step law (`plan.rs`). Each refusal is
//! pinned by name: a run whose arcs do not run along its points from end to
//! end, runs that do not join, a finish lap with no entry or stay-down link
//! before it, a plan that ends after a finish lap.

use super::common::{pts, square_region, tool};
use camcraft_pathkernel::entry::{Area, Entry, EntryChoice, EntryKind, Exit, Proof};
use camcraft_pathkernel::fit::{FitArc, FitPart, fit_round};
use camcraft_pathkernel::link::Hop;
use camcraft_pathkernel::plan::{BAD_FINISH_RUN, FINISH_LINE_NOT_FLAT, FINISH_RUNS_APART, FINISH_WITHOUT_ENTRY, FinishRun, FinishStep, NO_EXIT, Plan, STRAY_EXIT, Step};
use camcraft_pathkernel::{PlanePoint, Point2};
use std::f64::consts::{PI, TAU};

/// The points of a circle (centre `c`, radius `r`) from angle `a0` over `sweep`, one every half degree, rising by `rise` over the sweep.
fn circle(c: Point2, r: f64, a0: f64, sweep: f64, rise: f64) -> Vec<PlanePoint> {
    let n = (sweep.abs() / (PI / 360.0)).ceil() as usize;
    (0..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let a = a0 + sweep * t;
            PlanePoint::new(Point2::new(c.x + r * a.cos(), c.y + r * a.sin()), rise * t).unwrap()
        })
        .collect()
}

fn fit(p: &[PlanePoint]) -> Vec<FitArc> {
    let run: Vec<(Point2, f64)> = p.iter().map(|q| (q.at(), q.depth())).collect();
    match fit_round(&run).unwrap() {
        camcraft_pathkernel::Verdict::Done { out, .. } => out,
        other => panic!("the fit of a round run: {other:?}"),
    }
}

fn run(p: Vec<PlanePoint>) -> FinishRun {
    let arcs = fit(&p);
    FinishRun::new(p, arcs).unwrap()
}

/// The lap R20 about the origin from (20, 0) counter-clockwise, with a lead in R5 from the inside and a lead out R5 that rises 0.5.
pub fn parts() -> [Vec<PlanePoint>; 3] {
    let o = Point2::new(15.0, 0.0);
    [circle(o, 5.0, -PI / 3.0, PI / 3.0, 0.0), circle(Point2::new(0.0, 0.0), 20.0, 0.0, TAU, 0.0), circle(o, 5.0, 0.0, PI / 6.0, 0.5)]
}

pub fn step() -> FinishStep {
    let [a, b, c] = parts();
    FinishStep::new(run(a), run(b), run(c)).unwrap()
}

fn entry() -> Step {
    let c = EntryChoice::new(EntryKind::Air, 2.0, vec![]).unwrap();
    let proof = Proof::InAir(Area::new(square_region(-1.0, -1.0, 20.0)).unwrap());
    Step::Entry(Entry::new(EntryKind::Air, vec![], pts(&[(0.0, 0.0)]), proof, &c, tool(3.0, false)).unwrap())
}

fn exit() -> Step {
    Step::Exit(Exit::new(None, 5.0, 0.0).unwrap())
}

fn stay() -> Step {
    Step::Link(Hop::stay(vec![Point2::new(5.0, 1.0)]).unwrap())
}

fn law(steps: Vec<Step>) -> Result<(), &'static str> {
    Plan::new(steps).map(|_| ()).map_err(|e| e.reason())
}

#[test]
fn a_plan_holds_the_entry_the_finish_laps_and_the_exit() {
    let f = || Step::Finish(step());
    assert!(law(vec![entry(), f(), exit()]).is_ok());
    assert!(law(vec![entry(), f(), stay(), f(), exit()]).is_ok());
    let plan = Plan::new(vec![entry(), f(), exit()]).unwrap();
    assert!(matches!(plan.steps()[1], Step::Finish(_)));
}

#[test]
fn a_finish_lap_follows_an_entry_or_a_stay_down_link() {
    let f = || Step::Finish(step());
    assert_eq!(law(vec![f(), exit()]).unwrap_err(), FINISH_WITHOUT_ENTRY);
    assert_eq!(law(vec![entry(), f(), f(), exit()]).unwrap_err(), FINISH_WITHOUT_ENTRY);
    assert_eq!(law(vec![entry(), f(), exit(), f(), exit()]).unwrap_err(), FINISH_WITHOUT_ENTRY);
}

#[test]
fn a_plan_does_not_end_after_a_finish_lap_and_a_finish_lap_does_not_exit_itself() {
    assert_eq!(law(vec![entry(), Step::Finish(step())]).unwrap_err(), NO_EXIT);
    assert_eq!(law(vec![entry(), exit()]).unwrap_err(), STRAY_EXIT);
}

#[test]
fn a_run_needs_arcs_that_run_along_its_points_from_end_to_end() {
    let [a, ..] = parts();
    let arcs = fit(&a);
    let bad = |p: Vec<PlanePoint>, arcs: Vec<FitArc>| FinishRun::new(p, arcs).map(|_| ()).map_err(|e| e.reason());
    assert!(bad(a.clone(), arcs.clone()).is_ok());
    assert_eq!(bad(a.clone(), vec![]).unwrap_err(), BAD_FINISH_RUN, "no arc");
    assert_eq!(bad(vec![a[0]], arcs.clone()).unwrap_err(), BAD_FINISH_RUN, "one point");
    assert_eq!(bad(vec![], arcs.clone()).unwrap_err(), BAD_FINISH_RUN, "no point");
    // The points start and end elsewhere than the arcs.
    assert_eq!(bad(a[1..].to_vec(), arcs.clone()).unwrap_err(), BAD_FINISH_RUN, "first point off the first arc");
    assert_eq!(bad(a[..a.len() - 1].to_vec(), arcs.clone()).unwrap_err(), BAD_FINISH_RUN, "last point off the last arc");
    // A depth that differs from the arcs' depth (the lead out rises).
    let lifted: Vec<PlanePoint> = a.iter().map(|q| PlanePoint::new(q.at(), q.depth() + 0.1).unwrap()).collect();
    assert_eq!(bad(lifted, arcs).unwrap_err(), BAD_FINISH_RUN, "depth off the arcs");
}

#[test]
fn the_arcs_of_a_run_meet_end_to_start() {
    let origin = Point2::new(0.0, 0.0);
    let q1 = circle(origin, 20.0, 0.0, PI / 2.0, 0.0);
    let q2 = circle(origin, 20.0, PI / 2.0, PI / 2.0, 0.0);
    let q3 = circle(origin, 20.0, PI, PI / 2.0, 0.0);
    let a1 = fit(&q1);
    let a2 = fit(&q2);
    let a3 = fit(&q3);
    assert_eq!(a1.len(), 1);
    assert_eq!(a2.len(), 1);
    assert_eq!(a3.len(), 1);

    // Control: two consecutive arcs that meet end-to-start are accepted.
    let joined_pts = vec![q1[0], *q2.last().unwrap()];
    assert!(FinishRun::new(joined_pts, vec![a1[0], a2[0]]).is_ok());

    // XY gap at the joint: first arc starts at pts.first() and last arc ends at pts.last(),
    // so only the arcs.windows(2) joint check refuses.
    let gapped_pts = vec![q1[0], *q3.last().unwrap()];
    let gapped_arcs = vec![a1[0], a3[0]];
    assert!(gapped_pts[0].near(&PlanePoint::new(gapped_arcs[0].from(), gapped_arcs[0].start_depth()).unwrap()));
    assert!(gapped_pts[1].near(&PlanePoint::new(gapped_arcs[1].to(), gapped_arcs[1].end_depth()).unwrap()));
    assert!(
        !PlanePoint::new(gapped_arcs[0].to(), gapped_arcs[0].end_depth())
            .unwrap()
            .near(&PlanePoint::new(gapped_arcs[1].from(), gapped_arcs[1].start_depth()).unwrap())
    );
    assert_eq!(
        FinishRun::new(gapped_pts, gapped_arcs).map(|_| ()).map_err(|e| e.reason()).unwrap_err(),
        BAD_FINISH_RUN,
        "XY gap between consecutive arcs"
    );

    // Depth-only gap at the joint: XY endpoints coincide, outer endpoints match, only joint depth differs.
    let q1_rise = circle(origin, 20.0, 0.0, PI / 2.0, 0.5);
    let a1_rise = fit(&q1_rise);
    assert_eq!(a1_rise.len(), 1);
    let depth_gap_pts = vec![q1_rise[0], *q2.last().unwrap()];
    let depth_gap_arcs = vec![a1_rise[0], a2[0]];
    assert!(depth_gap_pts[0].near(&PlanePoint::new(depth_gap_arcs[0].from(), depth_gap_arcs[0].start_depth()).unwrap()));
    assert!(depth_gap_pts[1].near(&PlanePoint::new(depth_gap_arcs[1].to(), depth_gap_arcs[1].end_depth()).unwrap()));
    assert_eq!(
        FinishRun::new(depth_gap_pts, depth_gap_arcs).map(|_| ()).map_err(|e| e.reason()).unwrap_err(),
        BAD_FINISH_RUN,
        "depth gap between consecutive arcs"
    );
}

#[test]
fn the_runs_of_a_lap_join() {
    let [a, b, c] = parts();
    let join = |x: &[PlanePoint], y: &[PlanePoint], z: &[PlanePoint]| {
        FinishStep::new(run(x.to_vec()), run(y.to_vec()), run(z.to_vec())).map(|_| ()).map_err(|e| e.reason())
    };
    assert!(join(&a, &b, &c).is_ok());
    assert_eq!(join(&c, &b, &a).unwrap_err(), FINISH_RUNS_APART, "lead in not at the lap start");
    assert_eq!(join(&a, &b, &a).unwrap_err(), FINISH_RUNS_APART, "lead out not at the lap end");
}

/// #7800: a run of fit parts takes a line part, flat at the depth of its
/// points, that joins the arc before it; a line part in a run that is not
/// flat is refused by name, and the join checks hold for line ends.
#[test]
fn a_flat_run_takes_line_parts_that_join_its_arcs() {
    let origin = Point2::new(0.0, 0.0);
    let q = circle(origin, 20.0, 0.0, PI / 2.0, 0.0);
    let a = fit(&q);
    let corner = *q.last().unwrap();
    let end = PlanePoint::flat(Point2::new(-10.0, 20.0)).unwrap();
    let mut pts = q.clone();
    pts.push(end);
    let parts = vec![FitPart::Arc(a[0]), FitPart::Line(corner.at(), end.at())];
    let run = FinishRun::with_parts(pts.clone(), parts.clone()).unwrap();
    assert_eq!(run.parts(), &parts[..]);
    // The same line in a run whose last point rises is refused by name.
    let mut risen = pts.clone();
    risen[pts.len() - 1] = PlanePoint::new(end.at(), 0.1).unwrap();
    let r = FinishRun::with_parts(risen, parts.clone()).map(|_| ()).map_err(|e| e.reason());
    assert_eq!(r.unwrap_err(), FINISH_LINE_NOT_FLAT);
    // And so is a run whose last point is flat but one point inside rises (the check reads every point).
    let mut inner = pts.clone();
    inner[pts.len() / 2] = PlanePoint::new(inner[pts.len() / 2].at(), 0.1).unwrap();
    let r = FinishRun::with_parts(inner, parts.clone()).map(|_| ()).map_err(|e| e.reason());
    assert_eq!(r.unwrap_err(), FINISH_LINE_NOT_FLAT, "a point inside the run over the depth of the first");
    // A line that does not start where the arc ends, or that ends off the last point.
    let off = vec![FitPart::Arc(a[0]), FitPart::Line(Point2::new(0.0, 19.0), end.at())];
    assert_eq!(FinishRun::with_parts(pts.clone(), off).map(|_| ()).map_err(|e| e.reason()).unwrap_err(), BAD_FINISH_RUN);
    let short = vec![FitPart::Arc(a[0]), FitPart::Line(corner.at(), Point2::new(-5.0, 20.0))];
    assert_eq!(FinishRun::with_parts(pts, short).map(|_| ()).map_err(|e| e.reason()).unwrap_err(), BAD_FINISH_RUN);
}

/// #7800: the flat check reads both ways. In a run at depth 0.3 (a quarter
/// circle R20, then a line to (-10, 20) through (-5, 20)), a point inside
/// the line lowered to 0.2 is refused by name, as a raised one is.
#[test]
fn a_line_part_over_a_lowered_point_is_refused_by_name() {
    const UP: f64 = 0.3;
    let q: Vec<PlanePoint> = circle(Point2::new(0.0, 0.0), 20.0, 0.0, PI / 2.0, 0.0).into_iter().map(|p| PlanePoint::new(p.at(), UP).unwrap()).collect();
    let a = fit(&q);
    let (corner, end) = (q.last().unwrap().at(), Point2::new(-10.0, 20.0));
    let mut pts = q.clone();
    pts.extend([Point2::new(-5.0, 20.0), end].map(|p| PlanePoint::new(p, UP).unwrap()));
    let parts = vec![FitPart::Arc(a[0]), FitPart::Line(corner, end)];
    assert!(FinishRun::with_parts(pts.clone(), parts.clone()).is_ok(), "the flat run at 0.3 is taken");
    let k = pts.len() - 2;
    pts[k] = PlanePoint::new(pts[k].at(), 0.2).unwrap();
    let r = FinishRun::with_parts(pts, parts).map(|_| ()).map_err(|e| e.reason());
    assert_eq!(r.unwrap_err(), FINISH_LINE_NOT_FLAT, "a point inside the line 0.1 under the depth of the run");
}
