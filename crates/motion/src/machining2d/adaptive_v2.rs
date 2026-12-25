//! 2D Adaptive on the path kernel (#7798): the level ladder, the recipe of
//! the operation's method for each level, the plan of each level as kernel
//! steps, the steps as moves (`kernel_emit`) and the load of the moves read
//! off a stock. Each feature that the planner does not honour is refused by
//! name; the old planners are never called. Provenance: our own design
//! record `docs/decisions/7798-v2-adaptive.md`; spiral clearing after Held,
//! On the Computational Geometry of Pocket Machining (1991); the measured
//! load is the engagement angle of `crate::quality`.

use camcraft_pathkernel::entry::{
    ArcChoice, Area, EntryChoice, EntryKind, EntryStage, Heights, MaterialChoice,
};
use camcraft_pathkernel::finish::{LeadIn, LeadKind};
use camcraft_pathkernel::fit::FIT_TOL;
use camcraft_pathkernel::guide::{Curve, Family};
use camcraft_pathkernel::plan::{Cut, Plan, Step};
use camcraft_pathkernel::recipe_spiral::{SpiralLeads, SpiralPlan, SpiralRecipe, spiral_recipe};
use camcraft_pathkernel::{Bounds, Loop, PlannerEngine, ToolShape, Verdict, WorkPlane};

use super::adaptive_method::AdaptiveMethod;
use super::corner_relief::CornerRelief;
use super::equal_steps::cut_levels_for;
use super::face::GenError;
use super::kernel_region::selection_of_area;
use super::pocket::PocketParams;
use super::v2_links::supported_links;
use super::v2_shared::{Solid, exit_at, finish_steps, flat, named, refused};
use crate::cl::Toolpath;
use crate::entry::Entry3D;
use crate::geo2d::Region;
use crate::kernel_emit::{EmitFeeds, EmitHeights, LevelPlan, emit_levels};

/// The text that leads each refusal that names a feature.
pub const V2_ADAPTIVE: &str = "V2 adaptive";
/// How far above the operation's optimal load the measured load of the moves
/// may read (the grid of the measuring stock reads a cell and a half out).
pub const V2_LOAD_TOLERANCE: f64 = 0.1;
/// The radial stock (mm) that the spiral leaves and the finish lap removes.
const FINISH_ALLOWANCE: f64 = super::pocket_v2::V2_FINISH_ALLOWANCE;
/// The tolerance (mm) of the spiral, the load reading and the finish.
const PLAN_TOLERANCE: f64 = 0.001;
/// The plans of one job at smaller spiral steps when the measured load is
/// above its bound, and the factor of each step.
const STEP_TRIES: usize = 4;
const STEP_SHRINK: f64 = 0.8;
/// The height (mm) above Top of Part where the helix starts.
const HELIX_AIR: f64 = 0.5;

fn refuse(what: &str) -> GenError {
    refused(V2_ADAPTIVE, what)
}

fn geometry<T, E: std::fmt::Display>(r: Result<T, E>) -> Result<T, GenError> {
    named(V2_ADAPTIVE, r)
}

/// Refuses each parameter that the V2 path planner does not honour. Each
/// field is named, so a new field does not compile until its author decides.
fn supported(p: &PocketParams, corner_relief: &CornerRelief) -> Result<(), GenError> {
    let PocketParams {
        tool_diameter: _,
        // Not read by 2D Adaptive on either planner: the load is the step.
        stepover: _,
        stock_to_leave,
        clearance_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb,
        // 2D Adaptive sets it.
        strategy: _,
        // The hop plane between passes: V2 makes no hop.
        retract_z: _,
        entry,
        helix_radius: _,
        optimal_load: _,
        blend_turns,
        blend_radius: _,
        links,
    } = p;
    if !*climb {
        return Err(refuse("does not plan conventional milling yet"));
    }
    if *stock_to_leave != 0.0 {
        return Err(refuse("does not plan stock to leave yet: set it to 0"));
    }
    if *entry != Entry3D::Helix {
        return Err(refuse("enters by a helix only: set Entry to Helix"));
    }
    if *blend_turns {
        return Err(refuse("does not plan turning-point blends yet"));
    }
    if *corner_relief != CornerRelief::default() {
        return Err(refuse("does not plan corner relief yet"));
    }
    if links.helix_pitch != 0.0 {
        return Err(refuse(
            "does not plan a helix pitch yet: set it to 0 and use the ramp angle",
        ));
    }
    supported_links(links).map_err(refuse)
}

/// True when no setting of `p` alone is refused: the checks of [`supported`]
/// and the method with no recipe. The heights and the tool do not count.
#[must_use]
pub fn adaptive_v2_settings(p: &PocketParams, method: AdaptiveMethod, corner_relief: &CornerRelief) -> bool {
    matches!(method, AdaptiveMethod::Spiral) && supported(p, corner_relief).is_ok()
}

/// The recipe's output and notes, or its refusal by name. An incomplete
/// plan is refused: no pocket is cut in part.
fn done(v: Verdict<SpiralPlan>) -> Result<(SpiralPlan, Vec<String>), GenError> {
    match v {
        Verdict::Done {
            out,
            fallbacks,
            notes,
        } if fallbacks.is_empty() => {
            Ok((out, notes.iter().map(|n| n.text().to_string()).collect()))
        }
        Verdict::Done { .. } | Verdict::Incomplete { .. } => Err(refuse(
            "could plan only part of the pocket, or only by a fallback",
        )),
        Verdict::Refused(r) => Err(refuse(&format!("is refused: {r}"))),
    }
}

/// The steps of one level: the helix, the spiral with its closing lap, then
/// each finish lap from a plunge in the disc that the closing lap cleared.
fn steps(
    plan: &SpiralPlan,
    heights: Heights,
    choice: &EntryChoice,
    tool: ToolShape,
) -> Result<Plan, GenError> {
    let curve = geometry(Curve::new(
        flat(V2_ADAPTIVE, plan.spiral.pts())?,
        None,
        false,
        0,
        Family::Ring,
    ))?;
    let cut = geometry(Cut::new(curve, None))?;
    let mut steps = vec![
        Step::Entry(plan.entry.clone()),
        Step::Cut(cut),
        Step::Exit(exit_at(V2_ADAPTIVE, heights)?),
    ];
    let lap = plan.spiral.closing();
    let lap = lap
        .split_last()
        .map(|(_, rest)| rest.to_vec())
        .unwrap_or_default();
    let cleared = geometry(Area::new(geometry(Region::new(vec![geometry(
        Loop::new(lap),
    )?]))?))?;
    finish_steps(
        V2_ADAPTIVE,
        &mut steps,
        &plan.finish,
        &plan.arcs,
        &cleared,
        heights,
        choice,
        tool,
    )?;
    geometry(Plan::new(steps))
}

/// The radial step (mm) of the spiral that holds the optimal load on its
/// innermost turn. The load names the contact angle of a straight wall,
/// `cos a = 1 - 2 load`. A turn inside the stock engages more of the cutter
/// at the same radial step, the most on the first turn: centre radius
/// `x = helix + step`, stock left from radius `helix + r`. The law of cosines
/// gives `x^2 + 2 r x cos a - (helix^2 + 2 helix r) = 0`. The step is never
/// above the straight-wall step, `load * D`.
fn spiral_step(diameter: f64, load: f64, helix: f64) -> f64 {
    let r = diameter * 0.5;
    let rc = r * (1.0 - 2.0 * load);
    let x = (rc * rc + helix * helix + 2.0 * helix * r).sqrt() - rc;
    (x - helix).min(load * diameter)
}

/// The load of the moves of `path`, read off a solid stock over `walls`:
/// refused above the operation's optimal load and [`V2_LOAD_TOLERANCE`].
fn check_load(p: &PocketParams, walls: &Region, path: &Toolpath) -> Result<(), GenError> {
    let spec = crate::quality::QualitySpec::new(p.tool_diameter);
    let mut stock = geometry(crate::quality::stock_for(
        walls,
        p.top_z,
        p.bottom_z,
        p.tool_diameter,
        &spec,
    ))?;
    let quality = geometry(crate::quality::measure(path, &mut stock, &spec))?;
    let load = quality.max_load();
    let limit = p.optimal_load * (1.0 + V2_LOAD_TOLERANCE);
    if !load.is_finite() || load > limit {
        let at = quality.max_at;
        return Err(refuse(&format!(
            "is refused: the moves load the tool to {:.1} % of its diameter at X{:.3} Y{:.3} Z{:.3}, above the optimal load {:.1} %",
            load * 100.0,
            at.x,
            at.y,
            at.z,
            p.optimal_load * 100.0
        )));
    }
    Ok(())
}

/// The V2 path of a 2D Adaptive of `walls` (one outline with no island):
/// for each level a helix, the morphing spiral and the finish lap; between
/// levels the tool goes to the clearance plane. The top of the stock must
/// not stand above Top of Part: the caller checks it.
pub fn adaptive_v2(
    p: &PocketParams,
    method: AdaptiveMethod,
    walls: &Region,
    corner_relief: &CornerRelief,
) -> Result<Toolpath, GenError> {
    match method {
        AdaptiveMethod::Spiral => {}
        // `recipe_trochoidal` holds no lift between its strokes, no finish
        // lap and no coverage check: its path would cut in part.
        AdaptiveMethod::Trochoidal => {
            return Err(refuse(
                "does not plan the Trochoidal method yet: its recipe plans no link between the strokes and no finish lap; set Method to Spiral",
            ));
        }
    }
    p.validate()?;
    supported(p, corner_relief)?;
    if walls.loops().iter().filter(|l| l.area() > 0.0).count() != 1 {
        return Err(refuse(
            "plans one pocket outline at a time: pick one pocket",
        ));
    }
    if walls.loops().len() != 1 {
        return Err(refuse("does not plan islands yet"));
    }
    let r = p.tool_diameter * 0.5;
    let selection = geometry(selection_of_area(walls))?;
    let tool = geometry(ToolShape::disc(r, 0.0, false, p.top_z - p.bottom_z + r))?;
    let bounds = geometry(Bounds::new(None, Region::empty(), p.top_z, p.bottom_z))?;
    let material = geometry(MaterialChoice::new(
        p.links.ramp_angle,
        Some(p.helix_radius),
    ))?;
    let choice = geometry(EntryChoice::new(EntryKind::Helix, 0.0, vec![]))?.with_material(material);
    let lead = geometry(LeadIn::new(LeadKind::Arc, r, std::f64::consts::FRAC_PI_2))?;
    let air = HELIX_AIR.min(p.clearance_z - p.top_z);
    // The levels at the radial `step`, emitted, and the notes of the recipe.
    let plan_at = |step: f64| -> Result<(Toolpath, Vec<String>), GenError> {
        let mut levels: Vec<(Plan, WorkPlane)> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        for z in cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)? {
            crate::cancel::check_inner()?;
            let heights = geometry(Heights::new(p.top_z - z, air, p.clearance_z - z))?;
            let plane = geometry(WorkPlane::setup_xy(z))?;
            let recipe = SpiralRecipe {
                engine: PlannerEngine::New,
                selection: &selection,
                bounds: &bounds,
                plane,
                tool,
                leave: FINISH_ALLOWANCE,
                step,
                start: 0.0,
                corner_round: 0.0,
                tol: PLAN_TOLERANCE,
                entry: &choice,
                entry_stage: geometry(EntryStage::new(
                    heights,
                    geometry(ArcChoice::new(r, 90.0))?,
                    FIT_TOL,
                ))?,
                stock: &Solid,
                leads: SpiralLeads {
                    lead_in: lead,
                    out_radius: r,
                    lift: 0.0,
                    overlap: 0.0,
                },
            };
            let (plan, said) = match spiral_recipe(&recipe) {
                Ok(v) => done(v)?,
                Err(e) => return Err(refuse(&format!("is refused: at Z{z:.3}, {}", e.text()))),
            };
            notes.extend(
                said.into_iter()
                    .filter(|n| !notes.contains(n))
                    .collect::<Vec<_>>(),
            );
            levels.push((steps(&plan, heights, &choice, tool)?, plane));
        }
        if levels.is_empty() {
            return Err(GenError::Empty("the pocket has no level".into()));
        }
        let plans: Vec<LevelPlan<'_>> = levels
            .iter()
            .map(|(plan, plane)| LevelPlan {
                plan,
                plane: *plane,
            })
            .collect();
        let emit_h = geometry(EmitHeights::new(p.clearance_z, p.top_z))?;
        let feeds = geometry(EmitFeeds::new(p.feed, p.plunge_feed, p.plunge_feed))?;
        let path = geometry(emit_levels(&plans, emit_h, feeds))?.path;
        Ok((path, notes))
    };
    // The closed-form step holds the load on a round first turn; the
    // measured moves are the judge.
    let first = spiral_step(p.tool_diameter, p.optimal_load, p.helix_radius);
    let ((mut path, mut notes), step) = hold_load(first, plan_at, |(path, _)| check_load(p, walls, path))?;
    if step < first {
        notes.push(format!(
            "{V2_ADAPTIVE}: the spiral step is {step:.3} mm, below the first estimate {first:.3} mm, to hold the optimal load"
        ));
    }
    path.notes.extend(notes);
    Ok(path)
}

/// The plan of the first step that `judge` accepts, and that step. Above
/// the bound the plan is made again at a smaller step, at most
/// [`STEP_TRIES`] times, then refused with the last judgement.
fn hold_load<T>(
    first: f64,
    mut plan_at: impl FnMut(f64) -> Result<T, GenError>,
    mut judge: impl FnMut(&T) -> Result<(), GenError>,
) -> Result<(T, f64), GenError> {
    let mut step = first;
    let mut refusal = None;
    for _ in 0..STEP_TRIES {
        let planned = plan_at(step)?;
        match judge(&planned) {
            Ok(()) => return Ok((planned, step)),
            Err(e) => refusal = Some(e),
        }
        step *= STEP_SHRINK;
    }
    Err(refusal.unwrap_or_else(|| refuse("is refused: no spiral step was tried")))
}

#[cfg(test)]
#[path = "adaptive_v2_tests.rs"]
mod tests;
