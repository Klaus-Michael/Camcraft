//! Implements the recipe of 2D Adaptive (Trochoidal) on the edge-walking fronts of the path kernel (#4895 step b5, design `docs/design/path-kernel-k0-rev3.md` 2.2 "Edge-walking fronts" and 7.3 row b5): region, seed, boundary field with a cap, the opening spiral, helix entry, distance field, branch order and hairpin strokes, chained with each stage verdict carried (shortest path maps after Lee and Preparata 1984 and Mitchell 1996; our own design record).
//!
//! The recipe has no geometry of its own (2.2): it validates its inputs,
//! calls each stage, and carries each verdict. A refusal of any stage
//! refuses the recipe by name, with the stage named. The plan is incomplete
//! (`Verdict::Incomplete`, with the gaps of the opening) wherever the
//! opening spiral leaves the pocket to the fronts, since no stage yet checks
//! that the fronts cover it; and each plan carries a note that the lift
//! between branches, the finish, the arc fit and the load reading of the
//! strokes are not planned (`docs/decisions/4895-b5-trochoidal-recipe.md`).
//! It runs only on the new planner ([`PlannerEngine::New`]); the old planner
//! is the default, and no caller outside the kernel laws runs it.

use crate::boundary::{BoundaryField, FIELD_JUMP, FieldInput, boundary_field};
use crate::distance::{DistInput, DistanceField, MAX_DIST_COORD, distance_field};
use crate::entry::{Entry, EntryChoice, EntryPlanner, EntryStage, Seed, seed};
use crate::guide::STEP_ABOVE_DIAMETER;
use crate::guide::spiral::{MorphSpiral, SpiralInput, spiral_guide};
use crate::hairpin::{HairpinInput, HairpinPlan, hairpin};
use crate::order::{BranchOrder, branch_order};
use crate::recipe_spiral::carry::Carry;
use crate::recipe_spiral::{centred, first_cut};
use crate::verdict::{Note, Refusal, Stage, Verdict};
use crate::{Bounds, MaterialSide, PlannerEngine, Region, Selection, ToolShape, WorkPlane, region};

pub use crate::recipe_spiral::RecipeRefusal;

/// Refusal reason: the recipe was asked on the old planner.
pub const RECIPE_PLANNER_OLD: &str = "the kernel recipe of 2D Adaptive (Trochoidal) runs only on the new planner; the old planner is the default";
/// Refusal reason: the cap of the opening spiral is not a finite number above the helix radius, or the first front (the cap plus the step) is out of the coordinate range ([`MAX_DIST_COORD`]).
pub const RECIPE_BAD_CAP: &str = "the cap of the opening spiral must be a finite number larger than the helix radius, and the cap plus one step must be below 1e12 mm";
/// Fix text of each jump of the opening field: an island inside the cap, or a wall step. It names no smaller cap, which only moves the refusal to a later stage.
const OPENING_JUMP_FIX: &str = "try another entry point; a later stage can still refuse it";

/// The rays of the boundary field of the opening spiral (design 4.1: the count of the "Pass criteria").
pub const OPENING_RAYS: usize = 3600;
/// The cap of the opening spiral, in tool diameters (`docs/decisions/4895-spiral-cap.md`: 2.5 x D, 20 for D8).
pub const CAP_DIAMETERS: f64 = 2.5;

/// The inputs of the recipe: the operation's choices, each one required (the cap has the default of Q10).
pub struct TrochoidalRecipe<'a> {
    /// The planner switch: the recipe runs only on [`PlannerEngine::New`].
    pub engine: PlannerEngine,
    /// The pocket walls (and islands) to clear inside.
    pub selection: &'a Selection,
    pub bounds: &'a Bounds,
    pub plane: WorkPlane,
    pub tool: ToolShape,
    /// The stock to leave on the walls (mm).
    pub leave: f64,
    /// The step of the fronts and of the opening (mm).
    pub step: f64,
    /// The cap of the opening spiral (mm); none is 2.5 x the tool diameter.
    pub cap: Option<f64>,
    /// The angle (rad, from +X, counter-clockwise) where the opening spiral leaves the flat circle.
    pub start: f64,
    /// The radius of the convex corners of the opening boundary (mm).
    pub corner_round: f64,
    /// The tolerance of the field, the fronts and the strokes (mm).
    pub tol: f64,
    /// The helix entry: its kind, angle, radius and the picked S.
    pub entry: &'a EntryChoice,
    /// The heights, lead arc and chord tolerance of the entry stage.
    pub entry_stage: EntryStage,
}

/// The plan of the recipe: the output of each stage, in the order of the chain.
#[derive(Clone, Debug, PartialEq)]
pub struct TrochoidalPlan {
    pub seed: Seed,
    pub field: BoundaryField,
    /// The opening spiral, capped.
    pub opening: MorphSpiral,
    pub entry: Entry,
    pub distance: DistanceField,
    pub order: BranchOrder,
    pub strokes: HairpinPlan,
}

/// The cap in use: the input, or 2.5 x the tool diameter. Refused
/// ([`RECIPE_BAD_CAP`]) at or below the helix radius of the entry (none
/// typed is half the tool radius, as in the seed stage), and where the first
/// front is out of range. A step that is not a number is refused by the
/// spiral, not here.
fn cap_of(rc: &TrochoidalRecipe<'_>) -> Result<f64, Refusal> {
    let cap = rc.cap.unwrap_or(CAP_DIAMETERS * 2.0 * rc.tool.radius());
    let helix = rc.entry.material().helix_radius().unwrap_or(0.5 * rc.tool.radius());
    if !cap.is_finite() || cap <= helix || cap + rc.step >= MAX_DIST_COORD {
        return Err(Refusal::new(Stage::Recipe, RECIPE_BAD_CAP).fix("use a cap larger than the helix radius (2.5 x the tool diameter is the default), or type a smaller helix diameter"));
    }
    Ok(cap)
}

/// The recipe of 2D Adaptive (Trochoidal): pure in its inputs. Each input
/// is checked before any stage runs; then region (1), seed (6s), boundary
/// field (1a) with the cap, the opening spiral (2), the helix entry (6), the
/// distance field (1b) from the first front `cap + step`, the branch order
/// (4) and the hairpin strokes (3h).
pub fn trochoidal_recipe(rc: &TrochoidalRecipe<'_>) -> Result<Verdict<TrochoidalPlan>, RecipeRefusal> {
    if rc.engine != PlannerEngine::New {
        return Err(Refusal::new(Stage::Recipe, RECIPE_PLANNER_OLD).fix("set CAMCRAFT_PLANNER=new to run the kernel recipe").into());
    }
    if rc.step > 2.0 * rc.tool.radius() {
        return Err(Refusal::new(Stage::Recipe, STEP_ABOVE_DIAMETER).fix("use a stepover of the tool diameter or less").into());
    }
    let cap = cap_of(rc)?;
    let spiral_in = SpiralInput::new(rc.step, rc.start, rc.tol)?;
    let field_in = FieldInput::new(Some(cap), rc.corner_round, OPENING_RAYS, rc.step, rc.tol)?;
    let dist_in = DistInput::new(rc.step, cap + rc.step, rc.tol)?;
    let hairpin_in = HairpinInput::new(rc.step, rc.tol)?;
    let clearing = region(rc.selection, MaterialSide::Inside, rc.bounds, rc.plane, rc.tool, rc.leave)?;
    let s = seed(&clearing, rc.entry)?;
    let mut c = Carry::default();
    let field = c.take(Stage::Boundary, boundary_field(&clearing, &s, &field_in)?)?;
    // The capped field leaves the pocket to the fronts (SPIRAL_NOT_STAR is not asked of an opening).
    // An island inside the cap is a jump: the fronts start at cap + step and leave the stock behind it. A wall step is a jump too, and gets the same text.
    let guided = match spiral_guide(&clearing, &field, &spiral_in) {
        Ok(v) => v,
        Err(e) if e.reason() == FIELD_JUMP => return Err(e.fix(OPENING_JUMP_FIX).into()),
        Err(e) => return Err(e.into()),
    };
    let opening = c.take(Stage::Guide, guided)?;
    let entry = c.take(Stage::Entry, rc.entry_stage.entry(&first_cut(&opening)?, &clearing, &Region::empty(), rc.entry)?)?;
    centred(&entry, s.at())?;
    let distance = c.take(Stage::Distance, distance_field(&clearing, &s, &dist_in)?)?;
    let order = c.take(Stage::Order, branch_order(&distance)?)?;
    let strokes = c.take(Stage::Hairpin, hairpin(&clearing, &distance, &order, &hairpin_in)?)?;
    c.note(Note::new(Stage::Recipe, NOT_PLANNED)?);
    c.close(TrochoidalPlan { seed: s, field, opening, entry, distance, order, strokes })
}

/// What the plan does not hold (`docs/decisions/4895-b5-trochoidal-recipe.md`).
pub const NOT_PLANNED: &str = "not planned: the lift and the plunge between branches (link, b4), the finish laps, the arc fit, the load reading of the strokes, and the check that the fronts cover what the opening leaves";
