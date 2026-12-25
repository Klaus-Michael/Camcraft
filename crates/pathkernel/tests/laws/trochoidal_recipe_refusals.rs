//! #4895 step b5, law `trochoidal_recipe` (refusals): each input is checked
//! before a stage runs, and a refusal of a stage refuses the recipe by name
//! with that stage (`docs/design/path-kernel-k0-rev3.md` 8.1,
//! `docs/decisions/4895-b5-trochoidal-recipe.md`). The pocket is a slot
//! 100 x 40 with S at its centre (a convex pocket: the fronts run fast).

use super::boundary_field::{STEP, circle, p, poly};
use super::trochoidal_recipe::{Setup, clean, recipe, refused, run_of, setup};
use camcraft_pathkernel::boundary::{BAD_FIELD_INPUT, FIELD_JUMP};
use camcraft_pathkernel::distance::{BAD_DIST_INPUT, MAX_DIST_COORD};
use camcraft_pathkernel::entry::{EntryChoice, EntryKind, EntryStage, MaterialChoice, SEED_NO_ROOM, SEED_OUTSIDE};
use camcraft_pathkernel::guide::STEP_ABOVE_DIAMETER;
use camcraft_pathkernel::guide::spiral::BAD_SPIRAL_INPUT;
use camcraft_pathkernel::recipe_spiral::RECIPE_ENTRY_OFF_SEED;
use camcraft_pathkernel::recipe_trochoidal::{NOT_PLANNED, RECIPE_BAD_CAP, RECIPE_PLANNER_OLD, TrochoidalRecipe, trochoidal_recipe};
use camcraft_pathkernel::{PlannerEngine, Stage, engine_from_switch};

fn slot(half: f64, at: (f64, f64)) -> Setup {
    setup(poly(&[(-50.0, -half), (50.0, -half), (50.0, half), (-50.0, half)]), vec![], p(at.0, at.1))
}

fn named(s: &Setup, f: impl Fn(&mut TrochoidalRecipe<'_>), want: (Stage, &'static str)) {
    let mut rc = recipe(s, 0.0);
    f(&mut rc);
    let e = refused(&rc);
    assert_eq!((e.stage(), e.reason()), want, "{}", e.text());
}

#[test]
fn trochoidal_recipe_runs_only_on_the_new_planner() {
    let s = slot(20.0, (0.0, 0.0));
    named(&s, |r| r.engine = PlannerEngine::Old, (Stage::Recipe, RECIPE_PLANNER_OLD));
    // The default of the switch is the old planner: the recipe is off unless CAMCRAFT_PLANNER=new.
    assert_eq!(engine_from_switch(None).0, PlannerEngine::Old);
    assert_eq!(engine_from_switch(Some("new")).0, PlannerEngine::New);
}

#[test]
fn trochoidal_recipe_refuses_a_bad_input_before_any_stage_runs() {
    let s = slot(20.0, (0.0, 0.0));
    named(&s, |r| r.step = 8.5, (Stage::Recipe, STEP_ABOVE_DIAMETER));
    for cap in [-1.0, 0.0, f64::NAN, f64::INFINITY] {
        named(&s, |r| r.cap = Some(cap), (Stage::Recipe, RECIPE_BAD_CAP));
    }
    for (step, start, tol) in [(0.0, 0.0, 0.001), (1.6, f64::NAN, 0.001), (1.6, 0.0, 0.0), (f64::NAN, 0.0, 0.001)] {
        let e = refused(&{
            let mut rc = recipe(&s, 0.0);
            (rc.step, rc.start, rc.tol) = (step, start, tol);
            rc
        });
        assert!(e.reason() == BAD_SPIRAL_INPUT || e.reason() == STEP_ABOVE_DIAMETER, "{}: {step} {start} {tol}", e.text());
    }
    // A corner round below 0 and a tolerance not below the step are refused by the field and the distance stage.
    let mut rc = recipe(&s, -1.0);
    assert_eq!((refused(&rc).stage(), refused(&rc).reason()), (Stage::Boundary, BAD_FIELD_INPUT));
    rc = recipe(&s, 0.0);
    rc.tol = 2.0;
    assert_eq!((refused(&rc).stage(), refused(&rc).reason()), (Stage::Distance, BAD_DIST_INPUT));
}

/// The recipe refuses the cap `cap` for the helix radius `helix` (none is the default of the entry) by its own check.
fn cap_refused(cap: Option<f64>, helix: Option<f64>) -> bool {
    let mut s = slot(20.0, (0.0, 0.0));
    s.entry = s.entry.with_material(MaterialChoice::new(3.0, helix).unwrap());
    let mut rc = recipe(&s, 0.0);
    rc.cap = cap;
    let Err(e) = trochoidal_recipe(&rc) else { return false };
    clean(&e);
    let bad = (e.stage(), e.reason()) == (Stage::Recipe, RECIPE_BAD_CAP);
    assert!(!bad || e.refusal().fix_text().is_some(), "the refusal of the cap has a fix");
    bad
}

/// #7942: a cap that is not above the helix radius is a bad cap, not a wall near the entry point (`FIELD_TOO_SMALL`).
#[test]
fn trochoidal_recipe_refuses_a_cap_that_is_not_above_the_helix_radius() {
    assert!(cap_refused(Some(2.0), Some(3.0)) && cap_refused(Some(3.0), Some(3.0)), "at most the radius 3");
    assert!(!cap_refused(Some(3.5), Some(3.0)), "above the radius 3");
    // With no typed radius the entry takes half the tool radius (2 for D8): the check follows the seed stage.
    assert!(cap_refused(Some(2.0), None) && !cap_refused(Some(2.5), None), "the default radius 2");
    // The default cap (20 for D8) has the same check.
    assert!(cap_refused(None, Some(20.0)), "a helix radius of the default cap");
}

/// #7942: a cap out of the coordinate range is a bad cap, not a bad input of the distance field (`BAD_DIST_INPUT`).
#[test]
fn trochoidal_recipe_refuses_a_cap_whose_first_front_is_out_of_range() {
    for cap in [1e300, f64::MAX, MAX_DIST_COORD, MAX_DIST_COORD - STEP] {
        assert!(cap_refused(Some(cap), Some(3.0)), "cap {cap}");
    }
}

#[test]
fn trochoidal_recipe_carries_the_refusal_of_the_seed_and_the_entry_by_name() {
    let outside = slot(20.0, (0.0, 40.0));
    named(&outside, |_| {}, (Stage::Entry, SEED_OUTSIDE));
    // S at Y14 is 1.8 from the wall of the clearing region (half width 20 - 4 - 0.2 = 15.8): the helix disc of radius 3 does not fit.
    let near = slot(20.0, (0.0, 14.0));
    named(&near, |_| {}, (Stage::Entry, SEED_NO_ROOM));
}

#[test]
fn trochoidal_recipe_refuses_an_entry_that_is_not_a_helix() {
    // The entry stage plans the ramp along the first cut; the opening spiral needs the flat circle about S that only a helix cuts.
    let mut s = slot(20.0, (0.0, 0.0));
    s.entry = EntryChoice::new(EntryKind::Ramp, 1.0, vec![]).unwrap().with_material(s.entry.material()).with_pick(p(0.0, 0.0)).unwrap();
    named(&s, |_| {}, (Stage::Recipe, RECIPE_ENTRY_OFF_SEED));
    assert_eq!(refused(&recipe(&s, 0.0)).refusal().place(), Some(p(0.0, 0.0)), "the place is S");
    assert!(!RECIPE_ENTRY_OFF_SEED.contains("spiral recipe"), "the two recipes share the text");
}

#[test]
fn trochoidal_recipe_refuses_a_helix_that_is_not_centred_on_s() {
    // S at Y12.7 is 3.1 from the wall: the helix disc of radius 3 fits, but at
    // the chord tolerance 0.2 the outer polygon of its circle does not. The
    // entry stage then takes the clockwise helix on the other side of the
    // first cut: it is centred at Y6.7, two radii from S.
    let s = slot(20.0, (0.0, 12.7));
    let mut rc = recipe(&s, 0.0);
    rc.start = -std::f64::consts::FRAC_PI_2;
    rc.entry_stage = EntryStage::new(rc.entry_stage.heights(), rc.entry_stage.arc(), 0.2).unwrap();
    let e = refused(&rc);
    assert_eq!((e.stage(), e.reason()), (Stage::Recipe, RECIPE_ENTRY_OFF_SEED), "{}", e.text());
    let c = e.refusal().place().unwrap();
    assert!(c.x.abs() <= 1e-9 && (c.y - 6.7).abs() <= 1e-9, "the place is the centre of the helix: {c:?}");
}

#[test]
fn trochoidal_recipe_a_convex_pocket_runs_and_is_never_silent_about_what_it_leaves() {
    // The slot has no island: the opening leaves its far ends to the fronts.
    let run = run_of(&recipe(&slot(20.0, (0.0, 0.0)), 0.0));
    assert!(run.gaps > 0 && run.notes.iter().any(|n| n.text() == NOT_PLANNED));
    assert_eq!(run.plan.distance.fronts().len(), run.plan.order.fronts().len(), "one order for each front");
    assert!(run.plan.strokes.strokes().len() >= run.plan.distance.fronts().len());
}

#[test]
fn trochoidal_recipe_an_island_inside_the_cap_is_refused_by_name() {
    // Pocket 100 x 80, island D6 at X12 Y0, S at X0 Y0. The island is inside the cap.
    let s = setup(
        poly(&[(-50.0, -40.0), (50.0, -40.0), (50.0, 40.0), (-50.0, 40.0)]),
        vec![circle(p(12.0, 0.0), 3.0)],
        p(0.0, 0.0),
    );
    let e = refused(&recipe(&s, 0.0));
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, FIELD_JUMP), "{}", e.text());
    assert_eq!(e.refusal().fix_text(), Some("try another entry point; a later stage can still refuse it"), "{}", e.text());
}

#[test]
fn trochoidal_recipe_the_fix_of_a_field_jump_plans_from_another_entry_point() {
    // The round pocket of control 4 (R50, island R15): only the entry point changes between the two runs.
    let at = |x, y| setup(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 5.0), 15.0)], p(x, y));
    let e = refused(&recipe(&at(22.0, -6.0), 0.0));
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, FIELD_JUMP), "{}", e.text());
    assert!(e.refusal().fix_text().is_some_and(|t| t.contains("another entry point")), "{}", e.text());
    let run = run_of(&recipe(&at(24.0, -8.0), 0.0));
    assert!(!run.plan.strokes.strokes().is_empty(), "the other entry point plans the fronts");
}
