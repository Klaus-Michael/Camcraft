//! Implements the recipe of 2D Contour on the path kernel (#4895 step a9, design `docs/design/path-kernel-k0-rev3.md` 1.2, 4.5 "2D Contour uses this stage alone (one lap for each level)" and 7.2 row a9): region at leave 0, the finish stage (7) and the fit (8) of each lead in, lap and lead out, chained with each stage verdict carried (the contour-parallel finish pass of Held, On the Computational Geometry of Pocket Machining, 1991; our own design record).
//!
//! The recipe has no geometry of its own and no clearing stage: it validates
//! its inputs, calls the finish stage and the fit, and carries each verdict.
//! The finish stage judges each lap against the passes that cleared the
//! stock before it (`docs/decisions/4895-a6-leave-finish.md`: "a9 must give
//! the region that its own passes or the air clear"): those passes are an
//! input, and a lap that cannot be judged is refused by name. A refusal of
//! any stage refuses the recipe, with the stage named. It runs only on the
//! new planner ([`PlannerEngine::New`]); the old planner is the default, and
//! no caller outside the kernel laws runs it
//! (`docs/decisions/4895-a9-contour-recipe.md`). The level ladder stays
//! outside the kernel: one call is one level.

mod blend_fit;
mod carry;
mod entry;
mod loop_gap;
mod part_gap;

pub use carry::ContourRefusal;
pub use entry::{ContourEntry, RECIPE_CONTOUR_ENTRY_OFF_LEAD, RECIPE_CONTOUR_ENTRY_UNCLEARED};
pub use part_gap::part_gap_text;

use blend_fit::blended_fit;
use carry::Carry;

use crate::boundary::CornerPlace;
use crate::finish::{BlendReading, Finish, FinishInput, LEAD_OUT_SWEEP, LeadIn, LeadOut, blend, finish, straight};
use crate::fit::{FitArc, FitPart, fit_lap, fit_round};
use crate::order::Direction;
use crate::region_build::{enclosed, wall_on_stock};
use crate::verdict::{Refusal, Stage, Verdict};
use crate::{Bounds, MaterialSide, PlannerEngine, Point2, Region, Selection, ToolShape, WorkPlane, region};

/// Refusal reason: the recipe was asked on the old planner.
pub const RECIPE_CONTOUR_OLD: &str = "the kernel recipe of 2D Contour runs only on the new planner; the old planner is the default";

/// Refusal reason: the part is nearer to the stock edge than the tool
/// radius, so no lap goes round it inside the stock (#7775).
pub const RECIPE_CONTOUR_NARROW: &str = "the stock is too narrow for the tool to go round the part: a lap would run along the stock edge and leave wall uncut";

/// The leads of the contour lap that the operation gives (no default:
/// `docs/decisions/4895-a6-leave-finish.md`). The sweep of the lead out is
/// the recipe's ([`crate::finish::LEAD_OUT_SWEEP`], as in step a8). A
/// straight lead in ([`crate::finish::LeadKind::Line`], #7779) has a
/// straight lead out of `out_radius` (its length); the lead out of each
/// other kind matches its lead in ([`LeadOut::of`], #8182).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContourLeads {
    /// The lead in: its kind, radius and sweep.
    pub lead_in: LeadIn,
    /// The radius of the lead out (mm).
    pub out_radius: f64,
    /// The lift of the lead out above the floor (mm).
    pub lift: f64,
    /// How far the lap runs on past its start (mm).
    pub overlap: f64,
}

/// What cleared the stock before the lap, as the finish stage reads it: the
/// tool-centre cuts of the passes (at depth, in cut order), the region that
/// their tool centre swept, and the convex corner places of the clearing.
#[derive(Clone, Copy, Debug)]
pub struct ContourCleared<'a> {
    pub cuts: &'a [Vec<Point2>],
    pub swept: &'a Region,
    pub places: &'a [CornerPlace],
}

/// The inputs of the recipe: the operation's choices, each one required.
pub struct ContourRecipe<'a> {
    /// The planner switch: the recipe runs only on [`PlannerEngine::New`].
    pub engine: PlannerEngine,
    /// The walls (and islands) of the level to cut along.
    pub selection: &'a Selection,
    pub bounds: &'a Bounds,
    pub plane: WorkPlane,
    pub tool: ToolShape,
    /// Which side of the walls the tool cuts. [`MaterialSide::Outside`]
    /// (#7775) laps the part walls only, clockwise for climb (with M3, as an
    /// island; the other way for conventional), never the stock outline; it
    /// needs the stock in `bounds`.
    pub side: MaterialSide,
    /// Climb (a lap with the material on its right, M3), or conventional
    /// (#7775: each lap the other way round, its leads on its right).
    pub direction: Direction,
    /// The stock that the clearing left on the walls (mm).
    pub leave: f64,
    /// The tolerance of the finish (mm).
    pub tol: f64,
    pub cleared: ContourCleared<'a>,
    pub leads: ContourLeads,
    /// The entry of the first lap (#8183): none plunges in cleared
    /// material, as the finish stage names the place.
    pub entry: Option<ContourEntry<'a>>,
    /// The radius of the turning-point blends (#8184): each turn of a lap
    /// sharper than it rides an arc of it ([`crate::finish::blend`]); none
    /// keeps the sharp lap.
    pub blend: Option<f64>,
}

/// The arcs of one contour lap: its lead in, the lap and its lead out.
/// With straight leads (#7779) the leads have no arcs (each is one line,
/// read from the finish lap), and `lap` is the fit from the second point
/// of the lap to its last but one: the half edges at the seam stay lines,
/// so that compensation starts and cancels square to a straight cut.
/// The lap holds the fit parts of #7776: an arc where the wall proves
/// round, and a line where it is exactly straight or not analytic.
#[derive(Clone, Debug, PartialEq)]
pub struct ContourArcs {
    pub lead_in: Vec<FitArc>,
    pub lap: Vec<FitPart>,
    pub lead_out: Vec<FitArc>,
}

/// The plan of the recipe: the finish of the level and the arcs of each lap.
#[derive(Clone, Debug, PartialEq)]
pub struct ContourPlan {
    pub finish: Finish,
    /// The arcs of each lap, in the order of the laps.
    pub arcs: Vec<ContourArcs>,
    /// The entry of the first lap, when the recipe asked one (#8183).
    pub entry: Option<crate::entry::Entry>,
    /// The readings of the blends, when the recipe asked them (#8184).
    pub blend: Option<BlendReading>,
}

/// One fit a run can take: `fit_round` for a round run, `fit_lap` for a lap.
type RunFit<T> = fn(&[(Point2, f64)]) -> Result<Verdict<T>, Refusal>;

/// One fit run of the recipe: the fit of one run of points, its verdict
/// carried, and its refusal named with its part and its lap. A free
/// function, so each call takes the carry for itself (a closure over it
/// would borrow it twice).
fn fit_run<T>(
    c: &mut Carry,
    run: &[(Point2, f64)],
    what: &str,
    k: usize,
    fit: RunFit<T>,
) -> Result<T, ContourRefusal> {
    fit(run)
        .map_err(ContourRefusal::from)
        .and_then(|v| c.take(Stage::Fit, v))
        .map_err(|e| e.of(&format!("the fit of {what} of contour lap {}", k + 1)))
}

/// The recipe of 2D Contour: pure in its inputs. Each input is checked
/// before any stage runs; then region (1) at leave 0, finish (7), and the
/// fit (8) of each lead and lap, each verdict carried; with a blend radius,
/// the blends of the laps after the finish (#8184).
pub fn contour_recipe(rc: &ContourRecipe<'_>) -> Result<Verdict<ContourPlan>, ContourRefusal> {
    if rc.engine != PlannerEngine::New {
        return Err(Refusal::new(Stage::Recipe, RECIPE_CONTOUR_OLD).fix("set CAMCRAFT_PLANNER=new to run the kernel recipe").into());
    }
    let l = rc.leads;
    let line = straight(l.lead_in.kind());
    let out = LeadOut::of(l.lead_in.kind(), l.out_radius, LEAD_OUT_SWEEP, l.lift)?;
    let input = FinishInput::new(rc.leave, rc.tol, l.lead_in, out, l.overlap)?;
    let input = if rc.direction == Direction::Conventional { input.conventional() } else { input };
    let laps = region(rc.selection, rc.side, rc.bounds, rc.plane, rc.tool, 0.0)?;
    // #7775: a loop that is part wall and part stock outline is no lap.
    if let (MaterialSide::Outside, Some(p), Some(s)) = (rc.side, laps.planar(), rc.bounds.stock())
        && let Some(at) = wall_on_stock(p.part_walls(), s)
    {
        return Err(Refusal::new(Stage::Recipe, RECIPE_CONTOUR_NARROW).at(at).fix("use a smaller tool or a larger stock").into());
    }
    let mut c = Carry::default();
    // #8495: the lap goes round two parts that the tool cannot pass between.
    if rc.side == MaterialSide::Outside
        && let Some(text) = part_gap_text(&enclosed(rc.selection)?, 2.0 * rc.tool.radius(), 0.0)
    {
        c.say(text)?;
    }
    let c_in = rc.cleared;
    let fin = c.take(Stage::Finish, finish(&laps, c_in.swept, c_in.cuts, c_in.places, &input)?)?;
    // #8184: the blends after the finish: the leads and the seams stay.
    let sharp = fin.laps.clone();
    let (fin, blended) = match rc.blend {
        Some(rho) => {
            let (f, b, j) = c.take(Stage::Finish, blend(&laps, fin, (c_in.swept, c_in.cuts), rho, rc.tol)?)?;
            // The corner rest goes to the user in the words of the old planner (`fillet_tally`).
            if b.turns > 0 {
                let n = b.turns;
                c.say(format!("turn blends: {n} of {n} walked corner(s) rounded - up to {:.4} mm of corner rest left against the sharp path, for the stock sim to measure", b.rest))?;
            }
            (f, Some((b, j)))
        }
        None => (fin, None),
    };
    // #8184: a blended lap is fitted no nearer the part walls than its sharp
    // lap (`blend_fit`): the one fit, else piece by piece between its joints.
    let joints = |k: usize| blended.as_ref().and_then(|(_, j)| j.get(k)).map_or(&[][..], Vec::as_slice);
    let walls = blend_fit::wall_edges(rc.selection);
    let lap_fit = |c: &mut Carry, run: &[(Point2, f64)], sharp: &[(Point2, f64)], at: &[usize], k: usize| {
        if at.is_empty() || walls.is_empty() { fit_run(c, run, "the lap", k, fit_lap) } else { blended_fit(c, run, sharp, at, &walls, k) }
    };
    let entry = match rc.entry {
        Some(e) => entry::plan(&mut c, rc, &fin.laps, e)?,
        None => None,
    };
    let flat = |pts: &[Point2]| pts.iter().map(|q| (*q, 0.0)).collect::<Vec<_>>();
    let mut arcs = Vec::with_capacity(fin.laps.len());
    for (k, lap) in fin.laps.iter().enumerate() {
        if line {
            let pts = lap.lap();
            let mid = pts.get(1..pts.len().saturating_sub(1)).unwrap_or_default();
            let at: Vec<usize> = joints(k).iter().filter_map(|j| j.checked_sub(1)).collect();
            let s = sharp.get(k).map_or(&[][..], |l| l.lap());
            let lap_parts = lap_fit(&mut c, &flat(mid), &flat(s.get(1..s.len().saturating_sub(1)).unwrap_or_default()), &at, k)?;
            arcs.push(ContourArcs { lead_in: Vec::new(), lap: lap_parts, lead_out: Vec::new() });
            continue;
        }
        let lead_in = fit_run(&mut c, &flat(lap.lead_in()), "the lead in", k, fit_round)?;
        let lap_parts = lap_fit(&mut c, &flat(lap.lap()), &flat(sharp.get(k).map_or(&[][..], |l| l.lap())), joints(k), k)?;
        let lead_out = fit_run(&mut c, lap.lead_out(), "the lead out", k, fit_round)?;
        arcs.push(ContourArcs { lead_in, lap: lap_parts, lead_out });
    }
    c.close(ContourPlan { finish: fin, arcs, entry, blend: blended.map(|(b, _)| b) })
}
