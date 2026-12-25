//! #4895 step a9, the Contour laws: the recipe of 2D Contour
//! (`docs/design/path-kernel-k0-rev3.md` 1.2, 4.5 "2D Contour uses this stage alone (one lap for
//! each level)" and 7.2 row a9, `docs/decisions/4895-a9-contour-recipe.md`). The design names no
//! Contour control; the laws are the finish laws of 4.5 and the fit laws of 4.6 on the recipe:
//! one lap for each wall loop (the outer wall CCW, an island CW, 720 of 720 samples, the leads
//! tangent, the lead out R5 with the lift), each round run as arcs within 0.005 and no line move on
//! a round wall, straight walls as line parts (#7776), no clearing stage in the plan, and a refusal
//! of a stage carried by name (also a lap that cannot be judged). The recipe runs only on the new
//! planner.
//!
//! The setup: tool D8 (R 4), the stock left 0.2, the passes that cleared it are the loops of the
//! clearing region (leave 0.2), as in `finish_lap::loop_clearing`.

use super::arc_fit::{check, flat};
use super::boundary_field::{TOL, circle, control2, p, poly};
use super::common::{square_region, tool};
use super::finish_lap::{Clearing, LEAVE, LIFT, OUT_R, OVERLAPS, SWEEPS, center, check_laps_way, lap_region, loops_of, spiral_clearing, t_pocket};
use camcraft_pathkernel::boundary::corner_places;
use camcraft_pathkernel::finish::{BAD_FINISH_INPUT, FINISH_NO_LEAD, FINISH_UNCLEARED, LEAD_OUT_SWEEP, LeadIn, LeadKind};
use camcraft_pathkernel::order::Direction;
use camcraft_pathkernel::recipe_contour::{
    ContourCleared, ContourLeads, ContourPlan, ContourRecipe, ContourRefusal, RECIPE_CONTOUR_NARROW, RECIPE_CONTOUR_OLD, contour_recipe,
};
use camcraft_pathkernel::{
    Bounds, KernelRegion, MaterialSide, PlannerEngine, Point2, Region, Selection, Stage, Verdict, WorkPlane, engine_from_switch, region,
};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The walls of one level and the passes that cleared the stock to the leave before the lap.
pub(super) struct Setup {
    outer: Vec<Point2>,
    holes: Vec<Vec<Point2>>,
    pub(super) sel: Selection,
    pub(super) bounds: Bounds,
    pub(super) clearing: Clearing,
    leave: f64,
}

pub(super) fn setup(outer: Vec<Point2>, holes: Vec<Vec<Point2>>) -> Setup {
    setup_at(outer, holes, LEAVE)
}

/// As [`setup`], the stock left `leave`: the passes cut the loops of the region at that leave.
pub(super) fn setup_at(outer: Vec<Point2>, holes: Vec<Vec<Point2>>, leave: f64) -> Setup {
    let bounds = Bounds::new(Some(square_region(-60.0, -60.0, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
    let sel = Selection::face(outer.clone(), holes.clone()).unwrap();
    let plane = WorkPlane::setup_xy(-4.0).unwrap();
    let rough: KernelRegion = region(&sel, MaterialSide::Inside, &bounds, plane, tool(4.0, false), leave).unwrap();
    let clearing = Clearing { cuts: loops_of(center(&rough)), swept: center(&rough).clone(), places: vec![] };
    Setup { outer, holes, sel, bounds, clearing, leave }
}

pub(super) fn leads(kind: LeadKind, sweep: f64, overlap: f64) -> ContourLeads {
    ContourLeads { lead_in: LeadIn::new(kind, OUT_R, sweep).unwrap(), out_radius: OUT_R, lift: LIFT, overlap }
}

/// `recipe` for a climb lap, or for a conventional one (#7775).
fn way<'a>(s: &'a Setup, l: ContourLeads, conv: bool) -> ContourRecipe<'a> {
    ContourRecipe { direction: if conv { Direction::Conventional } else { Direction::Climb }, ..recipe(s, &s.clearing, l) }
}

pub(super) fn recipe<'a>(s: &'a Setup, c: &'a Clearing, l: ContourLeads) -> ContourRecipe<'a> {
    ContourRecipe {
        engine: PlannerEngine::New,
        selection: &s.sel,
        bounds: &s.bounds,
        plane: WorkPlane::setup_xy(-4.0).unwrap(),
        tool: tool(4.0, false),
        side: MaterialSide::Inside,
        direction: Direction::Climb,
        leave: s.leave,
        tol: TOL,
        cleared: ContourCleared { cuts: &c.cuts, swept: &c.swept, places: &c.places },
        leads: l,
        entry: None,
        blend: None,
    }
}

pub(super) fn refused(rc: &ContourRecipe<'_>) -> ContourRefusal {
    let Err(e) = contour_recipe(rc) else { panic!("the recipe refuses") };
    let t = e.text();
    assert!(!t.contains("inf") && !t.contains("NaN"), "only finite numbers: {t}");
    e
}

fn done(rc: &ContourRecipe<'_>) -> ContourPlan {
    match contour_recipe(rc) {
        Ok(Verdict::Done { out, fallbacks, notes }) => {
            assert!(fallbacks.is_empty() && notes.is_empty(), "no fallback, no note: {fallbacks:?} {notes:?}");
            out
        }
        Ok(Verdict::Incomplete { gaps, .. }) => panic!("incomplete: {gaps:?}"),
        Ok(Verdict::Refused(r)) => panic!("refused verdict: {r}"),
        Err(e) => panic!("refused: {}", e.text()),
    }
}

/// Each law of one plan: the finish laws on the laps (leave 0), the fit laws on each run.
fn check_plan(plan: &ContourPlan, s: &Setup, overlap: f64, conv: bool) {
    let lap = lap_region(s.outer.clone(), s.holes.clone());
    check_laps_way(&lap, &s.clearing, &plan.finish, overlap, LIFT, conv);
    assert_eq!(plan.arcs.len(), plan.finish.laps.len(), "one fit for each lap");
    for (l, a) in plan.finish.laps.iter().zip(&plan.arcs) {
        let lap_arcs: Vec<_> = a.lap.iter().filter_map(|x| x.arc()).collect();
        check(&flat(l.lead_in()), &a.lead_in);
        check(&flat(l.lap()), &lap_arcs);
        check(l.lead_out(), &a.lead_out);
        // Round walls: arcs only, the same turning way as the lap (reversed for conventional), the lap closes (a full turn).
        let ccw = l.island() == conv;
        assert!(a.lap.iter().all(|x| x.arc().is_some_and(|arc| arc.ccw() == ccw)), "the lap turns one way");
        assert!(a.lap.iter().filter_map(|x| x.arc()).map(|arc| arc.sweep().abs()).sum::<f64>() >= TAU - 1e-6, "the arcs go round the wall");
        let o = a.lead_out[0];
        assert!(a.lead_out.len() == 1 && o.ccw() != conv && (o.sweep().abs() - LEAD_OUT_SWEEP).abs() <= 1e-6 && (o.end_depth() - LIFT).abs() <= 1e-12, "{o:?}");
    }
}

const OUTER_R: f64 = 25.0;
const SQUARE: [(f64, f64); 4] = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
const ISLAND: (f64, f64, f64) = (0.0, 5.0, 10.0);

#[test]
fn contour_recipe_a_round_wall_gets_one_ccw_lap_as_arcs_for_each_probe() {
    let s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    for (conv, kind) in [false, true].into_iter().flat_map(|c| [LeadKind::Arc, LeadKind::S].map(|k| (c, k))) {
        for sweep in SWEEPS {
            for overlap in OVERLAPS {
                let plan = done(&way(&s, leads(kind, sweep, overlap), conv));
                assert_eq!(plan.finish.laps.len(), 1);
                check_plan(&plan, &s, overlap, conv);
                let r = plan.finish.reading;
                assert!((r.kept - LEAVE).abs() <= 0.001 && r.rest <= LEAVE + 0.005, "conventional {conv}: {r:?}");
            }
        }
    }
}

#[test]
fn contour_recipe_an_island_gets_its_own_cw_lap_after_the_outer_lap() {
    let (x, y, r) = ISLAND;
    let s = setup(circle(p(0.0, 0.0), 50.0), vec![circle(p(x, y), r)]);
    // Climb, then conventional (#8539): the same walls, the same order, each lap turned the other way.
    for (conv, kind, sweep, overlap) in [false, true].into_iter().flat_map(|c| [LeadKind::Arc, LeadKind::S].into_iter().flat_map(move |k| SWEEPS.into_iter().flat_map(move |w| OVERLAPS.map(move |o| (c, k, w, o))))) {
        let plan = done(&way(&s, leads(kind, sweep, overlap), conv));
        let islands: Vec<bool> = plan.finish.laps.iter().map(|l| l.island()).collect();
        assert_eq!(islands, [false, true], "the outer lap first, then the island (conventional {conv})");
        check_plan(&plan, &s, overlap, conv);
    }
}

#[test]
fn contour_recipe_has_no_clearing_stage_in_its_plan() {
    // The plan holds the finish and its arcs, and no spiral, entry or load reading: the recipe only
    // reads the passes that cleared the stock. Its finish reads those passes, not its own.
    let s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    let plan = done(&recipe(&s, &s.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0)));
    let plunge = plan.finish.laps[0].plunge().expect("the lead in starts in the swept region: a plunge point");
    assert!(s.clearing.swept.contains(plunge), "the plunge point is in cleared material");
    let moved = Clearing { cuts: s.clearing.cuts.clone(), swept: s.clearing.swept.clone(), places: vec![] };
    assert_eq!(done(&recipe(&s, &moved, leads(LeadKind::Arc, SWEEPS[1], 0.0))), plan, "pure in its inputs");
}

#[test]
fn contour_recipe_a_lap_that_cannot_be_judged_is_refused_by_name() {
    // No pass cleared the stock: the finish has no cut to read the rest against.
    let s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    let bare = Clearing { cuts: vec![], swept: Region::empty(), places: vec![] };
    let e = refused(&recipe(&s, &bare, leads(LeadKind::Arc, SWEEPS[1], 0.0)));
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, FINISH_UNCLEARED), "{}", e.text());
    // A pass that left more than the leave on the wall: refused with the reading.
    let far = setup(circle(p(0.0, 0.0), OUTER_R - 1.0), vec![]);
    let e = refused(&recipe(&s, &far.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0)));
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, FINISH_UNCLEARED), "{}", e.text());
    assert!(e.text().contains("reading"), "{}", e.text());
}

#[test]
fn contour_recipe_a_lead_that_fits_nowhere_is_refused_by_name() {
    let s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    let mut l = leads(LeadKind::Arc, SWEEPS[1], 0.0);
    l.lead_in = LeadIn::new(LeadKind::Arc, 1000.0, SWEEPS[1]).unwrap();
    let e = refused(&recipe(&s, &s.clearing, l));
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, FINISH_NO_LEAD), "{}", e.text());
}

#[test]
fn contour_recipe_a_straight_wall_gets_lines_and_the_square_takes_its_corner_places() {
    // #7776: the fit takes lines. The T has straight walls: its lap plans with
    // line parts (the corner places of the control-2 spiral validate the
    // finish, as in the round runs before #7776).
    let s = Setup { clearing: spiral_clearing(&control2(), p(0.0, 28.0), 2.0, FRAC_PI_2), ..setup(t_pocket(), vec![]) };
    let plan = done(&recipe(&s, &s.clearing, leads(LeadKind::S, SWEEPS[1], 0.0)));
    assert!(plan.arcs[0].lap.iter().any(|x| x.is_line()), "the straight walls are line parts: {:?}", plan.arcs[0].lap);
    // A pass on the wall itself (the stock left 0) is not refused at the finish since the a6 blocker fix
    // (the clearing IS the finished contour): the lap is the square, and every part of it is a line.
    let sq = setup_at(poly(&SQUARE), vec![], 0.0);
    let plan = done(&recipe(&sq, &sq.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0)));
    assert!(plan.arcs[0].lap.iter().all(|x| x.is_line()), "a square wall is all line parts: {:?}", plan.arcs[0].lap);
    // The same square left 0.2 by loops of the clearing region: its lap corners are 0.2 * sqrt 2 from
    // the clearing corners, above the leave bound; with no convex corner place the finish refuses.
    // #7776 changed the fit, not the finish: the kernel stays honest without the places.
    let sq = setup(poly(&SQUARE), vec![]);
    let e = refused(&recipe(&sq, &sq.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0)));
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, FINISH_UNCLEARED), "{}", e.text());
    assert!(e.text().contains("reading 0.28"), "{}", e.text());
    // With the corner places of the clearing region at this leave (rho = leave, the rounding an
    // earlier pass may have left), the finish takes the corners and the square plans with its lines.
    let sq = setup(poly(&SQUARE), vec![]);
    let clearing = region(&sq.sel, MaterialSide::Inside, &sq.bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(4.0, false), sq.leave).unwrap();
    let places = corner_places(&clearing, sq.leave, TOL).unwrap();
    assert_eq!(places.len(), 4, "the four sharp corners of the clearing region");
    let with_places = Clearing { cuts: sq.clearing.cuts.clone(), swept: sq.clearing.swept.clone(), places };
    let plan = done(&recipe(&sq, &with_places, leads(LeadKind::Arc, SWEEPS[1], 0.0)));
    assert!(plan.arcs[0].lap.iter().all(|x| x.is_line()), "a square wall is all line parts: {:?}", plan.arcs[0].lap);
}

#[test]
fn contour_recipe_runs_only_on_the_new_planner_and_the_old_planner_is_the_default() {
    let s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    let (unset, _) = engine_from_switch(None);
    assert_eq!(unset, PlannerEngine::Old, "the switch is off by default");
    for engine in [unset, PlannerEngine::default(), PlannerEngine::Old] {
        let mut rc = recipe(&s, &s.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0));
        rc.engine = engine;
        let e = refused(&rc);
        assert_eq!((e.stage(), e.reason()), (Stage::Recipe, RECIPE_CONTOUR_OLD));
    }
}

/// #7775: an outside contour laps the part wall alone (never the stock
/// outline), clockwise (climb with M3, as an island), at the tool radius
/// from the wall, as arcs that turn the same way; its leads lie in the
/// band that the passes cleared.
#[test]
fn contour_recipe_an_outside_contour_laps_the_part_wall_clockwise() {
    let mut s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    let rough: KernelRegion = region(&s.sel, MaterialSide::Outside, &s.bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(4.0, false), LEAVE).unwrap();
    s.clearing = Clearing { cuts: loops_of(center(&rough)), swept: center(&rough).clone(), places: vec![] };
    let mut rc = recipe(&s, &s.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0));
    rc.side = MaterialSide::Outside;
    let plan = done(&rc);
    assert_eq!(plan.finish.laps.len(), 1, "the part wall only, not the stock outline");
    let lap = &plan.finish.laps[0];
    assert!(lap.island(), "the part is a hole of the cutter-centre area");
    for q in lap.lap() {
        assert!((q.x.hypot(q.y) - (OUTER_R + 4.0)).abs() <= TOL, "on the wall at the tool radius: {q:?}");
    }
    let a = &plan.arcs[0];
    let lap_arcs: Vec<_> = a.lap.iter().filter_map(|x| x.arc()).collect();
    check(&flat(lap.lap()), &lap_arcs);
    assert!(a.lap.iter().all(|x| x.arc().is_some_and(|arc| !arc.ccw())), "clockwise round the part, arcs only");
    assert!(lap_arcs.iter().map(|x| x.sweep().abs()).sum::<f64>() >= TAU - 1e-6, "the arcs go round the part");
    for q in lap.lead_in().iter().chain(lap.lead_out().iter().map(|q| &q.0)) {
        assert!(q.x.hypot(q.y) >= OUTER_R + 4.0 - TOL, "a lead stays off the part: {q:?}");
    }
}

/// #7775: an outside contour with no stock in the bounds is refused by
/// the region stage, by name, never laid round an empty band.
#[test]
fn contour_recipe_an_outside_contour_without_stock_is_refused_by_name() {
    let mut s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    s.bounds = Bounds::new(None, Region::empty(), 0.0, -10.0).unwrap();
    let mut rc = recipe(&s, &s.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0));
    rc.side = MaterialSide::Outside;
    let e = refused(&rc);
    assert_eq!(e.stage(), Stage::Region, "{}", e.text());
}

/// #7775: conventional milling runs each lap the other way round, its
/// leads on its right: inside a pocket clockwise, round a part
/// counter-clockwise; on the same wall, and each lead in cleared material.
#[test]
fn contour_recipe_a_conventional_contour_laps_each_wall_the_other_way_round() {
    let s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    let mut rc = recipe(&s, &s.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0));
    rc.direction = Direction::Conventional;
    let plan = done(&rc);
    let (lap, a) = (&plan.finish.laps[0], &plan.arcs[0]);
    for q in lap.lap() {
        assert!((q.x.hypot(q.y) - (OUTER_R - 4.0)).abs() <= TOL, "on the wall at the tool radius: {q:?}");
    }
    check(&flat(lap.lap()), &a.lap.iter().filter_map(|x| x.arc()).collect::<Vec<_>>());
    assert!(a.lap.iter().all(|x| x.arc().is_some_and(|arc| !arc.ccw())), "clockwise inside the pocket");
    for q in lap.lead_in().iter().chain(lap.lead_out().iter().map(|q| &q.0)) {
        assert!(q.x.hypot(q.y) <= OUTER_R - 4.0 + TOL, "a lead stays in the pocket: {q:?}");
    }
    assert!(a.lead_in.iter().chain(&a.lead_out).all(|x| !x.ccw()), "the leads turn with the lap");

    let mut s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    let rough: KernelRegion = region(&s.sel, MaterialSide::Outside, &s.bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(4.0, false), LEAVE).unwrap();
    s.clearing = Clearing { cuts: loops_of(center(&rough)), swept: center(&rough).clone(), places: vec![] };
    let mut rc = recipe(&s, &s.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0));
    (rc.side, rc.direction) = (MaterialSide::Outside, Direction::Conventional);
    let plan = done(&rc);
    let (lap, a) = (&plan.finish.laps[0], &plan.arcs[0]);
    check(&flat(lap.lap()), &a.lap.iter().filter_map(|x| x.arc()).collect::<Vec<_>>());
    assert!(a.lap.iter().all(|x| x.arc().is_some_and(|arc| arc.ccw())), "counter-clockwise round the part");
    for q in lap.lead_in().iter().chain(lap.lead_out().iter().map(|q| &q.0)) {
        assert!(q.x.hypot(q.y) >= OUTER_R + 4.0 - TOL, "a lead stays off the part: {q:?}");
    }
}

/// #7775, audit of #8051: with the part nearer to the stock edge than the
/// tool radius, the wall and the stock outline are one loop. A lap of it
/// runs along the stock edge and leaves wall uncut: refused by name, at each
/// distance below the radius (4). At 8 mm the lap goes round the part.
#[test]
fn contour_recipe_a_part_too_near_the_stock_edge_is_refused_by_name() {
    for (gap, narrow) in [(0.5, true), (1.5, true), (2.5, true), (3.9, true), (8.0, false)] {
        let mut s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
        let low = -(OUTER_R + gap);
        s.bounds = Bounds::new(Some(square_region(low, low, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
        let rough: KernelRegion = region(&s.sel, MaterialSide::Outside, &s.bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(4.0, false), LEAVE).unwrap();
        s.clearing = Clearing { cuts: loops_of(center(&rough)), swept: center(&rough).clone(), places: vec![] };
        let mut rc = recipe(&s, &s.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0));
        rc.side = MaterialSide::Outside;
        if narrow {
            let e = refused(&rc);
            assert_eq!((e.stage(), e.reason()), (Stage::Recipe, RECIPE_CONTOUR_NARROW), "gap {gap}: {}", e.text());
        } else {
            assert_eq!(done(&rc).finish.laps.len(), 1, "gap {gap}: one lap round the part");
        }
    }
}

/// #8495: two parts nearer to each other than the tool (D8) get one lap round
/// the pair, and a note that names the place and the width of the gap. At
/// 12 mm each part gets its own lap and there is no note.
#[test]
fn contour_recipe_two_parts_nearer_than_the_tool_are_named() {
    for (gap, laps) in [(1.0, 1), (4.0, 1), (7.9, 1), (12.0, 2)] {
        let mut s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
        let half = 10.0 + 0.5 * gap;
        s.sel = Selection::face(circle(p(-half, 0.0), 10.0), vec![circle(p(half, 0.0), 10.0)]).unwrap();
        // The passes ran right on the wall: the stock left 0.
        s.leave = 0.0;
        let rough: KernelRegion = region(&s.sel, MaterialSide::Outside, &s.bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(4.0, false), 0.0).unwrap();
        s.clearing = Clearing { cuts: loops_of(center(&rough)), swept: center(&rough).clone(), places: vec![] };
        let mut rc = recipe(&s, &s.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0));
        rc.side = MaterialSide::Outside;
        let (out, notes) = match contour_recipe(&rc) {
            Ok(Verdict::Done { out, notes, .. }) => (out, notes),
            Ok(v) => panic!("gap {gap}: {v:?}"),
            Err(e) => panic!("gap {gap}: {}", e.text()),
        };
        assert_eq!(out.finish.laps.len(), laps, "gap {gap}");
        if laps == 2 {
            assert!(notes.is_empty(), "gap {gap}: {notes:?}");
            continue;
        }
        assert_eq!(notes.len(), 1, "gap {gap}: {notes:?}");
        let t = notes[0].text();
        assert_eq!(notes[0].stage(), Stage::Recipe);
        assert!(t.contains("stock stays between two parts") && t.contains("(0.000, 0.000)") && t.contains(&format!("{gap:.3} mm wide")), "gap {gap}: {t}");
    }
}

type Edit = fn(&mut ContourRecipe<'_>);

#[test]
fn contour_recipe_huge_or_not_finite_input_is_refused_by_name() {
    let s = setup(circle(p(0.0, 0.0), OUTER_R), vec![]);
    let cases: [(&str, Edit); 5] = [
        ("leave NaN", |r| r.leave = f64::NAN),
        ("tol 0", |r| r.tol = 0.0),
        ("lift inf", |r| r.leads.lift = f64::INFINITY),
        ("out radius 1e13", |r| r.leads.out_radius = 1e13),
        ("overlap 1e13", |r| r.leads.overlap = 1e13),
    ];
    for (what, edit) in cases {
        let mut rc = recipe(&s, &s.clearing, leads(LeadKind::Arc, SWEEPS[1], 0.0));
        edit(&mut rc);
        let e = refused(&rc);
        assert_eq!((e.stage(), e.reason()), (Stage::Recipe, BAD_FINISH_INPUT), "{what}: {}", e.text());
    }
    // A clearing cut that is not finite is refused by the finish, never read.
    let mut bad = Clearing { cuts: s.clearing.cuts.clone(), swept: s.clearing.swept.clone(), places: vec![] };
    bad.cuts[0][3] = p(f64::NAN, 0.0);
    let e = refused(&recipe(&s, &bad, leads(LeadKind::Arc, SWEEPS[1], 0.0)));
    assert_eq!(e.stage(), Stage::Finish, "{}", e.text());
}
