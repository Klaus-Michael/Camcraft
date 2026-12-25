//! The run of a radial stepdown ladder (#7470), shared by the rotary
//! ball kinds that cut one finishing plan per level (Rotary Flow,
//! Rotary Guided #7471): the top of the ladder read from the setup's
//! stock, the level loop with its air counts and dropped levels, the
//! notes said once, and the join of the levels on the raised link
//! cylinder. A kind hands in its own plan of one level
//! ([`run_levels`]'s `plan`); nothing here reads a kind's params but
//! the shared Rotary Flow shape the emitter reads.
//!
//! Moved out of `rotary_flow_ladder`: the kind's name is a parameter,
//! and Rotary Flow passes its own. The move itself changed no
//! behaviour; `low_radius` below carries the chord-mid read of #7380.
//!
//! Provenance: radial stepdown roughing of 4-axis rotary work from
//! general machining practice; our own composition over the kernel's
//! own laws. No vendor material consulted.

use std::cell::Cell;
use std::collections::HashSet;

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};

use super::axis::Axis;
use super::retip::{along, UP};
use super::rotary_flow::RotaryFlowParams;
use super::rotary_flow_emit::Emitter;
use super::rotary_flow_unwrap;
use super::rotary_keepout::Keepout;
use super::rotary_ladder::{allowances, chord_to_axis, ladder_note, level_floors, AirSpec, Ladder};
use super::rotary_ladder_field::StockRead;
use super::rotary_ladder_trace::{matched, motions, Motion, Trace};
use super::rotary_leave::leave_note;
use super::tilt::AxisControl;

/// The levels a stepdown cut, before they are joined.
#[derive(Clone, Debug)]
pub struct Levels {
    /// Each level that met stock, top first: the radius it holds the
    /// ball's lowest point outside (`None`: the last level, the
    /// finishing plan) and its program (tips laid down, its own notes).
    pub cut: Vec<(Option<f64>, Toolpath)>,
    /// The ladder's own notes: the levels, the links, the air skipped.
    pub notes: Vec<String>,
    /// The ball-centre radius every level links and joins on.
    pub hop: f64,
    /// How many band patterns the ladder planned (#7573): one per band
    /// and planning frame, however many levels hold it.
    pub plans: usize,
}

/// The setup's stock, refused by name when it is missing or empty: the
/// ladder starts at its outer radius.
pub(super) fn stock_of<'a>(kind: &str, stock: Option<&'a [Triangle]>) -> Result<&'a [Triangle], GenError> {
    stock.filter(|f| !f.is_empty()).ok_or_else(|| {
        GenError::Invalid(format!(
            "{kind}: a stepdown needs the setup's stock - the ladder starts at the stock's outer \
             radius about the axis; define the stock, or leave the stepdown empty"
        ))
    })
}

/// The stock's outer radius about the axis: its farthest vertex.
pub(super) fn stock_radius(kind: &str, ax: &Axis, stock: &[Triangle]) -> Result<f64, GenError> {
    let all_finite = stock.iter().all(|t| t.a.is_finite() && t.b.is_finite() && t.c.is_finite());
    let rr = rotary_flow_unwrap::mesh_radius(ax, stock);
    if !(all_finite && rr.is_finite() && rr > 0.0) {
        return Err(GenError::Invalid(format!(
            "{kind}: the setup's stock has no finite radius about the axis - the stepdown cannot \
             read the top of its ladder"
        )));
    }
    Ok(rr)
}

/// The ball-centre radius the links ride: where the real ball `r`
/// clears the stock, and where the planned ball (grown by the stock to
/// leave `s`) clears the part, never lower than the user's own `user`
/// cylinder. The index chords sag one budget.
pub(super) fn hop_of(stock_r: f64, r: f64, rho_mesh: f64, s: f64, user: f64) -> f64 {
    let need = (stock_r + r).max(rho_mesh + r + s) + 2.0 * ARC_FIT_TOL;
    need.max(user)
}

/// What [`run_levels`] reads besides the kind's own plan.
pub(super) struct Rungs<'a> {
    pub kind: &'static str,
    pub ax: &'a Axis,
    pub stock_r: f64,
    /// The REAL ball's radius.
    pub r: f64,
    /// The stock to leave.
    pub s: f64,
    pub l: &'a Ladder,
    pub hop: f64,
    /// The user's clearance and retract cylinders (ball centre).
    pub user: (f64, Option<f64>),
    /// What the stock must reach, in the refusal's words ("the band").
    pub reach: &'static str,
    /// #7574: the stock read station by station with the whole tool
    /// (`None`: the enclosing cylinder alone, as #7470 read it).
    pub read: Option<&'a StockRead>,
    /// #7574: a lead or a lag leans the kind's poses, and the kind writes
    /// its cut chords to the trace: each level skips the moves a level
    /// above cut, read move for move ([`super::rotary_ladder_trace`]).
    pub leaned: bool,
}

/// The levels of one ladder: `plan` cuts one level, the kind's own
/// finishing plan at the stock to leave held as its [`AirSpec`] says
/// (`None`: no span met stock). The last level is planned first: its
/// ball centres give the lowest part radius, and so the level count.
pub(super) fn run_levels(
    g: &Rungs<'_>,
    plan: &mut dyn FnMut(AirSpec<'_>) -> Result<Option<Toolpath>, GenError>,
) -> Result<Levels, GenError> {
    let (kind, stock_r, r, s, hop) = (g.kind, g.stock_r, g.r, g.s, g.hop);
    let skipped = Cell::new(0usize);
    let spec = |floor: Option<f64>, above: Option<f64>| AirSpec { read: g.read, ..AirSpec::cylinder(stock_r, r, floor, above, &skipped) };
    let first = plan(spec(None, None))?.ok_or_else(|| {
        GenError::Invalid(format!(
            "{kind}: the stock never reaches {} - every pass at the {s:.3} mm stock to leave lies \
             outside the stock's {stock_r:.3} mm radius; there is nothing to cut",
            g.reach
        ))
    })?;
    let depth = stock_r - low_radius(g.ax, &first, r + s, r);
    let n = allowances(kind, s, depth, g.l)?.len();
    let floors = level_floors(stock_r, g.l, n);
    let mut notes = vec![ladder_note(kind, g.l, &floors, stock_r)];
    let (clearance, retract) = g.user;
    if hop > retract.unwrap_or(clearance) || hop > clearance {
        notes.push(format!(
            "{kind}: the stepdown links ride the {hop:.3} mm cylinder (ball centre), clear of the stock"
        ));
    }
    let mut cut: Vec<(Option<f64>, Toolpath)> = Vec::with_capacity(n);
    let mut swept = HashSet::new();
    for (k, &floor) in floors.iter().enumerate() {
        let above = k.checked_sub(1).and_then(|j| floors[j]);
        let name = match floor {
            Some(f) => format!("level {} of {n} (outside {f:.3} mm)", k + 1),
            None => format!("level {n} of {n} (the part at {s:.3} mm)"),
        };
        let planned = if g.leaned { retraced(plan, spec(floor, above), &skipped, &mut swept)? } else {
            skipped.set(0);
            plan(spec(floor, above))?
        };
        match planned {
            None => notes.push(format!("{kind}: {name} meets no stock - dropped")),
            Some(mut path) => {
                if floor.is_some() {
                    path.notes.retain(|t| *t != leave_note(kind, s));
                }
                notes.push(format!(
                    "{kind}: {name} skipped {} air moves (outside the stock, or the level above's own)",
                    skipped.get()
                ));
                cut.push((floor, path));
            }
        }
    }
    if cut.last().is_none_or(|(f, _)| f.is_some()) {
        // The finishing level retraced the level above everywhere: its
        // passes are that level's own (a stepdown deeper than the part).
        notes.push(format!("{kind}: the last level is wholly the level above's - nothing left to cut"));
    }
    // The caller that holds the pattern memo sets the plan count (#7573).
    Ok(Levels { cut, notes, hop, plans: 0 })
}

/// One level under a lead or a lag (#7574): planned with its cut chords
/// traced, then, where some of them are moves a level above emitted
/// bit for bit, planned again with those skipped. What the level emits
/// joins `swept`.
fn retraced(
    plan: &mut dyn FnMut(AirSpec<'_>) -> Result<Option<Toolpath>, GenError>,
    spec: AirSpec<'_>,
    skipped: &Cell<usize>,
    swept: &mut HashSet<Motion>,
) -> Result<Option<Toolpath>, GenError> {
    let trace = Trace::default();
    skipped.set(0);
    let first = plan(AirSpec { trace: Some(&trace), ..spec })?;
    let again = first.as_ref().map(|p| matched(&trace, p, swept)).filter(|m| !m.is_empty());
    let path = match again {
        None => first,
        Some(m) => {
            skipped.set(0);
            plan(AirSpec { retraced: Some(&m), ..spec })?
        }
    };
    swept.extend(path.iter().flat_map(|p| motions(p).into_iter().flatten()));
    Ok(path)
}

/// The levels' programs and the ladder's notes: every level plans the
/// same pattern, so a note the finishing level gives is said once, by
/// it; a roughing level adds only what is its own.
pub(super) fn said_once(lv: Levels) -> (Vec<Toolpath>, Vec<String>) {
    let mut notes = lv.notes;
    let mut cut = Vec::with_capacity(lv.cut.len());
    let n = lv.cut.len();
    let mut said: HashSet<String> = lv.cut.last().map(|(_, p)| p.notes.iter().cloned().collect()).unwrap_or_default();
    for (k, (_, path)) in lv.cut.into_iter().enumerate() {
        if k + 1 < n {
            for t in &path.notes {
                if said.insert(t.clone()) {
                    notes.push(format!("level {}: {t}", k + 1));
                }
            }
        } else {
            notes.extend(path.notes.iter().cloned());
        }
        cut.push(path);
    }
    (cut, notes)
}

/// The lowest part radius under the last level: the nearest approach
/// to the axis of each cut move's ball-centre chord (each tip lifted
/// `r` along its own pose, a pose held until the next one is stated),
/// less `reach`, the ball plus the allowance. A move's ends alone miss
/// the middle of a long chord: the flat-face law (#7344) crosses a flat
/// in one chord whose middle stands far nearer the axis than its ends,
/// and a ladder read from the ends plans too few levels (#7380).
fn low_radius(ax: &Axis, path: &Toolpath, reach: f64, r: f64) -> f64 {
    let (mut low, mut pose) = (f64::INFINITY, UP);
    for m in &path.moves {
        let from = along(m.from, pose, r);
        pose = m.axis.unwrap_or(pose);
        if m.kind != MoveKind::Rapid {
            low = low.min(chord_to_axis(ax, from, along(m.to, pose, r)) - reach);
        }
    }
    low
}

/// The levels in order, each joined to the next by the kernel's own
/// index on the `hop` cylinder (both ends stand on it, the exit's and
/// the opening's rapids), each index read against `keep` (#7407).
#[allow(clippy::too_many_arguments)] // the emitter's own reads, plus the kind
pub(super) fn join(
    kind: &'static str,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    (c, keep): (&AxisControl, Option<&Keepout>),
    r: f64,
    hop: f64,
    levels: Vec<Toolpath>,
    notes: Vec<String>,
) -> Result<Toolpath, GenError> {
    let mut basis = rotary_flow_unwrap::basis(ax)?;
    basis.shift = p.lateral_shift;
    let lost: Vec<String> = levels.iter().flat_map(|l| l.lost.iter().cloned()).collect();
    let mut out: Option<Toolpath> = None;
    for mut next in levels {
        let Some(path) = out.as_mut() else {
            out = Some(next);
            continue;
        };
        let (Some(end), Some(first)) = (path.moves.last().cloned(), next.moves.first().cloned()) else {
            return Err(GenError::Invalid(format!("{kind}: a stepdown level holds no move")));
        };
        let centre = |at: Point3, pose: Option<[f64; 3]>| along(at, pose.unwrap_or(UP), r);
        let (from_c, to_c) = (centre(end.to, end.axis), centre(first.to, first.axis));
        let mut emit = Emitter::new(ax, &basis, c, r, hop.max(p.clearance), p.feed, p.plunge_feed).named(kind).keeping(keep);
        emit.open_above(from_c)?;
        emit.index(from_c, to_c, hop.max(p.clearance))?;
        let mut link = emit.finish(Vec::new())?.moves;
        link.remove(0); // the opening's pose record: the tool already stands there
        if let Some(m) = link.first_mut() {
            m.from = end.to;
        }
        if let Some(m) = link.last_mut() {
            m.to = first.from;
        } else if let Some(m) = next.moves.first_mut() {
            m.from = end.to; // no index: the level opens where the last one left
        }
        path.moves.extend(link);
        path.moves.extend(next.moves);
    }
    let mut path = out.ok_or_else(|| GenError::Empty(format!("{kind}: the stepdown cut no level")))?;
    path.notes = notes;
    path.take_lost(lost); // #7072: the mark of each level, not only the first
    Ok(path)
}
