//! 2D Pocket on the path kernel (#7786): the level ladder, `pocket_recipe`
//! for each level, the plan of each level as kernel steps and the steps as
//! moves (`kernel_emit`). Each feature that the planner does not honour is
//! refused by name; the old planner is never called. Provenance: our own
//! design record `docs/decisions/7786-v2-pocket.md`; offset rings after
//! Held, On the Computational Geometry of Pocket Machining (1991).

use camcraft_pathkernel::entry::{ArcChoice, Area, EntryChoice, EntryKind, EntryStage, Heights, MaterialChoice};
use camcraft_pathkernel::finish::{LeadIn, LeadKind};
use camcraft_pathkernel::fit::FIT_TOL;
use camcraft_pathkernel::guide::{Curve, Family};
use camcraft_pathkernel::link::{Hop, Level, LinkPolicy, LinkProof, LinkStage, LinkTally};
use camcraft_pathkernel::plan::{Cut, Plan, Step};
use camcraft_pathkernel::recipe_pocket::{Fill, PocketKind, PocketPlan, PocketRecipe, pocket_recipe};
use camcraft_pathkernel::recipe_spiral::SpiralLeads;
use camcraft_pathkernel::{Bounds, KernelRegion, Loop, MaterialSide, PlannerEngine, ToolShape, Verdict, WorkPlane, region};

use super::arcs::ARC_FIT_TOL;
use super::corner_relief::CornerRelief;
use super::equal_steps::cut_levels_for;
use super::face::GenError;
use super::kernel_region::selection_of_area;
use super::pocket::PocketParams;
use super::pocket_strategy::PocketStrategy;
use super::v2_links::supported_approach;
use super::v2_shared::{Solid, exit_at, finish_steps, flat, named, refused};
use crate::cl::Toolpath;
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};
use crate::kernel_emit::{EmitFeeds, EmitHeights, LevelPlan, emit_levels};

/// The text that leads each refusal that names a feature.
pub const V2_POCKET: &str = "V2 pocket";
/// The radial stock (mm) that the rings leave and the finish lap removes.
pub const V2_FINISH_ALLOWANCE: f64 = 0.2;
/// The tolerance (mm) of the rings, the load reading and the finish.
const PLAN_TOLERANCE: f64 = 0.001;
/// The height (mm) above Top of Part where the helix starts.
const HELIX_AIR: f64 = 0.5;

/// Refuses each parameter that the V2 path planner does not honour. Each
/// field is named, so a new field does not compile until its author decides.
fn supported(p: &PocketParams, corner_relief: &CornerRelief) -> Result<(), GenError> {
    let PocketParams {
        tool_diameter: _,
        stepover: _,
        // #7793: planned on the walls moved in by it (`pocket_v2`);
        // `validate` refuses a negative one.
        stock_to_leave: _,
        clearance_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb,
        strategy: _,
        // The hop plane of the retract link (`links::relink`).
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
        return Err(refuse("does not plan a helix pitch yet: set it to 0 and use the ramp angle"));
    }
    supported_approach(links).map_err(refuse)?;
    links::supported(links).map_err(refuse)
}

/// True when no setting of `p` alone is refused: the checks of [`supported`]
/// and the strategies with no recipe. The heights and the tool do not count.
#[must_use]
pub fn pocket_v2_settings(p: &PocketParams, corner_relief: &CornerRelief) -> bool {
    !matches!(p.strategy, PocketStrategy::Zigzag | PocketStrategy::Adaptive) && supported(p, corner_relief).is_ok()
}

fn refuse(what: &str) -> GenError {
    refused(V2_POCKET, what)
}

fn geometry<T, E: std::fmt::Display>(r: Result<T, E>) -> Result<T, GenError> {
    named(V2_POCKET, r)
}

/// The rings recipe of the strategy, or the refusal of the rows.
fn kind_of(p: &PocketParams, walls: &Region) -> Result<PocketKind, GenError> {
    let rows = || refuse("does not plan Zigzag rows yet: they have no finish lap");
    match p.strategy {
        PocketStrategy::Waterline => Ok(PocketKind::Waterline),
        PocketStrategy::OffsetRings => Ok(PocketKind::OffsetRings),
        PocketStrategy::Zigzag => Err(rows()),
        PocketStrategy::Adaptive => Err(refuse("does not plan the Adaptive strategy")),
        PocketStrategy::Auto => {
            let outer = walls.loops().iter().max_by(|a, b| a.area().abs().total_cmp(&b.area().abs())).map(|l| l.points()).unwrap_or(&[]);
            match p.strategy.resolve(outer, p.stepover, p.tool_diameter, ARC_FIT_TOL) {
                PocketStrategy::Waterline | PocketStrategy::OffsetRings => Ok(PocketKind::Waterline),
                _ => Err(refuse("does not plan Zigzag rows yet, and Auto picks Zigzag for this outline: they have no finish lap")),
            }
        }
    }
}

/// The recipe's output and notes, or its refusal by name. An incomplete
/// plan is refused: no pocket is cut in part.
fn done(v: Verdict<PocketPlan>) -> Result<(PocketPlan, Vec<String>), GenError> {
    match v {
        Verdict::Done { out, fallbacks, notes } if fallbacks.is_empty() => Ok((out, notes.iter().map(|n| n.text().to_string()).collect())),
        Verdict::Done { .. } | Verdict::Incomplete { .. } => Err(refuse("could plan only part of the pocket, or only by a fallback")),
        Verdict::Refused(r) => Err(refuse(&format!("is refused: {r}"))),
    }
}

/// `pts` of a closed ring, started at the point nearest to `from`: the same
/// cut, entered where the link to it is shortest.
fn started_at(pts: &[Point2], from: Point2) -> Vec<Point2> {
    let far = |q: &Point2| (q.x - from.x).hypot(q.y - from.y);
    let first = (0..pts.len()).min_by(|&a, &b| far(&pts[a]).total_cmp(&far(&pts[b]))).unwrap_or(0);
    pts[first..].iter().chain(&pts[..first]).copied().collect()
}

/// The steps of one level: the helix, each ring from the inside out joined
/// by a stay-down link that the link stage proves, then each finish lap from
/// a plunge in the area that the rings cleared.
fn steps(plan: &PocketPlan, clearing: &KernelRegion, heights: Heights, choice: &EntryChoice, tool: ToolShape) -> Result<Plan, GenError> {
    let (Fill::Rings(rings), Some(finish)) = (&plan.fill, &plan.finish) else {
        return Err(refuse("has no finish lap for this pocket"));
    };
    let exit = || geometry(exit_at(V2_POCKET, heights));
    // The cut that stands for the end of the entry: its flat circle, which
    // ends where the helix meets it.
    let Some(circle) = plan.entry.arcs().last() else {
        return Err(refuse("needs a helix entry"));
    };
    let (mut at, _) = circle.point(1.0);
    let (centre, radius) = (circle.centre(), circle.radius());
    let around = (0..64)
        .map(|i| {
            let a = (at.y - centre.y).atan2(at.x - centre.x) + std::f64::consts::TAU * f64::from(i) / 64.0;
            Point2::new(centre.x + radius * a.cos(), centre.y + radius * a.sin())
        })
        .collect::<Vec<_>>();
    let closed = |pts: &[Point2], level: u32| -> Result<Cut, GenError> {
        geometry(Cut::new(geometry(Curve::new(flat(V2_POCKET, pts)?, None, true, level, Family::Ring))?, None))
    };
    let mut cuts = vec![closed(&around, 0)?];
    for ring in rings.rings() {
        let pts = started_at(ring.pts(), at);
        cuts.push(closed(&pts, ring.level())?);
        at = pts.first().copied().unwrap_or(at);
    }
    // A link follows a cut (the step law): the flat circle, one more time in
    // the bore that the helix made, stands before the link to the first ring.
    let mut steps = vec![Step::Entry(plan.entry.clone()), Step::Cut(cuts[0].clone())];
    let (mut tally, mut stays) = (LinkTally::default(), Vec::<Vec<Point2>>::new());
    for i in 1..cuts.len() {
        let level = Level::new(&cuts[..i], &cuts[i..]).with_links(&stays);
        let hop = LinkStage.link(&cuts[i - 1], &cuts[i], clearing, level, LinkPolicy::StayWhereProved, &mut tally);
        match &hop {
            Hop::Stay(path) => stays.push(path.points()),
            Hop::Lift(why) => return Err(refuse(&format!("does not plan a lift between two rings yet ({})", why.get()))),
        }
        steps.push(Step::Link(hop));
        steps.push(Step::Cut(cuts[i].clone()));
    }
    steps.push(Step::Exit(exit()?));
    let outlines = rings.rings().iter().filter(|r| r.level() == 0).map(|r| geometry(Loop::new(r.pts().to_vec()))).collect::<Result<Vec<_>, _>>()?;
    let cleared = geometry(Area::new(geometry(Region::new(outlines))?))?;
    finish_steps(V2_POCKET, &mut steps, finish, &plan.arcs, &cleared, heights, choice, tool)?;
    geometry(Plan::new(steps))
}

/// The V2 path of a 2D Pocket of `walls`: each pocket outline is a piece
/// with its own entry (#7791). The top of the stock must not stand above Top
/// of Part: the caller checks it.
pub fn pocket_v2(p: &PocketParams, walls: &Region, corner_relief: &CornerRelief) -> Result<Toolpath, GenError> {
    p.validate()?;
    supported(p, corner_relief)?;
    let mut paths = Vec::new();
    for piece in pieces::of(walls)? {
        paths.push(if piece.loops().len() > 1 { with_islands(p, &piece)? } else { one_pocket(p, &piece)? });
    }
    pieces::joined(paths, p.clearance_z)
}

/// The path of one outline with islands (`islands`), on the walls moved in by
/// the stock to leave. The move may close no passage: neither an island nor a
/// part of the pocket is lost without a word.
fn with_islands(p: &PocketParams, walls: &Region) -> Result<Toolpath, GenError> {
    kind_of(p, walls)?;
    if p.stock_to_leave <= 0.0 {
        return islands::pocket(p, walls);
    }
    let left = geometry(walls.offset(-p.stock_to_leave))?;
    let outer = left.loops().iter().filter(|l| l.area() > 0.0).count();
    if outer != 1 || left.loops().len() != walls.loops().len() {
        return Err(refuse("does not plan a pocket where the stock to leave closes a passage between an island and a wall: lower the stock to leave"));
    }
    islands::pocket(p, &left)
}

/// The path of one outline with no island: for each level a helix, the
/// offset rings from the inside out and the finish laps; between levels the
/// tool goes to the clearance plane.
fn one_pocket(p: &PocketParams, walls: &Region) -> Result<Toolpath, GenError> {
    one_outline(walls)?;
    // #7793: the stock to leave is planned on the walls moved in by it; the
    // recipe keeps the tool disc off those walls. The guards read the walls
    // before and after the move: the move can drop a pocket or join an
    // island to the wall, and neither is planned without a word.
    let left;
    let walls = if p.stock_to_leave > 0.0 {
        left = geometry(walls.offset(-p.stock_to_leave))?;
        if left.loops().is_empty() {
            return Err(refuse("leaves no room to cut: the stock to leave fills the pocket"));
        }
        if one_outline(&left).is_err() {
            return Err(refuse("does not plan a pocket that the stock to leave splits: lower the stock to leave"));
        }
        &left
    } else {
        walls
    };
    let kind = kind_of(p, walls)?;
    let r = p.tool_diameter * 0.5;
    let selection = geometry(selection_of_area(walls))?;
    let tool = geometry(ToolShape::disc(r, 0.0, false, p.top_z - p.bottom_z + r))?;
    let bounds = geometry(Bounds::new(None, Region::empty(), p.top_z, p.bottom_z))?;
    let material = geometry(MaterialChoice::new(p.links.ramp_angle, Some(p.helix_radius)))?;
    let choice = geometry(EntryChoice::new(EntryKind::Helix, 0.0, vec![]))?.with_material(material);
    let lead = geometry(LeadIn::new(LeadKind::Arc, r, std::f64::consts::FRAC_PI_2))?;
    let air = HELIX_AIR.min(p.clearance_z - p.top_z);
    let mut levels: Vec<(Plan, WorkPlane)> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for z in cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)? {
        crate::cancel::check_inner()?;
        let heights = geometry(Heights::new(p.top_z - z, air, p.clearance_z - z))?;
        let plane = geometry(WorkPlane::setup_xy(z))?;
        let recipe = PocketRecipe {
            engine: PlannerEngine::New,
            kind,
            selection: &selection,
            bounds: &bounds,
            plane,
            tool,
            leave: V2_FINISH_ALLOWANCE,
            step: p.tiling_step(),
            start: 0.0,
            tol: PLAN_TOLERANCE,
            entry: &choice,
            entry_stage: geometry(EntryStage::new(heights, geometry(ArcChoice::new(r, 90.0))?, FIT_TOL))?,
            stock: &Solid,
            leads: SpiralLeads { lead_in: lead, out_radius: r, lift: 0.0, overlap: 0.0 },
            link: LinkPolicy::StayWhereProved,
        };
        let (plan, said) = match pocket_recipe(&recipe) {
            Ok(v) => done(v)?,
            Err(e) => return Err(refuse(&format!("is refused: at Z{z:.3}, {}", e.text()))),
        };
        notes.extend(said.into_iter().filter(|n| !notes.contains(n)).collect::<Vec<_>>());
        let clearing = geometry(region(&selection, MaterialSide::Inside, &bounds, plane, tool, V2_FINISH_ALLOWANCE))?;
        levels.push((steps(&plan, &clearing, heights, &choice, tool)?, plane));
    }
    if levels.is_empty() {
        return Err(GenError::Empty("the pocket has no level".into()));
    }
    let plans: Vec<LevelPlan<'_>> = levels.iter().map(|(plan, plane)| LevelPlan { plan, plane: *plane }).collect();
    let emit_h = geometry(EmitHeights::new(p.clearance_z, p.top_z))?;
    let feeds = geometry(EmitFeeds::new(p.feed, p.plunge_feed, p.plunge_feed))?;
    let mut path = links::relink(geometry(emit_levels(&plans, emit_h, feeds))?.path, p)?;
    path.notes.extend(notes);
    Ok(path)
}

/// Refuses walls of more than one outline, or of an island, by name.
fn one_outline(walls: &Region) -> Result<(), GenError> {
    if walls.loops().iter().filter(|l| l.area() > 0.0).count() != 1 {
        return Err(refuse("plans one pocket outline at a time: pick one pocket"));
    }
    if walls.loops().len() != 1 {
        return Err(refuse("does not plan islands yet"));
    }
    Ok(())
}

#[path = "pocket_v2_islands.rs"]
mod islands;
#[path = "pocket_v2_islands_check.rs"]
mod islands_check;
#[path = "pocket_v2_islands_line.rs"]
mod islands_line;
#[path = "pocket_v2_links.rs"]
mod links;
#[path = "pocket_v2_pieces.rs"]
mod pieces;

#[cfg(test)]
#[path = "pocket_v2_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "pocket_v2_pieces_tests.rs"]
mod pieces_tests;
#[cfg(test)]
#[path = "pocket_v2_islands_tests.rs"]
mod islands_tests;
