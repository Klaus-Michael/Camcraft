//! Implements the recipe of 2D Adaptive (Spiral) on the path kernel (#4895 step a8, design `docs/design/path-kernel-k0-rev3.md` 2.2 "Morphing spiral" and 7.2 row a8): region, seed, boundary field, morphing spiral, helix entry, load limit, finish lap and arc fit, chained with each stage verdict carried (spiral clearing after Held, On the Computational Geometry of Pocket Machining, 1991; our own design record).
//!
//! The recipe has no geometry of its own (2.2): it validates its inputs,
//! calls each stage, and carries each verdict. A refusal of any stage
//! refuses the recipe by name, with the stage named; an incomplete stage
//! makes the plan incomplete. It runs only on the new planner
//! ([`PlannerEngine::New`]); the old planner is the default, and no caller
//! outside the kernel laws runs it yet (`docs/decisions/4895-a8-spiral-recipe.md`).

pub(crate) mod carry;

pub use carry::RecipeRefusal;

use carry::Carry;

use crate::boundary::{BoundaryField, FieldInput, boundary_field};
use crate::entry::{Entry, EntryChoice, EntryKind, EntryPlanner, EntryStage, Seed, seed};
use crate::finish::{Finish, FinishInput, LEAD_OUT_SWEEP, LeadIn, LeadOut, finish};
use crate::fit::{FitArc, fit_round};
use crate::guide::spiral::{MorphSpiral, SpiralInput, spiral_guide};
use crate::guide::{Curve, Family, STEP_ABOVE_DIAMETER};
use crate::load::{LimitInput, LimitReading, StockRead, load_limit};
use crate::plan::Cut;
use crate::verdict::{Refusal, Stage, Verdict};
use crate::{Bounds, KERNEL_TOL, Loop, MaterialSide, PlanePoint, PlannerEngine, Point2, Region, Selection, ToolShape, WorkPlane, region};

/// Refusal reason: the recipe was asked on the old planner.
pub const RECIPE_PLANNER_OLD: &str = "the kernel recipe of 2D Adaptive (Spiral) runs only on the new planner; the old planner is the default";
/// Refusal reason of the two recipes with a spiral (Spiral, and the opening of Trochoidal): the entry is not a helix centred on S.
pub const RECIPE_ENTRY_OFF_SEED: &str = "the entry of the recipe is not a helix centred on the entry point of the spiral";
/// Refusal reason: the first cut or the swept region of the spiral could not be built.
pub const RECIPE_GEOMETRY: &str = "the geometry of the spiral recipe failed (the first cut or the swept region of the spiral)";

/// The rays of the boundary field (design 4.1: the count of the "Pass criteria").
pub const SPIRAL_RAYS: usize = 3600;

/// The fix of a field that a spiral cannot cover (2.3: the fix names the next strategy).
const NEXT_STRATEGY: &str = "pick another entry point; the next strategy, the edge-walking fronts, is not planned yet (milestone b)";

/// The leads of the finish lap that the operation gives (no default:
/// `docs/decisions/4895-a6-leave-finish.md`). The sweep of the lead out is
/// the recipe's ([`crate::finish::LEAD_OUT_SWEEP`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpiralLeads {
    /// The lead in: its kind, radius and sweep.
    pub lead_in: LeadIn,
    /// The radius of the lead out (mm).
    pub out_radius: f64,
    /// The lift of the lead out above the floor (mm).
    pub lift: f64,
    /// How far the lap runs on past its start (mm).
    pub overlap: f64,
}

/// The inputs of the recipe: the operation's choices, each one required.
pub struct SpiralRecipe<'a> {
    /// The planner switch: the recipe runs only on [`PlannerEngine::New`].
    pub engine: PlannerEngine,
    /// The pocket walls (and islands) to clear inside.
    pub selection: &'a Selection,
    pub bounds: &'a Bounds,
    pub plane: WorkPlane,
    pub tool: ToolShape,
    /// The stock to leave on the walls (mm).
    pub leave: f64,
    /// The step: the largest radial step per turn and the load limit (mm).
    pub step: f64,
    /// The angle (rad, from +X, counter-clockwise) where the spiral leaves the flat circle.
    pub start: f64,
    /// The radius of the convex corners of the spiral boundary (mm).
    pub corner_round: f64,
    /// The tolerance of the field, the spiral, the load reading and the finish (mm).
    pub tol: f64,
    /// The helix entry: its kind, angle, radius and the picked S, if any.
    pub entry: &'a EntryChoice,
    /// The heights, lead arc and chord tolerance of the entry stage.
    pub entry_stage: EntryStage,
    /// The stock at the level before the entry.
    pub stock: &'a dyn StockRead,
    pub leads: SpiralLeads,
}

/// The arcs of one finish lap: its lead in, the lap and its lead out.
#[derive(Clone, Debug, PartialEq)]
pub struct LapArcs {
    pub lead_in: Vec<FitArc>,
    pub lap: Vec<FitArc>,
    pub lead_out: Vec<FitArc>,
}

/// The plan of the recipe: the output of each stage, in the order of the chain.
#[derive(Clone, Debug, PartialEq)]
pub struct SpiralPlan {
    pub seed: Seed,
    pub field: BoundaryField,
    pub spiral: MorphSpiral,
    pub entry: Entry,
    pub load: LimitReading,
    pub finish: Finish,
    /// The arcs of each finish lap, in the order of the laps.
    pub arcs: Vec<LapArcs>,
}

/// The recipe of 2D Adaptive (Spiral): pure in its inputs. Each input is
/// checked before any stage runs; then region (1), seed (6s), boundary
/// field (1a) and its strategy result (2.4), morphing spiral (2), helix
/// entry (6), load limit (3) on the stock after the entry, finish (7) and
/// the fit (8) of each lead and lap.
pub fn spiral_recipe(rc: &SpiralRecipe<'_>) -> Result<Verdict<SpiralPlan>, RecipeRefusal> {
    if rc.engine != PlannerEngine::New {
        return Err(Refusal::new(Stage::Recipe, RECIPE_PLANNER_OLD).fix("set CAMCRAFT_PLANNER=new to run the kernel recipe").into());
    }
    let spiral_in = SpiralInput::new(rc.step, rc.start, rc.tol)?;
    if rc.step > 2.0 * rc.tool.radius() {
        return Err(Refusal::new(Stage::Recipe, STEP_ABOVE_DIAMETER).fix("use a stepover of the tool diameter or less").into());
    }
    let field_in = FieldInput::new(None, rc.corner_round, SPIRAL_RAYS, rc.step, rc.tol)?;
    let limit_in = LimitInput::new(rc.step, rc.tol)?;
    let l = rc.leads;
    let finish_in = FinishInput::new(rc.leave, rc.tol, l.lead_in, LeadOut::new(l.out_radius, LEAD_OUT_SWEEP, l.lift)?, l.overlap)?;
    let clearing = region(rc.selection, MaterialSide::Inside, rc.bounds, rc.plane, rc.tool, rc.leave)?;
    let laps = region(rc.selection, MaterialSide::Inside, rc.bounds, rc.plane, rc.tool, 0.0)?;
    let s = seed(&clearing, rc.entry)?;
    let mut c = Carry::default();
    let field = c.take(Stage::Boundary, boundary_field(&clearing, &s, &field_in)?)?;
    if let Some(why) = field.strategy_result() {
        return Err(Refusal::new(Stage::Boundary, why).at(s.at()).fix(NEXT_STRATEGY).into());
    }
    let spiral = c.take(Stage::Guide, spiral_guide(&clearing, &field, &spiral_in)?)?;
    let entry = c.take(Stage::Entry, rc.entry_stage.entry(&first_cut(&spiral)?, &clearing, &Region::empty(), rc.entry)?)?;
    centred(&entry, s.at())?;
    let ToolShape::Disc(d) = rc.tool;
    let bored = Bored { stock: rc.stock, at: s.at(), radius: s.helix_radius() + rc.tool.radius() - d.corner_radius() };
    let cuts = vec![spiral.pts().to_vec()];
    let load = c.take(Stage::Load, load_limit(&clearing, &bored, &limit_in.with_corners(field.places()), &cuts)?)?;
    let fin = c.take(Stage::Finish, finish(&laps, &swept_of(&spiral)?, &cuts, field.places(), &finish_in)?)?;
    let flat = |pts: &[Point2]| pts.iter().map(|q| (*q, 0.0)).collect::<Vec<_>>();
    let mut arcs = Vec::with_capacity(fin.laps.len());
    for (k, lap) in fin.laps.iter().enumerate() {
        let mut fit = |run: &[(Point2, f64)], what: &str| {
            fit_round(run)
                .map_err(RecipeRefusal::from)
                .and_then(|v| c.take(Stage::Fit, v))
                .map_err(|e| e.of(&format!("the fit of {what} of finish lap {}", k + 1)))
        };
        let lead_in = fit(&flat(lap.lead_in()), "the lead in")?;
        let round = fit(&flat(lap.lap()), "the lap")?;
        let lead_out = fit(lap.lead_out(), "the lead out")?;
        arcs.push(LapArcs { lead_in, lap: round, lead_out });
    }
    c.close(SpiralPlan { seed: s, field, spiral, entry, load, finish: fin, arcs })
}

/// The first cut as the entry stage reads it: from the spiral start, along
/// the counter-clockwise tangent of the flat circle there, so that the
/// helix that ends tangent to it is centred on S.
pub(crate) fn first_cut(m: &MorphSpiral) -> Result<Cut, Refusal> {
    let bad = || Refusal::new(Stage::Recipe, RECIPE_GEOMETRY);
    let (at, p0) = (m.at(), *m.pts().first().ok_or_else(bad)?);
    let (dx, dy) = (p0.x - at.x, p0.y - at.y);
    if !crate::finite(&[dx, dy]) || dx.hypot(dy) <= KERNEL_TOL {
        return Err(bad().at(at));
    }
    let q = Point2::new(p0.x - dy, p0.y + dx);
    Cut::new(Curve::new(vec![PlanePoint::flat(p0)?, PlanePoint::flat(q)?], None, false, 0, Family::Row)?, None)
}

/// Refused unless the entry is a helix whose arcs are each centred on S.
pub(crate) fn centred(e: &Entry, at: Point2) -> Result<(), Refusal> {
    let off = |c: Point2| (c.x - at.x).hypot(c.y - at.y) > KERNEL_TOL;
    match e.arcs().iter().map(|a| a.centre()).find(|c| off(*c)) {
        _ if e.kind() != EntryKind::Helix || e.arcs().is_empty() => Err(Refusal::new(Stage::Recipe, RECIPE_ENTRY_OFF_SEED).at(at)),
        Some(c) => Err(Refusal::new(Stage::Recipe, RECIPE_ENTRY_OFF_SEED).at(c)),
        None => Ok(()),
    }
}

/// The region that the spiral swept: the disc of its closing lap (`docs/decisions/4895-a6-leave-finish.md`).
fn swept_of(m: &MorphSpiral) -> Result<Region, Refusal> {
    let bad = |_| Refusal::new(Stage::Recipe, RECIPE_GEOMETRY);
    let lap = m.closing().split_last().map(|(_, rest)| rest.to_vec()).unwrap_or_default();
    Region::new(vec![Loop::new(lap).map_err(bad)?]).map_err(bad)
}

/// The stock after the helix and the flat circle: no material within the
/// reach of the flat bottom of the tool about S (reads high, never low).
struct Bored<'a> {
    stock: &'a dyn StockRead,
    at: Point2,
    radius: f64,
}

impl StockRead for Bored<'_> {
    fn material_at(&self, q: Point2) -> Option<bool> {
        if (q.x - self.at.x).hypot(q.y - self.at.y) <= self.radius { Some(false) } else { self.stock.material_at(q) }
    }
    /// The bore is air, and this reader owns no circle loop, so the material
    /// boundary is the inner stock's. The bore circle is not marked.
    fn boundary(&self) -> Vec<&Loop> {
        self.stock.boundary()
    }
}
