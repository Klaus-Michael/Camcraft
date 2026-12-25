//! Open DXF contour side choices, resolved against the operation's document (#4717).
//! Provenance: existing CamCraft sketch identity and open-run cutter-radius offset law.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::geo2d::Point2;
use crate::links::Compensation;
use crate::machining2d::{self, ContourParams, GenError, Side, SidedWall};
use crate::model;
use crate::schema::Operation;

use super::contour_sketch::{ResolvedSketchChain, resolve_plan, validate_plan};
use super::{ChainSide, OpParams, SrcRef};

pub(super) fn notes(items: &[ResolvedSketchChain], outside: usize, inside: usize, open: usize) -> Vec<String> {
    if outside + inside + open == 0 { return Vec::new() }
    let sided = items.iter().filter(|item| item.open_side.is_some()).count();
    let summary = if sided == 0 {
        format!("DXF sketch contour: {outside} outside, {inside} inside, {open} open centerline")
    } else {
        format!("DXF sketch contour: {outside} outside, {inside} inside, {} open centerline, {sided} sided open", open - sided)
    };
    vec![summary]
}

pub(super) fn side_refusal(world: &World, src: &SrcRef, params: &OpParams) -> Option<String> {
    if let Some(why) = override_refusal(world, src, params) { return Some(why) }
    whole_source_refusal(world, src, params)
}

/// #7434: the refusal of a negative wall stock on a source that reads a part.
pub(super) const NEGATIVE_WALL_ON_PART: &str = "a negative stock_to_leave (an undersize wall) is cut on drawn chains only - \
    this source reads the part's own walls, which its gouge and depth laws hold at 0 or more; set stock_to_leave to 0 or more, \
    or contour a drawn chain";

pub(super) fn whole_source_refusal(world: &World, src: &SrcRef, params: &OpParams) -> Option<String> {
    let OpParams::Contour { side, stock_to_leave, .. } = params else { return None };
    // #7434: the stock outline and drawn chains take an undersize wall.
    if *stock_to_leave < 0.0 && !matches!(src, SrcRef::Stock) && crate::sketch_model::source_profiles(world, src).is_empty() {
        return Some(NEGATIVE_WALL_ON_PART.into());
    }
    if *side != Side::Inside || matches!(src, SrcRef::Selection(_))
        || !crate::sketch_model::source_profiles(world, src).is_empty()
    { return None }
    Some(INSIDE_ON_WHOLE.into())
}

const INSIDE_ON_WHOLE: &str = "Side 'Inside' needs picked rings: this source machines the whole model section, whose \
    hole walls are already cut from inside - switch Side to Auto, or pick the wall's edges";

/// Generation's backstops for a committed file that carries what the
/// commands refuse at creation: Inside on a whole-model source (the
/// mirror-gouge law must never reach a path), and #7434's negative wall
/// stock on a source that reads a part solid.
pub(super) fn file_backstop(no_sketch: bool, side: Side, src: &SrcRef, stock_to_leave: f64, part_solid: bool) -> Result<(), GenError> {
    if no_sketch && side == Side::Inside && !matches!(src, SrcRef::Selection(_)) {
        return Err(GenError::Invalid(INSIDE_ON_WHOLE.into()));
    }
    if stock_to_leave < 0.0 && part_solid {
        return Err(GenError::Invalid(NEGATIVE_WALL_ON_PART.into()));
    }
    Ok(())
}

/// Loaded sided rows must resolve even when the source is an ordinary solid.
pub(super) fn override_refusal(world: &World, src: &SrcRef, params: &OpParams) -> Option<String> {
    super::contour_chain_rows::generation_refusal(world, src, params)
}

/// The walls of one operation. Both lists are empty when no open chain has
/// a side, so an operation without one does no wall work at all.
pub(super) struct SidedWalls {
    /// Sided open chains and closed chains: what a sided path must clear.
    all: Vec<SidedWall>,
    /// Sided open chains alone: what closed and unset paths must clear.
    open: Vec<SidedWall>,
}

// The sampler drops a point within 1e-9 mm of the one before it, and a closed
// chain's last point within 1e-7 mm of its first.
const DROPPED_POINT: f64 = 1e-7;

fn wall_of(item: &ResolvedSketchChain) -> SidedWall {
    let mut pts = item.pts.clone();
    if item.closed && let Some(first) = pts.first().copied() { pts.push(first); }
    SidedWall { label: item.label.clone(), pts, error: item.sample_error + DROPPED_POINT }
}

pub(super) fn sided_walls(items: &[ResolvedSketchChain], distance: f64) -> Result<SidedWalls, GenError> {
    let open: Vec<_> = items.iter().filter(|item| !item.closed && item.open_side.is_some()).map(wall_of).collect();
    if open.is_empty() { return Ok(SidedWalls { all: Vec::new(), open }) }
    let all: Vec<_> = items.iter().filter(|item| item.closed || item.open_side.is_some()).map(wall_of).collect();
    // Only a sided chain's own ride must be provable at `distance`. A closed
    // wall keeps its full error, so only a cut that comes near it refuses.
    // `ride` names a distance that is too small for any wall itself.
    if distance.is_finite() && distance > 0.001
        && let Some(wall) = open.iter().find(|wall| !machining2d::sided_wall_resolves(wall, distance))
    {
        return Err(GenError::Invalid(format!(
            "{}: the drawn curve is too large for the wall check - its sampled chords can be {:.4} mm off, too much for cutter radius plus wall stock of {distance:.3} mm; split the curve into shorter arcs in the drawing",
            wall.label, wall.error
        )));
    }
    Ok(SidedWalls { all, open })
}

/// Only sided open chains impose the added wall constraint on other passes.
pub(super) fn check_closed_path(
    walls: &SidedWalls, closed: Option<&ResolvedSketchChain>,
    path: &Toolpath, params: &ContourParams,
) -> Result<(), GenError> {
    if walls.open.is_empty() { return Ok(()) }
    machining2d::sided_chain_path_clear(path, &walls.open,
        params.tool_diameter * 0.5 + params.stock_to_leave,
        params.links.approach.entry_top(params.top_z))
        .map_err(|error| error.map_msg(|message| match closed {
            Some(chain) => format!("{}: {message}", chain.label),
            None => format!("closed sketch loops cut as one group: {message}"),
        }))
}

/// Preserve a centerline's moves, but do not let a mixed operation cut a
/// selected sided wall. A separate centerline operation retains the old path.
pub(super) fn check_unset_path(
    walls: &SidedWalls, item: &ResolvedSketchChain,
    path: &Toolpath, params: &ContourParams,
) -> Result<(), GenError> {
    if item.open_side.is_none() {
        check_closed_path(walls, Some(item), path, params).map_err(|error| error.map_msg(|message|
            format!("{message}; cut the unset chain in its own operation")))?;
    }
    Ok(())
}

pub(super) fn label_sided(item: &ResolvedSketchChain, error: GenError) -> GenError {
    if item.open_side.is_some() {
        error.map_msg(|message| format!("{}: {message}", item.label))
    } else { error }
}

fn ride(
    item: &ResolvedSketchChain,
    walls: &[SidedWall],
    distance: f64,
    leave: f64,
    want_wall: bool,
    check_nominal: bool,
) -> Result<(Vec<Point2>, Option<Vec<Point2>>), GenError> {
    let Some(side) = item.open_side else { return Ok((item.pts.clone(), None)) };
    let left = match side {
        ChainSide::Left => true,
        ChainSide::Right => false,
        ChainSide::Inside | ChainSide::Outside => return Err(GenError::Invalid(format!(
            "{}: {} needs a closed sketch chain", item.label, side.word()
        ))),
    };
    if !distance.is_finite() || distance <= 0.001 {
        return Err(GenError::Invalid(format!("{}: cutter radius plus wall stock must exceed 0.001 mm", item.label)));
    }
    let mut source = machining2d::sided_chain_simple(&item.pts)
        .map_err(|error| error.map_msg(|message| format!("{}: {message}", item.label)))?;
    if item.authored_reversed ^ item.reverse { source.reverse(); }
    let mut run = machining2d::offset_run_side(&source, distance, left)
        .map_err(|error| GenError::Invalid(format!("{}: {error}", item.label)))?
        .ok_or_else(|| GenError::Invalid(format!(
            "{}: the {} offset of {distance:.3} mm folds or vanishes; choose a smaller tool or a gentler chain",
            item.label, side.word()
        )))?;
    // The existing offset law leaves source material on the left. The
    // existing contour planner expects climb order, with material right.
    run.reverse();
    if check_nominal {
        machining2d::sided_chain_ride_clear(&run, walls, distance)
            .map_err(|error| error.map_msg(|message| format!("{}: {message}", item.label)))?;
    }
    let wall = want_wall
        .then(|| machining2d::open_wall_at_leave(&source, leave, left)
            .map_err(|error| error.map_msg(|message| format!("{}: {message}", item.label))))
        .transpose()?;
    Ok((run, wall))
}

/// #5606: does the drawn direction, after the per-chain Reverse, run the
/// canonical samples in their stored order?
pub(super) fn drawn_forward(item: &ResolvedSketchChain) -> bool {
    !(item.authored_reversed ^ item.reverse)
}

pub(super) fn generate(
    item: &ResolvedSketchChain, params: &ContourParams, climb: bool,
    avoid: Option<&crate::verify::AvoidSpec>, walls: &SidedWalls,
) -> Result<Toolpath, GenError> {
    let mut cp = params.clone();
    cp.side = Side::Auto;
    // #5606: a sided ride is in climb order already. An unset (centerline)
    // chain has no material side for climb to name: it rides its drawn
    // direction, which the per-chain Reverse flips. The walk takes the
    // canonical samples in order when this flag is set, reversed otherwise.
    cp.climb = if item.open_side.is_some() { climb } else { drawn_forward(item) };
    if item.open_side.is_some() {
        if cp.tab_count > 0 {
            return Err(GenError::Invalid(format!("{}: tabs are not supported on a sided open sketch chain; clear the tabs", item.label)));
        }
        if !cp.picks.start.is_empty() {
            return Err(GenError::Invalid(format!("{}: the offset open sketch chain has no proved source start-point mapping; clear the start point", item.label)));
        }
        if !cp.picks.exit.is_empty() {
            return Err(GenError::Invalid(format!("{}: a sided open sketch chain leaves at its endpoint; clear the picked exit point", item.label)));
        }
    }
    let distance = cp.tool_diameter * 0.5 + cp.stock_to_leave;
    let check_nominal = avoid.is_none_or(|spec| spec.is_empty());
    let want_wall = item.open_side.is_some() && cp.links.approach.compensation == Compensation::Control;
    let (run, wall) = ride(item, &walls.all, distance, cp.stock_to_leave, want_wall, check_nominal)?;
    let path = match (item.open_side.is_some(), avoid) {
        (true, Some(spec)) => machining2d::contour_along_sided_chain_avoid(&run, wall.as_deref(), &cp, spec),
        (true, None) => machining2d::contour_along_sided_chain(&run, wall.as_deref(), &cp),
        (false, Some(spec)) => machining2d::contour_along_chain_avoid(&run, &cp, spec),
        (false, None) => machining2d::contour_along_chain(&run, &cp),
    };
    let path = path.map_err(|error| if item.open_side.is_none() {
        error.map_msg(|message| message.replace("the endpoint chosen by climb",
            "its drawn start (its drawn end when reversed)"))
    } else { error });
    let mut path = path.map_err(|error| {
        // Keep the existing empty-room reason recognizable until the caller
        // decides whether this chain is skipped or the whole job is refused.
        if item.open_side.is_some() && !super::contour_sketch::is_avoid_empty_room(&error, avoid) {
            error.map_msg(|message| format!("{}: {message}", item.label))
        } else { error }
    })?;
    if item.open_side.is_none() {
        path.notes.push(format!("{}: open centerline cut {}", item.label,
            if item.reverse { "against its drawn direction (reversed)" } else { "in its drawn direction" }));
    }
    if let Some(side) = item.open_side {
        machining2d::sided_chain_path_clear(&path, &walls.all, distance, cp.links.approach.entry_top(cp.top_z))
            .map_err(|error| error.map_msg(|message| format!("{}: {message}", item.label)))?;
        path.notes.push(format!("{}: {} of the authored chain after reversal, offset {:.3} mm (cutter radius plus wall stock)",
            item.label, side.word(), cp.tool_diameter * 0.5 + cp.stock_to_leave));
    }
    Ok(path)
}

pub(super) fn preview(world: &World, op: &Operation) -> Result<Vec<Vec<Point2>>, GenError> {
    let plan = resolve_plan(world, &op.src, &op.params)?;
    // Legacy centerline previews remain visible even when generation refuses
    // compensation or another operation setting on this already selected run.
    if !plan.items.iter().any(|item| item.open_side.is_some()) { return Ok(plan.open_chains()) }
    let comp = op.params.links().is_some_and(|links| links.approach.compensation.in_control());
    validate_plan(&plan, comp, "Control/Wear")?;
    let OpParams::Contour { stock_to_leave, .. } = &op.params else {
        return Err(GenError::Invalid("not a 2D Contour operation".into()));
    };
    let tool = model::find_by_name(world, &op.tool).and_then(|entity| model::tool_of(world, &entity))
        .ok_or_else(|| GenError::Invalid(format!("no tool named '{}'", op.tool)))?;
    let distance = tool.diameter * 0.5 + stock_to_leave;
    let walls = sided_walls(&plan.items, distance)?;
    // Preview is the nominal ride, not the clipped cut. Resolve the same
    // protected items as generation; surviving cutting moves are checked there.
    let check_nominal = if op.area.do_not_touch.is_default() { true } else {
        super::avoid::collect_items(world, op.setup.as_deref(), &op.area.do_not_touch, None)?.is_empty()
    };
    plan.items.iter().filter(|item| !item.closed)
        .map(|item| ride(item, &walls.all, distance, *stock_to_leave, false, check_nominal).map(|(run, _)| run)).collect()
}
