//! #4895 step a8, law `spiral_recipe`: the recipe of 2D Adaptive (Spiral)
//! (`docs/design/path-kernel-k0-rev3.md` 2.2 and 7.2 row a8,
//! `docs/decisions/4895-a8-spiral-recipe.md`). Controls 1 and 2 run end to
//! end through the recipe: region, seed, boundary field, morphing spiral,
//! helix entry, load limit, finish lap and arc fit. Each stage's output is
//! checked against its bound with the shared check of its class (the
//! finish laps with `finish_lap::check_laps`, the arcs with
//! `arc_fit::check`). A refusal of a stage refuses the recipe by name with
//! the stage named: control 2's T lap at the fit (straight walls, the open
//! question of `docs/decisions/4895-a7-fit-round-runs.md`), control 4 at the
//! boundary field (the spiral cannot cover it; the fronts are milestone b).
//! The recipe runs only on the new planner; the old planner is the default.
//!
//! The controls: tool D8 (R 4), leave 0.2, the helix D6 at 3 deg (r0 = 3),
//! the step 1.6, depth 4, the lead out R5 with lift 0.5 (design 6). The lead
//! in sweep and the overlap have no design number: each law holds for each
//! probe of `finish_lap::SWEEPS` and `finish_lap::OVERLAPS`.

use super::arc_fit::{check, flat};
use super::boundary_field::{STEP, TOL, circle, p};
use super::common::{square_region, tool};
use super::finish_lap::{Clearing, LEAVE, LIFT, OUT_R, OVERLAPS, SWEEPS, check_laps, lap_region, t_pocket};
use camcraft_pathkernel::boundary::{BAD_FIELD_INPUT, FIELD_JUMP};
use camcraft_pathkernel::entry::{ArcChoice, BAD_PICK, EntryChoice, EntryKind, EntryStage, Heights, MaterialChoice};
use camcraft_pathkernel::finish::{BAD_FINISH_INPUT, LEAD_OUT_SWEEP, LeadIn, LeadKind};
use camcraft_pathkernel::fit::{FIT_NOT_REACHED, FIT_TOL, FitArc};
use camcraft_pathkernel::guide::STEP_ABOVE_DIAMETER;
use camcraft_pathkernel::guide::spiral::BAD_SPIRAL_INPUT;
use camcraft_pathkernel::load::{PLAN_TOL, StockRead};
use camcraft_pathkernel::recipe_spiral::{RECIPE_PLANNER_OLD, RecipeRefusal, SpiralLeads, SpiralPlan, SpiralRecipe, spiral_recipe};
use camcraft_pathkernel::{Bounds, KernelRegion, Loop, PlannerEngine, Point2, Region, Selection, Stage, Verdict, WorkPlane, engine_from_switch};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The stock at the level before the entry: material everywhere.
struct Solid;

impl StockRead for Solid {
    fn material_at(&self, _: Point2) -> Option<bool> {
        Some(true)
    }
    /// Material everywhere: this reader has no boundary loop.
    fn boundary(&self) -> Vec<&Loop> {
        Vec::new()
    }
}

/// The geometry and the entry of one control.
struct Setup {
    sel: Selection,
    bounds: Bounds,
    entry: EntryChoice,
}

/// The pocket `outer` with the islands `holes` in a 120 mm stock, the helix D6 at 3 deg picked at `at`.
fn setup(outer: Vec<Point2>, holes: Vec<Vec<Point2>>, at: Point2) -> Setup {
    let entry = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(3.0)).unwrap());
    let bounds = Bounds::new(Some(square_region(-60.0, -60.0, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
    Setup { sel: Selection::face(outer, holes).unwrap(), bounds, entry: entry.with_pick(at).unwrap() }
}

fn leads(kind: LeadKind, sweep: f64, overlap: f64) -> SpiralLeads {
    SpiralLeads { lead_in: LeadIn::new(kind, OUT_R, sweep).unwrap(), out_radius: OUT_R, lift: LIFT, overlap }
}

/// The recipe of a control: stock top 4 above the floor, clearance 0.3, the
/// entry chords at the fit tolerance (`docs/decisions/4895-a7-converter-entry-arcs.md`).
fn recipe(s: &Setup, start: f64, round: f64, l: SpiralLeads) -> SpiralRecipe<'_> {
    SpiralRecipe {
        engine: PlannerEngine::New,
        selection: &s.sel,
        bounds: &s.bounds,
        plane: WorkPlane::setup_xy(-4.0).unwrap(),
        tool: tool(4.0, false),
        leave: LEAVE,
        step: STEP,
        start,
        corner_round: round,
        tol: TOL,
        entry: &s.entry,
        entry_stage: EntryStage::new(Heights::new(4.0, 0.3, 10.0).unwrap(), ArcChoice::new(5.0, 90.0).unwrap(), FIT_TOL).unwrap(),
        stock: &Solid,
        leads: l,
    }
}

fn clean(e: &RecipeRefusal) {
    let t = e.text();
    assert!(!t.contains("inf") && !t.contains("NaN") && !e.refusal().to_string().contains("NaN"), "only finite numbers: {t}");
}

fn refused(rc: &SpiralRecipe<'_>) -> RecipeRefusal {
    let Err(e) = spiral_recipe(rc) else { panic!("the recipe refuses") };
    clean(&e);
    e
}

fn done(rc: &SpiralRecipe<'_>) -> SpiralPlan {
    match spiral_recipe(rc) {
        Ok(Verdict::Done { out, fallbacks, notes }) => {
            assert!(fallbacks.is_empty(), "no fallback: {fallbacks:?}");
            assert!(notes.is_empty(), "no note: {notes:?}");
            out
        }
        Ok(Verdict::Incomplete { gaps, .. }) => panic!("incomplete: {gaps:?}"),
        Ok(Verdict::Refused(r)) => panic!("refused verdict: {r}"),
        Err(e) => panic!("refused: {}", e.text()),
    }
}

/// Each stage of one plan against its bound; the laps on `lap` (leave 0).
fn check_plan(plan: &SpiralPlan, lap: &KernelRegion, at: Point2, overlap: f64) {
    let near = |a: Point2, b: Point2| (a.x - b.x).hypot(a.y - b.y) <= 1e-9;
    // Seed and entry: S is the pick; 9 helical half arcs at 3 deg and the flat circle, all about S.
    assert!(near(plan.seed.at(), at) && near(plan.field.at(), at) && near(plan.spiral.at(), at), "S is the pick");
    let arcs = plan.entry.arcs();
    assert_eq!(arcs.len(), 9 + 2, "the helix and the flat circle");
    assert!(arcs.iter().all(|a| near(a.centre(), at) && (a.radius() - 3.0).abs() < 1e-12), "the helix is centred on S");
    assert!(arcs[..9].iter().all(|a| (a.descent_angle() - 3.0).abs() <= 0.01), "the helix angle 3 deg");
    assert!(arcs[8].end_depth() == 0.0 && arcs[9..].iter().all(|a| a.start_depth() == 0.0 && a.end_depth() == 0.0), "the floor");
    // Guide: the step per turn is at most the step.
    assert!(plan.spiral.largest_step() <= STEP, "step per turn {}", plan.spiral.largest_step());
    // Load: the material reading is within the limit, with a resolution under the tolerance.
    let l = &plan.load;
    assert!(l.worst <= STEP * (1.0 + PLAN_TOL) && l.resolution < STEP * PLAN_TOL, "load {} (resolution {})", l.worst, l.resolution);
    // Finish: each law of `finish_lap` on the laps, against the clearing of the plan.
    let close = plan.spiral.closing();
    let swept = Region::new(vec![Loop::new(close[..close.len() - 1].to_vec()).unwrap()]).unwrap();
    let c = Clearing { cuts: vec![plan.spiral.pts().to_vec()], swept, places: plan.field.places().to_vec() };
    check_laps(lap, &c, &plan.finish, overlap, LIFT);
    // Fit: each run of each lap is its arcs within 0.005.
    assert_eq!(plan.arcs.len(), plan.finish.laps.len(), "one fit for each lap");
    for (l, a) in plan.finish.laps.iter().zip(&plan.arcs) {
        check(&flat(l.lead_in()), &a.lead_in);
        check(&flat(l.lap()), &a.lap);
        check(l.lead_out(), &a.lead_out);
    }
}

#[test]
fn spiral_recipe_control_1_runs_each_stage_end_to_end_within_its_bound() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![], p(0.0, 0.0));
    let lap = lap_region(circle(p(0.0, 0.0), 25.0), vec![]);
    let per_turn = (20.8 - 3.0) / 12.0;
    for sweep in SWEEPS {
        for overlap in OVERLAPS {
            let plan = done(&recipe(&s, 0.0, 0.0, leads(LeadKind::Arc, sweep, overlap)));
            check_plan(&plan, &lap, p(0.0, 0.0), overlap);
            // R(phi) is constant 20.8: 12 turns of 17.8 / 12; the load reads that step.
            assert!(plan.field.rays().iter().all(|r| (r.r() - 20.8).abs() <= TOL) && plan.field.places().is_empty());
            assert!(
                plan.spiral.turns() == 12 && (plan.spiral.largest_step() - per_turn).abs() <= TOL,
                "turns {} step {}",
                plan.spiral.turns(),
                plan.spiral.largest_step()
            );
            assert!((plan.load.worst - per_turn).abs() <= plan.load.resolution, "load {}", plan.load.worst);
            // The walls keep the leave.
            let r = plan.finish.reading;
            assert!((r.rest - LEAVE).abs() <= 0.001 && (r.kept - LEAVE).abs() <= 0.001, "{r:?}");
            // One G3 lead in, a CCW lap of at most three arcs, one G3 lead out of 17.35 deg rising by the lift.
            let a = &plan.arcs[0];
            assert!(a.lead_in.len() == 1 && a.lead_in[0].ccw(), "{:?}", a.lead_in);
            assert!(a.lap.len() <= 3 && a.lap.iter().all(FitArc::ccw) && a.lap.iter().map(|x| x.sweep()).sum::<f64>() >= TAU - 1e-6);
            let o = a.lead_out[0];
            assert!(a.lead_out.len() == 1 && o.ccw() && (o.sweep() - LEAD_OUT_SWEEP).abs() <= 1e-6 && (o.end_depth() - LIFT).abs() <= 1e-12, "{o:?}");
        }
    }
}

#[test]
fn spiral_recipe_control_2_carries_the_fit_refusal_of_the_t_lap_by_name() {
    // Every stage before the fit runs within its bound (a refusal names its
    // stage); the T lap has straight walls, which the fit refuses by name:
    // the recipe names the run (the lap, not a lead) and carries the reason.
    let s = setup(t_pocket(), vec![], p(0.0, 28.0));
    for sweep in SWEEPS {
        let e = refused(&recipe(&s, FRAC_PI_2, 2.0, leads(LeadKind::S, sweep, OVERLAPS[1])));
        assert_eq!((e.stage(), e.reason()), (Stage::Fit, FIT_NOT_REACHED), "{}", e.text());
        // The place is on the straight top wall of the bar (Y50 less the tool radius).
        assert!(e.refusal().place().is_some_and(|q| (q.y - 46.0).abs() <= 1e-9 && q.x.abs() <= 46.0), "{:?}", e.refusal().place());
        assert!(e.text().starts_with("the fit of the lap of finish lap 1: "), "the lap, not a lead: {}", e.text());
    }
}

#[test]
fn spiral_recipe_control_4_is_refused_at_the_boundary_field_with_its_strategy_result() {
    // The island shadows the rays from S: a spiral cannot cover the piece,
    // and the next strategy (the fronts) is milestone b.
    let s = setup(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 5.0), 15.0)], p(29.1395, -11.8237));
    let e = refused(&recipe(&s, 0.0, 0.0, leads(LeadKind::Arc, SWEEPS[1], 0.0)));
    assert_eq!((e.stage(), e.reason()), (Stage::Boundary, FIELD_JUMP), "{}", e.text());
    assert!(e.refusal().fix_text().is_some_and(|f| f.contains("fronts")), "the fix names the next strategy");
}

#[test]
fn spiral_recipe_runs_only_on_the_new_planner_and_the_old_planner_is_the_default() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![], p(0.0, 0.0));
    let (unset, _) = engine_from_switch(None);
    assert_eq!(unset, PlannerEngine::Old, "the switch is off by default");
    for engine in [unset, PlannerEngine::default(), PlannerEngine::Old] {
        let mut rc = recipe(&s, 0.0, 0.0, leads(LeadKind::Arc, SWEEPS[1], 0.0));
        rc.engine = engine;
        let e = refused(&rc);
        assert_eq!((e.stage(), e.reason()), (Stage::Recipe, RECIPE_PLANNER_OLD));
    }
}

#[test]
fn spiral_recipe_a_step_above_the_tool_diameter_or_not_positive_is_refused_by_name() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![], p(0.0, 0.0));
    let cases = [
        (8.0 + 1e-9, Stage::Recipe, STEP_ABOVE_DIAMETER),
        (1e6, Stage::Recipe, STEP_ABOVE_DIAMETER),
        (0.0, Stage::Guide, BAD_SPIRAL_INPUT),
        (-1.6, Stage::Guide, BAD_SPIRAL_INPUT),
        (f64::NAN, Stage::Guide, BAD_SPIRAL_INPUT),
        (f64::INFINITY, Stage::Guide, BAD_SPIRAL_INPUT),
    ];
    for (step, stage, reason) in cases {
        let mut rc = recipe(&s, 0.0, 0.0, leads(LeadKind::Arc, SWEEPS[1], 0.0));
        rc.step = step;
        let e = refused(&rc);
        assert_eq!((e.stage(), e.reason()), (stage, reason), "step {step}: {}", e.text());
    }
}

type Edit = fn(&mut SpiralRecipe<'_>);

#[test]
fn spiral_recipe_huge_or_not_finite_input_is_refused_by_name() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![], p(0.0, 0.0));
    let cases: [(&str, Edit, Stage, &str); 8] = [
        ("start NaN", |r| r.start = f64::NAN, Stage::Guide, BAD_SPIRAL_INPUT),
        ("start 1e13", |r| r.start = 1e13, Stage::Guide, BAD_SPIRAL_INPUT),
        ("tol inf", |r| r.tol = f64::INFINITY, Stage::Guide, BAD_SPIRAL_INPUT),
        ("round NaN", |r| r.corner_round = f64::NAN, Stage::Boundary, BAD_FIELD_INPUT),
        ("leave NaN", |r| r.leave = f64::NAN, Stage::Recipe, BAD_FINISH_INPUT),
        ("lift inf", |r| r.leads.lift = f64::INFINITY, Stage::Recipe, BAD_FINISH_INPUT),
        ("out radius 1e13", |r| r.leads.out_radius = 1e13, Stage::Recipe, BAD_FINISH_INPUT),
        ("overlap 1e13", |r| r.leads.overlap = 1e13, Stage::Recipe, BAD_FINISH_INPUT),
    ];
    for (what, edit, stage, reason) in cases {
        let mut rc = recipe(&s, 0.0, 0.0, leads(LeadKind::Arc, SWEEPS[1], 0.0));
        edit(&mut rc);
        let e = refused(&rc);
        assert_eq!((e.stage(), e.reason()), (stage, reason), "{what}: {}", e.text());
    }
    // A pick beyond the coordinate range is refused before the recipe.
    let far = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_pick(p(2e12, 0.0)).unwrap_err();
    assert_eq!((far.stage(), far.reason()), (Stage::Recipe, BAD_PICK));
    // A pocket near the coordinate range: its 720 chords make R(phi) jump by
    // more than the step between neighbour rays, which a spiral cannot follow.
    let big = 4e11;
    let mut huge = setup(circle(p(0.0, 0.0), big), vec![], p(0.0, 0.0));
    huge.bounds = Bounds::new(Some(square_region(-2.0 * big, -2.0 * big, 4.0 * big)), Region::empty(), 0.0, -10.0).unwrap();
    let e = refused(&recipe(&huge, 0.0, 0.0, leads(LeadKind::Arc, SWEEPS[1], 0.0)));
    assert_eq!((e.stage(), e.reason()), (Stage::Boundary, FIELD_JUMP), "{}", e.text());
}
