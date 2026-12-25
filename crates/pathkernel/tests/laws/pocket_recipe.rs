//! #4895 step c3, law `pocket_recipe`: the recipes of 2D Pocket (Waterline,
//! Offset rings, Auto) and 2D Offset (`docs/design/path-kernel-k0-rev3.md`
//! 1.2, 2.2 "Offset rings" and 7.4 row c3, `docs/decisions/4895-c3-pocket-recipes.md`).
//! The offset rings run end to end on control 1 (the round pocket): region,
//! seed, rings guide, helix entry, load reading, link, finish lap and arc fit,
//! each stage's output against its bound with the shared check of its class.
//! Waterline, Offset rings and Auto (resolved to Waterline) give one plan.
//! 2D Offset and the old planner are refused by name. The zigzag recipe is in
//! `pocket_recipe_rows.rs`.
//!
//! The controls: tool D8 (R 4), leave 0.2, the helix D6 at 3 deg (r0 = 3), the
//! step 1.6, the lead out R5 with lift 0.5 (design 6).

use super::arc_fit::{check, flat};
use super::boundary_field::{STEP, TOL, circle, p};
use super::common::{square_region, tool};
use super::finish_lap::{Clearing, LEAVE, LIFT, OUT_R, OVERLAPS, SWEEPS, check_laps, lap_region};
use camcraft_pathkernel::entry::{ArcChoice, EntryChoice, EntryKind, EntryStage, Heights, MaterialChoice};
use camcraft_pathkernel::finish::{LeadIn, LeadKind};
use camcraft_pathkernel::fit::FIT_TOL;
use camcraft_pathkernel::guide::rings_limit::RINGS_NO_OPENING;
use camcraft_pathkernel::link::{Hop, LinkPolicy};
use camcraft_pathkernel::load::{LOAD_OVER, PLAN_TOL, StockRead};
use camcraft_pathkernel::recipe_pocket::{
    Fill, Picked, PocketKind, PocketPlan, PocketRecipe, PocketRefusal, RECIPE_OFFSET2D_NO_STAGE, RECIPE_PLANNER_OLD, pocket_recipe,
};
use camcraft_pathkernel::recipe_spiral::SpiralLeads;
use camcraft_pathkernel::{Bounds, Loop, PlannerEngine, Point2, Region, Selection, Stage, Verdict, WorkPlane};

/// The stock at the level before the entry: material everywhere.
pub(super) struct Solid;

impl StockRead for Solid {
    fn material_at(&self, _: Point2) -> Option<bool> {
        Some(true)
    }

    /// Solid everywhere: no boundary loop, the cell centres read it (#4555).
    fn boundary(&self) -> Vec<&Loop> {
        Vec::new()
    }
}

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

pub(super) fn leads(sweep: f64, overlap: f64) -> SpiralLeads {
    SpiralLeads { lead_in: LeadIn::new(LeadKind::Arc, OUT_R, sweep).unwrap(), out_radius: OUT_R, lift: LIFT, overlap }
}

/// The recipe of a control: stock top 4 above the floor, clearance 0.3, the entry chords at the fit tolerance.
pub(super) fn recipe(s: &Setup, kind: PocketKind) -> PocketRecipe<'_> {
    PocketRecipe {
        engine: PlannerEngine::New,
        kind,
        selection: &s.sel,
        bounds: &s.bounds,
        plane: WorkPlane::setup_xy(-4.0).unwrap(),
        tool: tool(4.0, false),
        leave: LEAVE,
        step: STEP,
        start: 0.0,
        tol: TOL,
        entry: &s.entry,
        entry_stage: EntryStage::new(Heights::new(4.0, 0.3, 10.0).unwrap(), ArcChoice::new(5.0, 90.0).unwrap(), FIT_TOL).unwrap(),
        stock: &Solid,
        leads: leads(SWEEPS[1], OVERLAPS[0]),
        link: LinkPolicy::StayWhereProved,
    }
}

pub(super) fn refused(rc: &PocketRecipe<'_>) -> PocketRefusal {
    let Err(e) = pocket_recipe(rc) else { panic!("the recipe refuses") };
    let t = e.text();
    assert!(!t.contains("inf") && !t.contains("NaN"), "only finite numbers: {t}");
    e
}

/// The verdict as the law reads it: the plan, its notes and its gaps' stage.
pub(super) fn plan_of(rc: &PocketRecipe<'_>) -> Verdict<PocketPlan> {
    match pocket_recipe(rc) {
        Ok(v) => v,
        Err(e) => panic!("refused: {:?} {}", e.stage(), e.text()),
    }
}

pub(super) fn notes_of(v: &Verdict<PocketPlan>) -> Vec<String> {
    match v {
        Verdict::Done { notes, .. } | Verdict::Incomplete { notes, .. } => notes.iter().map(|n| n.text().to_string()).collect(),
        Verdict::Refused(_) => vec![],
    }
}

fn round() -> Setup {
    setup(circle(p(0.0, 0.0), 25.0), vec![], p(0.0, 0.0))
}

fn rings_plan(s: &Setup, kind: PocketKind) -> Verdict<PocketPlan> {
    let v = plan_of(&recipe(s, kind));
    assert!(matches!(v, Verdict::Done { .. }), "done: {:?}", notes_of(&v));
    v
}

#[test]
fn pocket_recipe_rings_run_each_stage_end_to_end_within_its_bound() {
    let s = round();
    let lap = lap_region(circle(p(0.0, 0.0), 25.0), vec![]);
    for sweep in SWEEPS {
        for overlap in OVERLAPS {
            let mut rc = recipe(&s, PocketKind::OffsetRings);
            rc.leads = leads(sweep, overlap);
            let Ok(Verdict::Done { out: plan, fallbacks, .. }) = pocket_recipe(&rc) else { panic!("done") };
            assert!(fallbacks.is_empty(), "no fallback");
            // Seed and guide: S is the pick; the rings are the level sets 0..=11 of radius 20.8 - 1.6 k, deepest first.
            assert_eq!(plan.seed.at(), p(0.0, 0.0));
            let Fill::Rings(g) = &plan.fill else { panic!("rings") };
            assert_eq!(g.rings().iter().map(|r| r.level()).collect::<Vec<_>>(), (0..=11).rev().collect::<Vec<u32>>());
            assert!(g.worst() <= STEP * (1.0 + PLAN_TOL));
            // Entry: the helix and the flat circle, all centred on S.
            let arcs = plan.entry.arcs();
            assert_eq!(arcs.len(), 9 + 2, "the helix and the flat circle");
            assert!(arcs.iter().all(|a| (a.centre().x.hypot(a.centre().y)) <= 1e-9 && (a.radius() - 3.0).abs() < 1e-12), "centred on S");
            // Load: the material reading is within the limit.
            let l = &plan.load;
            assert!(l.worst <= STEP * (1.0 + PLAN_TOL) && l.resolution < STEP * PLAN_TOL, "load {} (resolution {})", l.worst, l.resolution);
            // Link: one hop from the flat circle to the first ring, one between each two rings.
            assert_eq!(plan.hops.len(), g.rings().len(), "one hop for each ring");
            // Finish: each law of `finish_lap` on the laps, the swept region the tool-centre area.
            let fin = plan.finish.as_ref().expect("rings are finished");
            let swept =
                Region::new(g.rings().iter().filter(|r| r.level() == 0).map(|r| camcraft_pathkernel::Loop::new(r.pts().to_vec()).unwrap()).collect()).unwrap();
            let c = Clearing { cuts: g.cuts(), swept, places: vec![] };
            check_laps(&lap, &c, fin, overlap, LIFT);
            // Fit: each run of each lap is its arcs within 0.005.
            assert_eq!(plan.arcs.len(), fin.laps.len(), "one fit for each lap");
            for (l, a) in fin.laps.iter().zip(&plan.arcs) {
                check(&flat(l.lead_in()), &a.lead_in);
                check(&flat(l.lap()), &a.lap);
                check(l.lead_out(), &a.lead_out);
            }
        }
    }
}

#[test]
fn pocket_recipe_waterline_and_offset_rings_and_auto_give_one_plan() {
    let s = round();
    let offset = rings_plan(&s, PocketKind::OffsetRings);
    let water = rings_plan(&s, PocketKind::Waterline);
    let auto = rings_plan(&s, PocketKind::Auto(Picked::Waterline));
    assert_eq!(offset.out(), water.out(), "Waterline runs the offset rings (design 1.2)");
    assert_eq!(offset.out(), auto.out(), "Auto resolved to Waterline runs the offset rings");
    assert!(notes_of(&offset).iter().all(|t| !t.contains("Auto")), "no Auto note on a plain strategy");
    let named = notes_of(&auto);
    assert!(named.iter().any(|t| t == "Auto resolved to Waterline (offset rings)"), "Auto names its pick (1.2): {named:?}");
}

#[test]
fn pocket_recipe_rings_are_linked_and_the_lifts_are_counted_in_one_note() {
    let s = round();
    let v = rings_plan(&s, PocketKind::OffsetRings);
    let plan = v.out().unwrap();
    let lifts = plan.hops.iter().filter(|h| matches!(h, Hop::Lift(_))).count();
    let note = notes_of(&v).into_iter().find(|t| t.contains("hop(s) lift"));
    match (lifts, note) {
        (0, None) => {}
        (n, Some(t)) => assert!(t.starts_with(&format!("{n} of {} hop(s) lift", plan.hops.len())), "{t}"),
        (n, None) => panic!("{n} lift(s) and no note"),
    }
    // A retract policy lifts at each hop, and says so.
    let mut rc = recipe(&s, PocketKind::OffsetRings);
    rc.link = LinkPolicy::Retract;
    let v = plan_of(&rc);
    let plan = v.out().unwrap();
    assert!(plan.hops.iter().all(|h| matches!(h, Hop::Lift(_))), "a retract lifts at each hop");
    let n = plan.hops.len();
    assert!(notes_of(&v).iter().any(|t| t.starts_with(&format!("{n} of {n} hop(s) lift"))), "{:?}", notes_of(&v));
}

#[test]
fn pocket_recipe_the_old_planner_is_refused_by_name_for_each_kind() {
    let s = round();
    for kind in
        [PocketKind::Waterline, PocketKind::OffsetRings, PocketKind::Zigzag { angle_deg: 0.0 }, PocketKind::Auto(Picked::Waterline), PocketKind::Offset2d]
    {
        let mut rc = recipe(&s, kind);
        rc.engine = PlannerEngine::Old;
        let e = refused(&rc);
        assert_eq!((e.stage(), e.reason()), (Stage::Recipe, RECIPE_PLANNER_OLD), "{kind:?}");
    }
}

#[test]
fn pocket_recipe_2d_offset_is_refused_by_name_with_no_stage_to_run() {
    let e = refused(&recipe(&round(), PocketKind::Offset2d));
    assert_eq!((e.stage(), e.reason()), (Stage::Recipe, RECIPE_OFFSET2D_NO_STAGE));
    assert!(e.text().contains("2D Offset"), "the strategy is named: {}", e.text());
}

#[test]
fn pocket_recipe_rings_on_a_square_are_refused_by_the_guide_not_passed() {
    // The open question 1 of c1: a sharp convex corner is a refusal of the rings, so no wrong toolpath is made.
    let sq = setup(vec![p(-20.0, -20.0), p(20.0, -20.0), p(20.0, 20.0), p(-20.0, 20.0)], vec![], p(0.0, 0.0));
    let e = refused(&recipe(&sq, PocketKind::OffsetRings));
    assert_eq!(e.stage(), Stage::Guide);
    assert!(e.reason() == LOAD_OVER || e.reason() == RINGS_NO_OPENING, "named: {}", e.text());
}

#[test]
fn pocket_recipe_a_step_above_the_diameter_is_refused_before_any_stage() {
    let s = round();
    let mut rc = recipe(&s, PocketKind::OffsetRings);
    rc.step = 8.1;
    let e = refused(&rc);
    assert_eq!((e.stage(), e.reason()), (Stage::Recipe, camcraft_pathkernel::guide::STEP_ABOVE_DIAMETER));
}
