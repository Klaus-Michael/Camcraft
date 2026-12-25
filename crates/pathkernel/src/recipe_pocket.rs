//! Implements the recipes of 2D Pocket (Waterline, Offset rings, Zigzag, Auto) and 2D Offset on the path kernel (#4895 step c3, design `docs/design/path-kernel-k0-rev3.md` 1.2, 2.2 "Offset rings" and "Zigzag rows" and 7.4 row c3, `docs/decisions/4895-c3-pocket-recipes.md`): region, seed, the guide of rings (c1) or rows (c2) with its construction reading, the helix entry, the material reading of the load stage (a5), the link of each cut to the next, and, for rings, the finish lap and the arc fit (offset rings after Held, On the Computational Geometry of Pocket Machining, 1991; zigzag pocketing after machine-tool handbooks; our own design record).
//!
//! The recipe has no geometry of its own (2.2): it validates its inputs,
//! calls each stage and carries each verdict, as `recipe_spiral` does. A
//! refusal of any stage refuses the recipe by name, with the stage named. It
//! runs only on the new planner ([`PlannerEngine::New`]); the old planner is
//! the default, and no caller outside the kernel laws runs it yet.
//!
//! - Waterline and Offset rings run the offset rings; Zigzag the zigzag rows;
//!   Auto runs the strategy that the caller says that `PocketStrategy::resolve`
//!   picked, and names it in a note (1.2).
//! - 2D Offset has no stage that fits yet: it is refused by name
//!   ([`RECIPE_OFFSET2D_NO_STAGE`]).
//! - The finish of the zigzag rows has no stage yet (the closing ring that
//!   c2 dropped): the plan is incomplete, with the lap band as its gap.

mod carry;
mod chain;
mod stock;

pub use carry::PocketRefusal;

use carry::Carry;
use chain::{entry_cut, flat_circle, link_all, load_cuts, swept_of_rings};
use stock::Bored;

use crate::entry::{Entry, EntryChoice, EntryPlanner, EntryStage, Seed, seed};
use crate::finish::{Finish, FinishInput, LEAD_OUT_SWEEP, LeadOut, finish};
use crate::guide::STEP_ABOVE_DIAMETER;
use crate::guide::rings_limit::{LimitedRings, Opening, RingsInput, rings_limit};
use crate::guide::rows_limit::{LimitedRows, RowsInput, rows_limit};
use crate::link::{Hop, LinkPolicy};
use crate::load::{LimitInput, LimitReading, StockRead};
use crate::recipe_spiral::{LapArcs, SpiralLeads};
use crate::verdict::{Gap, Note, Refusal, Stage, Verdict};
use crate::{Bounds, MaterialSide, PlannerEngine, Point2, Selection, ToolShape, WorkPlane, region};

/// Refusal reason: the recipe was asked on the old planner.
pub const RECIPE_PLANNER_OLD: &str = "the kernel recipe of 2D Pocket runs only on the new planner; the old planner is the default";
/// Refusal reason: 2D Offset has no kernel stage that fits.
pub const RECIPE_OFFSET2D_NO_STAGE: &str = "2D Offset has no kernel stage yet: the offset rings guide clears a pocket from a helix opening and has no offset count and no open contour; no stage makes the offset curves of 2D Offset";
/// Refusal reason: the entry is not a helix centred on S.
pub const RECIPE_ENTRY_OFF_SEED: &str = "the entry of the pocket recipe is not a helix centred on the entry point of the pocket";
/// Refusal reason: a first cut, a swept region or a stock of the pocket recipe could not be built.
pub const RECIPE_GEOMETRY: &str = "the geometry of the pocket recipe failed (the first cut, the swept region or the cleared stock)";
/// Refusal reason: more cuts than the recipe reads one by one.
pub const RECIPE_TOO_MANY_CUTS: &str = "the pocket recipe reads at most 20000 cuts one by one";
/// Refusal reason: the zigzag rows have no finish stage (no closing ring) and no lap band.
pub const RECIPE_ROWS_NO_FINISH: &str = "the finish of the zigzag rows has no stage: the closing ring is not made (c2), and the leave is 0 so there is no lap band to name as the part that is not made";

/// The most cuts that the recipe reads one by one (a new number, `docs/decisions/4895-c3-pocket-recipes.md`).
pub const MAX_CUTS: usize = 20_000;

/// What `PocketStrategy::resolve` picked for Auto (the motion crate's law, which the kernel does not copy).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picked {
    Waterline,
    Zigzag { angle_deg: f64 },
}

/// The operation and its strategy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PocketKind {
    /// 2D Pocket, Waterline: the offset rings.
    Waterline,
    /// 2D Pocket, Offset rings: the offset rings.
    OffsetRings,
    /// 2D Pocket, Zigzag: rows at `angle_deg` from +X.
    Zigzag { angle_deg: f64 },
    /// 2D Pocket, Auto: what the caller's `resolve` picked.
    Auto(Picked),
    /// 2D Offset: refused by name.
    Offset2d,
}

/// The inputs of the recipe: the operation's choices, each one required.
pub struct PocketRecipe<'a> {
    /// The planner switch: the recipe runs only on [`PlannerEngine::New`].
    pub engine: PlannerEngine,
    pub kind: PocketKind,
    /// The pocket walls (and islands) to clear inside.
    pub selection: &'a Selection,
    pub bounds: &'a Bounds,
    pub plane: WorkPlane,
    pub tool: ToolShape,
    /// The stock to leave on the walls (mm).
    pub leave: f64,
    /// The step: the largest distance between two neighbour cuts and the load limit (mm).
    pub step: f64,
    /// The angle (rad, from +X) where the helix meets the flat circle.
    pub start: f64,
    /// The tolerance of the guide, the load reading and the finish (mm).
    pub tol: f64,
    /// The helix entry: its kind, angle, radius and the picked S, if any.
    pub entry: &'a EntryChoice,
    /// The heights, lead arc and chord tolerance of the entry stage.
    pub entry_stage: EntryStage,
    /// The stock at the level before the entry.
    pub stock: &'a dyn StockRead,
    pub leads: SpiralLeads,
    /// The link policy of the hops between the cuts.
    pub link: LinkPolicy,
}

/// The cuts of the plan.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Rings(LimitedRings),
    Rows(LimitedRows),
}

/// The plan of the recipe: the output of each stage, in the order of the chain.
#[derive(Clone, Debug, PartialEq)]
pub struct PocketPlan {
    pub seed: Seed,
    pub fill: Fill,
    pub entry: Entry,
    pub load: LimitReading,
    /// The hop from the flat circle to the first cut, then from each cut to the next.
    pub hops: Vec<Hop>,
    /// The finish laps of the rings; none for the rows (their plan is incomplete).
    pub finish: Option<Finish>,
    /// The arcs of each finish lap.
    pub arcs: Vec<LapArcs>,
}

/// The recipe of 2D Pocket and 2D Offset: pure in its inputs. Each input is
/// checked before any stage runs; then region (1) at the leave and at leave
/// 0, seed (6s), the guide (2) with its construction reading, the helix
/// entry (6), the load reading (3) on the stock after the entry, the link
/// (5) and, for the rings, the finish (7) and the fit (8) of each lead and lap.
pub fn pocket_recipe(rc: &PocketRecipe<'_>) -> Result<Verdict<PocketPlan>, PocketRefusal> {
    if rc.engine != PlannerEngine::New {
        return Err(Refusal::new(Stage::Recipe, RECIPE_PLANNER_OLD).fix("set CAMCRAFT_PLANNER=new to run the kernel recipe").into());
    }
    let (rings, pick) = match rc.kind {
        PocketKind::Waterline | PocketKind::OffsetRings => (true, None),
        PocketKind::Zigzag { angle_deg } => (false, Some(angle_deg)),
        PocketKind::Auto(Picked::Waterline) => (true, None),
        PocketKind::Auto(Picked::Zigzag { angle_deg }) => (false, Some(angle_deg)),
        PocketKind::Offset2d => {
            return Err(Refusal::new(Stage::Recipe, RECIPE_OFFSET2D_NO_STAGE).fix("use the offset rings of 2D Pocket, or wait for the offset stage").into());
        }
    };
    if rc.step > 2.0 * rc.tool.radius() {
        return Err(Refusal::new(Stage::Recipe, STEP_ABOVE_DIAMETER).fix("use a stepover of the tool diameter or less").into());
    }
    let limit_in = LimitInput::new(rc.step, rc.tol)?;
    let l = rc.leads;
    let finish_in = FinishInput::new(rc.leave, rc.tol, l.lead_in, LeadOut::new(l.out_radius, LEAD_OUT_SWEEP, l.lift)?, l.overlap)?;
    let clearing = region(rc.selection, MaterialSide::Inside, rc.bounds, rc.plane, rc.tool, rc.leave)?;
    let laps = region(rc.selection, MaterialSide::Inside, rc.bounds, rc.plane, rc.tool, 0.0)?;
    let s = seed(&clearing, rc.entry)?;
    let mut c = Carry::default();
    if let PocketKind::Auto(p) = rc.kind {
        let named = if matches!(p, Picked::Waterline) { "Waterline (offset rings)" } else { "Zigzag (zigzag rows)" };
        c.note(Note::new(Stage::Recipe, format!("Auto resolved to {named}"))?);
    }
    let opening = Opening::new(s.at(), s.helix_radius())?;
    let (fill, cuts) = if rings {
        let g = c.take(Stage::Guide, rings_limit(&clearing, &opening, &RingsInput::new(rc.step, rc.tol)?)?)?;
        let cuts = g.cuts();
        (Fill::Rings(g), cuts)
    } else {
        let angle = pick.unwrap_or(0.0);
        let g = c.take(Stage::Guide, rows_limit(&clearing, &opening, &RowsInput::new(rc.step, rc.tol, angle)?)?)?;
        let cuts = g.cuts();
        (Fill::Rows(g), cuts)
    };
    if cuts.len() > MAX_CUTS {
        return Err(Refusal::new(Stage::Recipe, RECIPE_TOO_MANY_CUTS).fix("use a larger step").into());
    }
    let entry = c.take(Stage::Entry, rc.entry_stage.entry(&entry_cut(&s, rc.start)?, &clearing, &crate::Region::empty(), rc.entry)?)?;
    chain::centred(&entry, s.at())?;
    let ToolShape::Disc(d) = rc.tool;
    let reach = rc.tool.radius() - d.corner_radius();
    let bored = Bored { stock: rc.stock, at: s.at(), radius: s.helix_radius() + reach };
    let load = load_cuts(&clearing, &bored, &limit_in, &cuts, reach, matches!(fill, Fill::Rows(_)), &mut c)?;
    let hops = link_all(&clearing, &flat_circle(&s, rc.start)?, &fill, rc.link, &mut c)?;
    let (finish_out, arcs) = match &fill {
        Fill::Rings(g) => {
            let fin = c.take(Stage::Finish, finish(&laps, &swept_of_rings(g)?, &cuts, &[], &finish_in)?)?;
            let arcs = chain::fit_laps(&fin, &mut c)?;
            (Some(fin), arcs)
        }
        Fill::Rows(_) => {
            c.gap(Stage::Finish, band(&clearing, &laps, s.at())?);
            c.note(Note::new(Stage::Finish, "the zigzag rows have no finish stage: the closing ring is not made, so the lap band is left")?);
            (None, Vec::new())
        }
    };
    c.close(PocketPlan { seed: s, fill, entry, load, hops, finish: finish_out, arcs })
}

/// The lap band of the zigzag rows as a gap: the area of the tool-centre
/// area at leave 0 that the area at the leave does not hold. Refused
/// ([`RECIPE_ROWS_NO_FINISH`]) when the band is empty.
fn band(clearing: &crate::KernelRegion, laps: &crate::KernelRegion, at: Point2) -> Result<Gap, Refusal> {
    let area = |r: &crate::KernelRegion| r.planar().map(|p| p.center().area());
    let bad = || Refusal::new(Stage::Recipe, RECIPE_GEOMETRY);
    let a = area(laps).ok_or_else(bad)? - area(clearing).ok_or_else(bad)?;
    Gap::new(a, at).map_err(|_| Refusal::new(Stage::Finish, RECIPE_ROWS_NO_FINISH).at(at).fix("set a leave above 0, or wait for the closing ring of the rows"))
}
