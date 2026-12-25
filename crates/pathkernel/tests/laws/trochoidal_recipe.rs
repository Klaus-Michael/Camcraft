//! #4895 step b5, law `trochoidal_recipe`: the recipe of 2D Adaptive
//! (Trochoidal) on the edge-walking fronts (`docs/design/path-kernel-k0-rev3.md`
//! 2.2, 6.4, 7.3 row b5, `docs/decisions/4895-b5-trochoidal-recipe.md`).
//! Control 4 (round pocket with a round island) runs through the chain
//! region, seed, boundary field with the cap 20, the opening spiral, the
//! helix entry, the distance field, the branch order and the hairpin
//! strokes, and the plan is the output of those stages on the same inputs:
//! the recipe has no geometry of its own. The verdict is incomplete (the
//! opening leaves the pocket to the fronts, and no stage checks that the
//! fronts cover it) and says what it does not plan. The refusals are in
//! `trochoidal_recipe_refusals`; control 3 (the T pocket) in
//! `trochoidal_recipe_t_pocket`.
//!
//! The setup of control 4 is design 6.4: tool D8, leave 0.2, step 1.6, the
//! helix D6 at 3 deg picked at S = X29.1395 Y-11.8237, the cap 2.5 x D = 20.

use super::boundary_field::{S4, STEP, TOL, circle, p};
use super::common::{square_region, tool};
use super::hairpin_kit::control_4;
use camcraft_pathkernel::entry::{ArcChoice, EntryChoice, EntryKind, EntryStage, Heights, MaterialChoice};
use camcraft_pathkernel::fit::FIT_TOL;
use camcraft_pathkernel::recipe_trochoidal::{NOT_PLANNED, RecipeRefusal, TrochoidalPlan, TrochoidalRecipe, trochoidal_recipe};
use camcraft_pathkernel::{Bounds, Note, PlannerEngine, Point2, Region, Selection, Stage, Verdict, WorkPlane};
use std::sync::OnceLock;

/// The geometry and the entry of one control.
pub(super) struct Setup {
    pub(super) sel: Selection,
    pub(super) bounds: Bounds,
    pub(super) entry: EntryChoice,
}

/// The pocket `outer` with the islands `holes` in a 120 mm stock, the helix D6 at 3 deg picked at `at`.
pub(super) fn setup(outer: Vec<Point2>, holes: Vec<Vec<Point2>>, at: Point2) -> Setup {
    let entry = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(3.0)).unwrap());
    let bounds = Bounds::new(Some(square_region(-60.0, -60.0, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
    Setup { sel: Selection::face(outer, holes).unwrap(), bounds, entry: entry.with_pick(at).unwrap() }
}

/// The recipe of a control: stock top 4 above the floor, clearance 0.3, the entry chords at the fit tolerance.
pub(super) fn recipe(s: &Setup, round: f64) -> TrochoidalRecipe<'_> {
    TrochoidalRecipe {
        engine: PlannerEngine::New,
        selection: &s.sel,
        bounds: &s.bounds,
        plane: WorkPlane::setup_xy(-4.0).unwrap(),
        tool: tool(4.0, false),
        leave: 0.2,
        step: STEP,
        cap: None,
        start: 0.0,
        corner_round: round,
        tol: TOL,
        entry: &s.entry,
        entry_stage: EntryStage::new(Heights::new(4.0, 0.3, 10.0).unwrap(), ArcChoice::new(5.0, 90.0).unwrap(), FIT_TOL).unwrap(),
    }
}

pub(super) fn setup_4() -> Setup {
    setup(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 5.0), 15.0)], p(S4.0, S4.1))
}

pub(super) fn clean(e: &RecipeRefusal) {
    let t = e.text();
    assert!(!t.contains("inf") && !t.contains("NaN") && !e.refusal().to_string().contains("NaN"), "only finite numbers: {t}");
}

pub(super) fn refused(rc: &TrochoidalRecipe<'_>) -> RecipeRefusal {
    let Err(e) = trochoidal_recipe(rc) else { panic!("the recipe refuses") };
    clean(&e);
    e
}

/// What an incomplete plan of control 4 holds: the plan, the gaps and the notes.
pub(super) struct Run {
    pub(super) plan: TrochoidalPlan,
    pub(super) gaps: usize,
    pub(super) notes: Vec<Note>,
}

pub(super) fn run_of(rc: &TrochoidalRecipe<'_>) -> Run {
    match trochoidal_recipe(rc) {
        Ok(Verdict::Incomplete { out, gaps, notes }) => Run { plan: out, gaps: gaps.list().len(), notes },
        Ok(Verdict::Done { out, notes, .. }) => Run { plan: out, gaps: 0, notes },
        Ok(Verdict::Refused(r)) => panic!("refused verdict: {r}"),
        Err(e) => panic!("refused: {}", e.text()),
    }
}

/// Control 4, run one time for the tests of the recipe laws.
pub(super) fn control_4_run() -> &'static Run {
    static R: OnceLock<Run> = OnceLock::new();
    R.get_or_init(|| run_of(&recipe(&setup_4(), 0.0)))
}

#[test]
fn trochoidal_recipe_control_4_chains_each_stage_and_the_plan_is_their_output() {
    let (run, stages) = (control_4_run(), control_4());
    let plan = &run.plan;
    let near = |a: Point2, b: Point2| (a.x - b.x).hypot(a.y - b.y) <= 1e-9;
    let at = p(S4.0, S4.1);
    assert!(near(plan.seed.at(), at) && near(plan.field.at(), at) && near(plan.opening.at(), at) && near(plan.distance.at(), at), "S is the pick");
    // The recipe has no geometry: the fronts, the order and the strokes are those of the stages on the same region and S.
    assert_eq!(plan.distance, stages.field, "the distance field");
    assert_eq!(plan.order, stages.order, "the branch order");
    assert_eq!(plan.strokes, stages.plan, "the hairpin strokes");
    // The fronts start at the cap plus one step (design 6.4: 21.6) and have two branches each.
    assert!((plan.distance.fronts()[0].rho() - 21.6).abs() <= 1e-9);
    assert!(plan.distance.fronts().iter().all(|f| f.branches().len() == 2));
    assert_eq!(plan.strokes.strokes().len(), 2 * plan.distance.fronts().len(), "one stroke for each branch of each front");
}

#[test]
fn trochoidal_recipe_control_4_opens_with_the_capped_spiral_and_the_helix_about_s() {
    let (plan, at) = (&control_4_run().plan, p(S4.0, S4.1));
    // The confined opening: 11 turns, the step per turn at most 1.545 (design 6.4).
    assert_eq!(plan.opening.turns(), 11);
    assert!(plan.opening.largest_step() <= 1.545 + 5e-4, "step per turn {}", plan.opening.largest_step());
    assert!(plan.field.rays().iter().all(|r| r.r() <= 20.0 + 1e-9), "the cap 20 = 2.5 x D8");
    // The helix D6 at 3 deg: 9 helical half arcs and the flat circle, all about S, ending on the floor.
    let arcs = plan.entry.arcs();
    assert_eq!(arcs.len(), 9 + 2);
    assert!(arcs.iter().all(|a| (a.centre().x - at.x).hypot(a.centre().y - at.y) <= 1e-9 && (a.radius() - 3.0).abs() <= 1e-12), "about S");
    assert!(arcs[..9].iter().all(|a| (a.descent_angle() - 3.0).abs() <= 0.01), "the helix angle 3 deg");
    assert!(arcs[8].end_depth() == 0.0 && arcs[9..].iter().all(|a| a.start_depth() == 0.0 && a.end_depth() == 0.0), "the floor");
}

#[test]
fn trochoidal_recipe_control_4_is_incomplete_and_says_what_it_does_not_plan() {
    let run = control_4_run();
    assert!(run.gaps > 0, "the opening leaves the pocket to the fronts and nothing checks it");
    let notes: Vec<_> = run.notes.iter().filter(|n| n.stage() == Stage::Recipe).collect();
    assert_eq!(notes.len(), 1, "one note of the recipe");
    assert_eq!(notes[0].text(), NOT_PLANNED);
    for word in ["link", "finish", "fit", "load", "cover"] {
        assert!(NOT_PLANNED.contains(word), "the note names {word}");
    }
}
