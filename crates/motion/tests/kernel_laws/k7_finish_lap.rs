//! #7613 (milestone a of the path kernel, #4895): the finish lap that the
//! real spiral recipe makes (control 1 of the K0 design: round pocket R25,
//! tool D8, leave 0.2, lead R5, lift 0.5), held in a plan as a finish step,
//! made into a toolpath by the real converter. Pins: the plan holds the
//! finish step of the recipe (its runs join), the converter writes one G2/G3
//! move for each fit arc of the recipe within 0.005 of its arc, the lead out
//! rises by the lift, and no line move is in the lap.

use camcraft_motion::kernel_emit::{EmitFeeds, EmitHeights, emit_plan};
use camcraft_pathkernel::entry::{ArcChoice, Area, Entry, EntryChoice, EntryKind, EntryStage, Exit, Heights, MaterialChoice, Proof};
use camcraft_pathkernel::finish::{LeadIn, LeadKind};
use camcraft_pathkernel::fit::FIT_TOL;
use camcraft_pathkernel::load::StockRead;
use camcraft_pathkernel::plan::{FinishRun, FinishStep, Plan, Step};
use camcraft_pathkernel::recipe_spiral::{SpiralLeads, SpiralRecipe, spiral_recipe};
use camcraft_pathkernel::{Bounds, Loop, PlanePoint, PlannerEngine, Point2, Region, Selection, ToolShape, Verdict, WorkPlane};
use std::f64::consts::{FRAC_PI_2, TAU};

struct Solid;

impl StockRead for Solid {
    fn material_at(&self, _: Point2) -> Option<bool> {
        Some(true)
    }

    /// Solid everywhere: no boundary loop, the cell centres read it (#4555).
    fn boundary(&self) -> Vec<&Loop> {
        Vec::new()
    }
}

const LIFT: f64 = 0.5;
const FLOOR: f64 = -4.0;

fn square(s: f64) -> Region {
    Region::new(vec![Loop::new(vec![Point2::new(-s, -s), Point2::new(s, -s), Point2::new(s, s), Point2::new(-s, s)]).unwrap()]).unwrap()
}

/// The finish step of the first lap of the recipe on the round pocket R25.
fn recipe_step() -> FinishStep {
    let ring: Vec<Point2> = (0..720).map(|i| f64::from(i) * TAU / 720.0).map(|a| Point2::new(25.0 * a.cos(), 25.0 * a.sin())).collect();
    let sel = Selection::face(ring, vec![]).unwrap();
    let bounds = Bounds::new(Some(square(60.0)), Region::empty(), 0.0, -10.0).unwrap();
    let entry = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(3.0)).unwrap());
    let entry = entry.with_pick(Point2::new(0.0, 0.0)).unwrap();
    let rc = SpiralRecipe {
        engine: PlannerEngine::New,
        selection: &sel,
        bounds: &bounds,
        plane: WorkPlane::setup_xy(FLOOR).unwrap(),
        tool: ToolShape::disc(4.0, 0.0, false, 20.0).unwrap(),
        leave: 0.2,
        step: 1.6,
        start: 0.0,
        corner_round: 0.0,
        tol: 0.001,
        entry: &entry,
        entry_stage: EntryStage::new(Heights::new(4.0, 0.3, 10.0).unwrap(), ArcChoice::new(5.0, 90.0).unwrap(), FIT_TOL).unwrap(),
        stock: &Solid,
        leads: SpiralLeads { lead_in: LeadIn::new(LeadKind::Arc, 5.0, FRAC_PI_2).unwrap(), out_radius: 5.0, lift: LIFT, overlap: 1.0 },
    };
    let Ok(Verdict::Done { out, .. }) = spiral_recipe(&rc) else { panic!("the recipe of control 1 is done") };
    let (lap, arcs) = (&out.finish.laps[0], &out.arcs[0]);
    let flat = |v: &[Point2]| v.iter().map(|q| PlanePoint::flat(*q).unwrap()).collect::<Vec<_>>();
    let rising: Vec<PlanePoint> = lap.lead_out().iter().map(|(q, z)| PlanePoint::new(*q, *z).unwrap()).collect();
    FinishStep::new(
        FinishRun::new(flat(lap.lead_in()), arcs.lead_in.clone()).unwrap(),
        FinishRun::new(flat(lap.lap()), arcs.lap.clone()).unwrap(),
        FinishRun::new(rising, arcs.lead_out.clone()).unwrap(),
    )
    .unwrap()
}

#[test]
fn the_finish_lap_of_the_spiral_recipe_is_held_in_a_plan_and_written_as_arcs() {
    let f = recipe_step();
    let at = f.lead_in().pts()[0];
    let choice = EntryChoice::new(EntryKind::Air, 2.0, vec![]).unwrap();
    let tool = ToolShape::disc(4.0, 0.0, false, 20.0).unwrap();
    let area = Area::new(square(50.0)).unwrap();
    let e = Entry::new(EntryKind::Air, vec![], vec![at], Proof::InAir(area), &choice, tool).unwrap();
    let plan = Plan::new(vec![Step::Entry(e), Step::Finish(f.clone()), Step::Exit(Exit::new(None, 10.0 - FLOOR, -FLOOR).unwrap())]).unwrap();
    let feeds = EmitFeeds::new(1000.0, 300.0, 500.0).unwrap();
    let out = emit_plan(&plan, WorkPlane::setup_xy(FLOOR).unwrap(), EmitHeights::new(10.0, 0.0).unwrap(), feeds).unwrap();
    let moves = &out.path.moves[out.finish_moves[0].clone()];
    let arcs = f.lead_in().parts().len() + f.lap().parts().len() + f.lead_out().parts().len();
    assert_eq!(moves.len(), arcs, "one move for each fit part of the recipe");
    assert!(moves.iter().all(|m| m.arc.is_some() && m.feed == Some(1000.0)), "G2/G3 at the cut feed, no line move");
    assert!((moves.last().unwrap().to.z - (FLOOR + LIFT)).abs() < 1e-9, "the lead out rises by the lift");
}
