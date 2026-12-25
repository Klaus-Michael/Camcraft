//! #8005, law `hairpin_load_between`: the depth limits of the hairpin stage (law `hairpin_load`) hold at each point of a move, also between two points of a reading 0.1 mm apart. The pocket is the one of the review of PR #7998: planned with such a reading, a cut took 1.5202 mm, above its limit of 1.5 mm. The measure is computed here from the arcs, not by the stage.

use super::boundary_field::p;
use super::common::tool;
use super::hairpin_load::to_arc;
use super::trochoidal_recipe::{recipe, setup};
use camcraft_pathkernel::Verdict;
use camcraft_pathkernel::entry::{EntryChoice, EntryKind, MaterialChoice};
use camcraft_pathkernel::hairpin::{Arc2, HAIRPIN_LOAD, HairpinPlan, MoveKind};
use camcraft_pathkernel::recipe_trochoidal::{TrochoidalRecipe, trochoidal_recipe};
use std::f64::consts::TAU;

/// The step (mm) of the pocket, and its limits stated here: 1.25 steps for a cut and a return, 2 steps for the half circles.
const STEP: f64 = 1.2;
const CUT_LIMIT: f64 = 1.5;
const TURN_LIMIT: f64 = 2.4;
/// The distance (mm) between two points of the coarse probe, and the parts of a piece that can hold a point above the limit.
const PROBE: f64 = 0.05;
const PARTS: usize = 100;

/// The strokes of the recipe in the regular polygon with `n` corners at the radius `r`, the first at the angle `at`: tool R2, stock to leave 0.5, step 1.2, cap 6, start (0, 0).
fn plan(n: usize, r: f64, at: f64) -> Result<HairpinPlan, String> {
    let corners = (0..n).map(|i| at + TAU * i as f64 / n as f64).map(|a| p(r * a.cos(), r * a.sin())).collect();
    let mut s = setup(corners, vec![], p(0.0, 0.0));
    // The helix R3 of the setup is larger than this tool.
    s.entry = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(1.5)).unwrap()).with_pick(p(0.0, 0.0)).unwrap();
    let rc = TrochoidalRecipe { tool: tool(2.0, false), leave: 0.5, step: STEP, cap: Some(6.0), ..recipe(&s, 0.0) };
    match trochoidal_recipe(&rc) {
        Ok(Verdict::Incomplete { out, .. } | Verdict::Done { out, .. }) => Ok(out.strokes),
        Ok(Verdict::Refused(e)) => Err(e.reason().to_string()),
        Err(e) => Err(e.refusal().reason().to_string()),
    }
}

/// The most new material (mm) above the limit of its move, over each point of each stroke after the first front. The distance to a path changes at most as fast as the length, so only a piece whose ends are near the limit can hold a point above it: such a piece is read again in small parts.
fn above(plan: &HairpinPlan) -> f64 {
    let first = plan.strokes().iter().map(|s| s.front()).min().unwrap_or(0);
    let mut worst = f64::MIN;
    for s in plan.strokes().iter().filter(|s| s.front() > first) {
        let earlier: Vec<&Arc2> = plan.strokes().iter().filter(|o| o.front() < s.front()).flat_map(|o| o.moves().iter().map(|m| m.arc())).collect();
        for (i, m) in s.moves().iter().enumerate() {
            let limit = if matches!(m.kind(), MoveKind::Cut | MoveKind::Return) { CUT_LIMIT } else { TURN_LIMIT };
            let a = m.arc();
            let read = |t: f64| {
                let own = s.moves().iter().take(i).map(|b| b.arc());
                earlier.iter().copied().chain(own).map(|b| to_arc(b, a.point(t))).fold(f64::MAX, f64::min) - limit
            };
            let n = ((a.len() / PROBE).ceil() as usize).max(1);
            let coarse: Vec<f64> = (0..=n).map(|k| read(k as f64 / n as f64)).collect();
            worst = coarse.iter().copied().fold(worst, f64::max);
            for (k, _) in coarse.windows(2).enumerate().filter(|(_, w)| (w[0] + w[1] + PROBE) / 2.0 > 0.0) {
                worst = (1..PARTS).map(|j| read((k as f64 + j as f64 / PARTS as f64) / n as f64)).fold(worst, f64::max);
            }
        }
    }
    worst
}

#[test]
fn hairpin_load_between_two_reading_points_a_plan_is_at_its_limit_or_it_is_refused() {
    match plan(7, 32.93, 3.57) {
        Ok(plan) => {
            let w = above(&plan);
            assert!(w <= 1.0e-6, "a move takes {w:.4} mm more new material than its limit");
        }
        Err(e) => assert_eq!(e, HAIRPIN_LOAD),
    }
}

/// A biarc that ends on the next front beside an uncut part takes exactly two steps, its limit. Rounding decided if such a biarc was used, and with it this square was refused later. The biarc has no room below its limit, so the stage starts the next stroke at the start of its branch, and the square has a plan.
#[test]
fn hairpin_load_between_a_biarc_exactly_at_its_limit_is_not_used() {
    let w = above(&plan(4, 20.9534, 4.4336).unwrap());
    assert!(w < -0.1, "each move keeps room below its limit, read {w:.4} mm");
}
