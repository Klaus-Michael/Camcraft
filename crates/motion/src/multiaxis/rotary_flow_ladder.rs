//! Rotary Flow's radial stepdown (#7470): the flow pattern cut once per
//! level of the ladder (`rotary_ladder`), top level first, each level
//! the finishing plan at the stock to leave held outside its own floor
//! cylinder, each pass cut only on its spans that meet the setup stock.
//! The levels join on the clearance cylinder, raised clear of the stock.
//!
//! The last level is planned first: its ball centres give the lowest
//! part radius the ladder must reach, and so the number of levels.
//! The flow pattern itself is planned once for the whole ladder and
//! handed to every level (#7573, `rotary_flow_plan`): only the hold, the
//! air split, the links and each level's proof run per level.
//!
//! #7574: the air is read station by station with the whole cutter, and
//! under a lead or a lag each level skips the moves a level above cut,
//! move for move ([`AirRead::Stations`]); [`AirRead::Cylinder`] keeps
//! #7470's read, for the pins that hold the two side by side.
//!
//! #7511: the station read is lowered by what the setup's earlier
//! operations surely removed ([`PriorCut`], `rotary_ladder_carve`),
//! which the caller hands in; with none, the program is as it was.
//!
//! Provenance: radial stepdown roughing of 4-axis rotary work from
//! general machining practice; our own composition over the kernel's
//! own laws. No vendor material consulted.

use std::cell::Cell;

use crate::cl::Toolpath;
use crate::finishing3d::scallop_stepover;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};

use super::axis::Axis;
use super::rotary_flow::{flow_core, RotaryFlowParams};
use super::rotary_flow_checks::validate_numbers_as;
use super::rotary_flow_guard::prove_path;
use super::rotary_flow_pass::boxes_of;
use super::rotary_flow_plan::PatternMemo;
use super::rotary_flow_unwrap;
use super::rotary_ladder::{check_ladder, AirSpec, Ladder};
use super::rotary_ladder_field::{Column, PriorCut, StockField, StockRead};
pub use super::rotary_ladder_run::Levels;
use super::rotary_ladder_run::{hop_of, join, run_levels, said_once, stock_of, stock_radius, Rungs};
use super::rotary_leave::{check_leave, grown, lay_down, leave_note, named};
use super::tilt::AxisControl;

const KIND: &str = "Rotary Flow";

/// How a stepdown reads the setup's stock for its air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirRead {
    /// #7470 alone: the stock as its enclosing cylinder about the axis,
    /// and under a lead or a lag no level skips the level above's cuts.
    Cylinder,
    /// #7574: the stock station by station, read by the whole swept
    /// tool, and under a lead or a lag each level skips the moves a
    /// level above cut, move for move. The kernel's own read.
    Stations,
}

/// [`super::rotary_flow_leave`] cut in radial levels of `l.stepdown`
/// from the setup `stock`'s outer radius about `ax` down to the stock
/// to leave `s` (#7470), skipping the air the stock never held, read
/// station by station (#7574, [`AirRead::Stations`]).
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the ladder
pub fn rotary_flow_ladder(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
    l: &Ladder,
) -> Result<Toolpath, GenError> {
    rotary_flow_ladder_by(chains, facets, stock, ax, p, c, s, l, AirRead::Stations)
}

/// [`rotary_flow_ladder`] with its stock read stated: the pins hold the
/// two reads side by side.
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the ladder
pub fn rotary_flow_ladder_by(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
    l: &Ladder,
    read: AirRead,
) -> Result<Toolpath, GenError> {
    let lv = rotary_flow_levels_by(chains, facets, stock, ax, p, c, s, l, read)?;
    joined(lv, facets, ax, p, c)
}

/// [`rotary_flow_ladder`] after the setup's earlier operations (#7511):
/// each level also skips the air that `prior` surely left.
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the ladder
pub fn rotary_flow_ladder_after(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
    l: &Ladder,
    prior: &[PriorCut],
) -> Result<Toolpath, GenError> {
    let lv = rotary_flow_levels_after(chains, facets, stock, ax, p, c, s, l, prior)?;
    joined(lv, facets, ax, p, c)
}

/// The levels joined on the hop cylinder into one proved program.
fn joined(lv: Levels, facets: &[Triangle], ax: &Axis, p: &RotaryFlowParams<'_>, c: &AxisControl) -> Result<Toolpath, GenError> {
    let r = validate_numbers_as(KIND, p)?;
    let hop = lv.hop;
    let (cut, notes) = said_once(lv);
    let path = join(KIND, ax, p, (c, None), r, hop, cut, notes)?;
    // The whole program, joins included, against the bare part with
    // the real ball: each level is already proved against the part
    // grown by the stock to leave inside the kernel.
    let tol = ARC_FIT_TOL.min(p.tolerance) * 0.25;
    prove_path(KIND, &path, facets, &boxes_of(facets), r, tol)?;
    Ok(path)
}

/// The levels of [`rotary_flow_ladder`], each the finishing plan at the
/// stock to leave held outside its own floor
/// ([`super::rotary_ladder::level_floors`]), proved,
/// not yet joined.
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the ladder
pub fn rotary_flow_levels(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
    l: &Ladder,
) -> Result<Levels, GenError> {
    rotary_flow_levels_by(chains, facets, stock, ax, p, c, s, l, AirRead::Stations)
}

/// [`rotary_flow_levels`] with its stock read stated. The station read
/// needs a closed stock mesh and a cutter whose lengths and radii are
/// numbers; else the ladder reads the enclosing cylinder and says so.
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the ladder
pub fn rotary_flow_levels_by(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
    l: &Ladder,
    read: AirRead,
) -> Result<Levels, GenError> {
    levels(chains, facets, stock, ax, p, c, s, l, read, &[])
}

/// [`rotary_flow_levels`] after the setup's earlier operations (#7511,
/// [`rotary_flow_ladder_after`]).
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the ladder
pub fn rotary_flow_levels_after(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
    l: &Ladder,
    prior: &[PriorCut],
) -> Result<Levels, GenError> {
    levels(chains, facets, stock, ax, p, c, s, l, AirRead::Stations, prior)
}

#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the ladder
fn levels(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
    l: &Ladder,
    read: AirRead,
    prior: &[PriorCut],
) -> Result<Levels, GenError> {
    check_leave(KIND, s)?;
    check_ladder(KIND, l)?;
    let r = validate_numbers_as(KIND, p)?;
    let stock = stock_of(KIND, stock)?;
    let stock_r = stock_radius(KIND, ax, stock)?;
    let rho_mesh = rotary_flow_unwrap::mesh_radius(ax, facets);
    let memo = PatternMemo::default();
    let hop = hop_of(stock_r, r, rho_mesh, s, p.retract.unwrap_or(p.clearance));
    let by_station = read == AirRead::Stations;
    let sr = by_station.then(|| StockField::build(ax, stock).zip(Column::of(p.tool, r))).flatten();
    let mut sr = sr.map(|(field, column)| StockRead { field, column });
    // The flute (leaned by the lead and the lag), less the level it cuts:
    // a cell is never read lower than that under the stock's own skin.
    let lean = (c.lead_deg.abs() + c.lag_deg.abs()).to_radians().min(std::f64::consts::FRAC_PI_2);
    let reach = p.tool.flute_len * crate::det_trig::sin_cos(lean).1 - l.stepdown;
    let ahead = match &mut sr {
        Some(q) => q.field.carve(prior, reach)?,
        None => 0,
    };
    let mut plan = |spec: AirSpec<'_>| level(chains, facets, stock, ax, p, c, s, hop, spec, Some(&memo));
    let mut said = None;
    if ahead > 0 {
        let count = Cell::new(0usize);
        let spec = AirSpec { read: sr.as_ref(), ..AirSpec::cylinder(stock_r, r, None, None, &count) };
        said = Some(if plan(spec)?.is_some() {
            format!("{KIND}: the stepdown skips the air that {ahead} earlier operation(s) of the setup left")
        } else {
            // Nothing is left for the finishing level: the plan is the
            // one without the earlier cuts, never an empty program.
            if let Some(q) = &mut sr {
                q.field = StockField::build(ax, stock).ok_or_else(|| GenError::Invalid(format!("{KIND}: the stock cannot be read again")))?;
            }
            format!(
                "{KIND}: the setup's earlier operations already cut all that this stepdown would - it is planned \
                 against the setup's stock, in air"
            )
        });
    }
    let leaned = by_station && (c.lead_deg != 0.0 || c.lag_deg != 0.0);
    let rungs = Rungs {
        kind: KIND, ax, stock_r, r, s, l, hop, user: (p.clearance, p.retract), reach: "the band", read: sr.as_ref(), leaned,
    };
    let mut lv = run_levels(&rungs, &mut plan)?;
    lv.plans = memo.plans();
    lv.notes.extend(said);
    if by_station && sr.is_none() {
        lv.notes.push(format!(
            "{KIND}: the stock is not a closed mesh (or the cutter's lengths are not numbers) - the stepdown \
             reads its air against the stock's enclosing cylinder"
        ));
    }
    Ok(lv)
}

/// One level: the finishing plan at the stock to leave `s` (#7409's
/// grown ball), its passes held outside the floor `spec` states and cut
/// on their stock spans, its tips laid down. `None`: no span met stock.
/// Every level of one ladder plans the same params, so one `memo` holds
/// the pattern for all of them (#7573).
#[allow(clippy::too_many_arguments)]
fn level(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: &[Triangle],
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
    hop: f64,
    spec: AirSpec<'_>,
    memo: Option<&PatternMemo>,
) -> Result<Option<Toolpath>, GenError> {
    let r = spec.r;
    let tool = grown(p.tool, s);
    let q = RotaryFlowParams {
        tool: if s == 0.0 { p.tool } else { &tool },
        stepover: Some(p.stepover.unwrap_or_else(|| scallop_stepover(r, p.tolerance))),
        clearance: p.clearance.max(hop),
        retract: Some(hop),
        ..*p
    };
    let planned = flow_core(chains, facets, Some(stock), ax, &q, c, Some(spec), (memo, s)).map_err(|e| named(KIND, s, e))?;
    let Some(mut path) = planned else { return Ok(None) };
    if s > 0.0 {
        lay_down(KIND, &mut path, s)?;
        path.notes.push(leave_note(KIND, s));
    }
    Ok(Some(path))
}

/// One level of [`rotary_flow_levels`] with no air skipped: the
/// finishing plan at `s` held outside `floor` (`None`: the plan itself),
/// linked on `hop`, every pass whole. The reference the air skip is
/// read against (#7470): each move a level drops is a move of this one.
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the level
pub fn rotary_flow_held_level(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: &[Triangle],
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
    hop: f64,
    floor: Option<f64>,
) -> Result<Toolpath, GenError> {
    check_leave(KIND, s)?;
    let r = validate_numbers_as(KIND, p)?;
    let skipped = Cell::new(0usize);
    // A stock radius no chord clears: no move is air.
    let spec = AirSpec::cylinder(f64::INFINITY, r, floor, None, &skipped);
    level(chains, facets, stock, ax, p, c, s, hop, spec, None)?
        .ok_or_else(|| GenError::Empty("Rotary Flow: the held level planned no moves".into()))
}
