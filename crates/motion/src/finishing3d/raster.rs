//! Split from `finishing3d.rs` by M5.0.1; structure only.

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::ladder::levels;
use super::params::{
    Finish3DParams, FinishPattern, dirs, march_chord_budget, refinement_floor, scallop_stepdown, validate,
};
use super::raster_guard::note_waterlines_off;
use super::grid::SupSet;
use super::support::{build_sups, plunge_support};
use super::march::{emit_runs, march_curve};
use super::raster_bridge::bridge_line;
use super::raster_window::Line;
use super::rim::rim_rows;
use super::rings::emit_rings_with_trim;
use super::raster_seam::{order, Pass, RasterEnds, RasterSeam};
use super::finish_seam::parallel_direction;
use super::boundary_pass::{self, held_runs, Frame, MarchCtx};
/// One Z-following raster pass: lines along the unit vector `(ux, uy)`
/// across the shallow facets' padded bounds, stepped by the cos-law
/// (or an explicit `stepover`), each walked by `march_curve`'s laws
/// and delivered by `emit_runs`' choreography. Serpentine within
/// the pass: every piece of an odd line runs back, so the next
/// line starts where this one's travel ended.
/// Returns whether it emitted anything.
pub(super) fn raster_pass(
    b: &mut PathBuilder,
    p: &Finish3DParams,
    r: f64,
    sups: &SupSet,
    ux: f64,
    uy: f64,
    continuing: bool,
) -> Result<bool, GenError> {
    raster_pass_spaced(b, p, r, sups, (ux, uy), continuing, p.tolerance)
}

/// [`raster_pass`] with the line SPACING authored by `spacing_tol`
/// (the scallop the pass may leave) while every gouge-side law - the
/// march's deviation, its chord budget, its first sample step - keeps
/// `p.tolerance`. The multi-pass swarf's coarse rungs relax only the
/// former (M13.8): a coarse scallop is a promise to the next rung, a
/// coarse chord is a bite into the part no later rung can give back.
pub(super) fn raster_pass_spaced(
    b: &mut PathBuilder,
    p: &Finish3DParams,
    r: f64,
    sups: &SupSet,
    (ux, uy): (f64, f64),
    continuing: bool,
    spacing_tol: f64,
) -> Result<bool, GenError> {
    let seam = RasterSeam::default();
    raster_pass_seamed(b, p, r, sups, (ux, uy), continuing, spacing_tol, &seam, None, None).map(|e| e.is_some())
}

/// [`raster_pass_spaced`] with the user's start and exit points (#3330,
/// `raster_seam::order`): the passes ordered for the picks before they
/// are linked. `None` when nothing was emitted, else the ordered ends.
#[allow(clippy::too_many_arguments)] // the pass's flat inputs plus the seam and the area
pub(super) fn raster_pass_seamed(
    b: &mut PathBuilder,
    p: &Finish3DParams,
    r: f64,
    sups: &SupSet,
    (ux, uy): (f64, f64),
    continuing: bool,
    spacing_tol: f64,
    seam: &RasterSeam,
    boundary: Option<&boundary_pass::Ask>,
    area: Option<&Region>,
) -> Result<Option<RasterEnds>, GenError> {
    let Some(frame) = Frame::of(sups, (ux, uy)) else {
        return Ok(None); // all-steep model: the rings alone carry it
    };
    let ((umin, umax), (vmin, vmax), mz_min) = (frame.u, frame.v, frame.mz_min);
    // #6371: one source for the line spacing - the page note reads it too.
    let (_, step) = super::validate::line_spacing(p.stepover, r, spacing_tol, mz_min);
    const MAX_LINES: f64 = 8192.0;
    // Spelled through a binding so the NaN case reads what it is:
    // `step > 0.0` is false when step is not a number at all, and a
    // numberless spacing is refusal, never a silent skip.
    let step_positive = step > 0.0;
    if !step_positive || (vmax > vmin && step < (vmax - vmin) / MAX_LINES) {
        return Err(GenError::Invalid(format!(
            "raster needs {}+ lines at stepover {:.4} (cap {}): widen the stepover or the tolerance",
            ((vmax - vmin) / step.max(1e-12)) as i64,
            step,
            MAX_LINES as i64,
        )));
    }
    let delta0 = scallop_stepdown(r, p.tolerance).max(1e-6);
    // Capped at half of the simulator's DEV_TOL, as for every march; a coarser
    // chord the user asked for still rides the ring arcs and the verdict.
    let eps_chord = march_chord_budget(p);
    let at = |t: f64, v: f64| frame.at(t, v);
    // Ground a vertical plunge can actually REACH: a tangent center
    // under a canopy is not a floor the tool may promise (support's
    // column law), and a refusal this pass makes is a note, never a
    // quiet vanishing.
    let trimmed = std::cell::Cell::new(0usize);
    let sup = |q: Point2| {
        let (c, cut) = plunge_support(q.x, q.y, r, p.bottom_z, p.clearance_z + r, sups);
        if cut {
            trimmed.set(trimmed.get() + 1);
        }
        c
    };

    let n_lines = ((vmax - vmin) / step).floor() as i64 + 1;
    let line = |v: f64| {
        march_curve(
            umin,
            umax,
            &|t: f64| at(t, v),
            &|a, c| (c - a).abs(),
            &|_| 1.0,
            &sup,
            delta0,
            p.tolerance,
            eps_chord,
            refinement_floor(delta0, p.min_step),
        )
    };
    // (offset, pieces, runs back) per line; serpentine parity is the
    // grid index's, so a rim row (#46, `rim`) takes its empty
    // neighbour's parity and every grid line keeps its own.
    // #7666: a path clipped to `area` needs only the lines that can reach it (`raster_window`).
    let window = area.and_then(|a| super::raster_window::band(a, (ux, uy)));
    let lines: Vec<Line> = match window {
        Some(band) => {
            let grid = super::raster_window::Grid { vmin, vmax, step, n: n_lines, tol: spacing_tol };
            super::raster_window::lines_within(&grid, band, &line, &trimmed)?
        }
        None => {
            crate::progress::expect(usize::try_from(n_lines.max(1)).unwrap_or(1)); // #4444: one progress step per line
            let mut lines: Vec<Line> = (0..n_lines.max(1))
                .map(|j| {
                    let v = vmin + step * j.min(n_lines - 1) as f64;
                    crate::cancel::check().map(|()| (v, line(v), j % 2 == 1)) // #3035: a cancel point before each line's march
                })
                .collect::<Result<_, GenError>>()?;
            let vs: Vec<f64> = lines.iter().map(|l| l.0).collect();
            let filled: Vec<bool> = lines.iter().map(|l| !l.1.is_empty()).collect();
            // The probes are questions, not cuts: their trimmed samples are
            // not this pass's notes (the chosen row re-marches and counts).
            let seen = trimmed.get();
            let (low, high) = rim_rows(&vs, &filled, vmax, step, spacing_tol, &mut |v| !line(v).is_empty());
            trimmed.set(seen);
            if let Some(v) = high {
                let jl = filled.iter().rposition(|f| *f).unwrap_or(0);
                lines.insert(jl + 1, (v, line(v), (jl + 1) % 2 == 1));
            }
            if let Some(v) = low {
                let jf = filled.iter().position(|f| *f).unwrap_or(0);
                lines.insert(jf, (v, line(v), jf % 2 == 0));
            }
            lines
        }
    };
    let mut passes: Vec<Pass> = Vec::with_capacity(lines.len());
    for (_, pieces, back) in lines {
        // #2431: a hole the ball cannot enter is crossed, not hopped.
        let mut pieces = bridge_line(pieces, r, p.tolerance, eps_chord, sups);
        if back {
            // The line runs back WHOLE: the pieces too. Reversing
            // only each piece's points made the chain run one piece
            // backwards and then hop back across the whole field to
            // the next piece's far end - every break a backwards
            // long traverse instead of a crossing of the gap. Under
            // the plain jump that mis-pairing hid inside a high
            // rapid; a gap link authors the same line at the cut,
            // where it shows. Pieces in order and points in order
            // is what makes the serpentine cross each gap once,
            // between the facing edges.
            pieces.reverse();
            for pc in pieces.iter_mut() {
                pc.reverse();
            }
        }
        passes.push(pieces);
    }
    let ends = order(seam, &mut passes, r, p.tool_diameter)?;
    // #5591: the boundary pass, held to the edge that these lines cut.
    let ctx = MarchCtx { delta0, eps_chord, floor_mm: refinement_floor(delta0, p.min_step), r, sups, sup: &sup };
    let pass = match boundary {
        Some(ask) => held_runs(&frame, p, &ctx, &passes, step, ask)?,
        None => Vec::new(),
    };
    let runs: Vec<Vec<(Point2, f64)>> = passes.into_iter().flatten().collect();
    if trimmed.get() > 0 {
        b.note_lost(format!(
            "raster: {} ground samples refused - their plunge column from clearance crosses the solid; what hides there stands as rest, reported not cut",
            trimmed.get()
        ));
    }
    if runs.is_empty() {
        return Ok(None);
    }
    match boundary {
        None => emit_runs(b, p, r, sups, &runs, continuing),
        Some(ask) => boundary_pass::emit(b, p, r, sups, &pass, &runs, ask.feed, continuing),
    }
    Ok(ends)
}

/// Return the input diagnostic for an angle outside one turn.
#[must_use]
pub fn parallel_angle_refusal(direction_angle: f64) -> Option<&'static str> {
    (!(0.0..360.0).contains(&direction_angle))
        .then_some("Parallel direction angle must be at least 0 and less than 360 degrees")
}

/// The raster strategies (Parallel, ParallelMulti, Scallop): the
/// shallow terrain cut Z-following in each direction the pattern
/// asks for - once (Parallel), across the axes (ParallelMulti), or
/// across the diagonals (Scallop); then the waterline rings run the
/// steep flanks at the same scallop ladder - the auto-split, in one
/// toolpath, with the two strategies meeting at the shared 45°
/// jurisdiction line.
pub fn parallel(facets: &[Triangle], p: &Finish3DParams) -> Result<Toolpath, GenError> {
    parallel_with_angle(facets, p, 0.0)
}

/// Generate a raster with the Parallel pass directed counterclockwise from
/// +X in the supplied facets' XY frame. The angle is in degrees, in [0, 360).
/// The crossing patterns and the waterline rings keep their own directions.
pub fn parallel_with_angle(
    facets: &[Triangle],
    p: &Finish3DParams,
    direction_angle: f64,
) -> Result<Toolpath, GenError> {
    parallel_within(facets, p, direction_angle, None)
}

/// [`parallel_with_angle`] for a path that the caller clips to `area`, the
/// tool-centre area (#7666): each pass marches only the lines that can
/// reach it (`raster_window`), so every move that the clip keeps is the
/// whole raster's move. `None` marches the whole raster.
pub fn parallel_within(
    facets: &[Triangle],
    p: &Finish3DParams,
    direction_angle: f64,
    area: Option<&Region>,
) -> Result<Toolpath, GenError> {
    if let Some(why) = parallel_angle_refusal(direction_angle) {
        return Err(GenError::Invalid(why.into()));
    }
    validate(p, facets)?;
    let r = p.tool_diameter * 0.5;
    let sups = build_sups(facets, r);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    // The crossing pair's directions. Scallop's are ±45 degrees:
    // the axes are already taken by ParallelMulti, and on prismatic
    // terrain the diagonals are the only directions no single-axis
    // raster ever crosses head-on.
    let d = std::f64::consts::FRAC_1_SQRT_2;
    let crossed = matches!(p.pattern, FinishPattern::ParallelMulti | FinishPattern::Scallop);
    let (ax, ay, bx, by) = match p.pattern {
        FinishPattern::Scallop => (d, d, d, -d),
        FinishPattern::ParallelMulti => (1.0, 0.0, 0.0, 1.0),
        FinishPattern::Parallel => {
            let (ux, uy) = parallel_direction(direction_angle);
            (ux, uy, 0.0, 0.0)
        }
        _ => (1.0, 0.0, 0.0, 0.0),
    };
    let seam = RasterSeam::default();
    let pass = |b: &mut PathBuilder, dir: (f64, f64), continuing: bool| {
        raster_pass_seamed(b, p, r, &sups, dir, continuing, p.tolerance, &seam, None, area).map(|e| e.is_some())
    };
    let mut emitted = pass(&mut b, (ax, ay), false)?;
    if crossed {
        // #1015: the crossing pass refuses with the first one built.
        emitted |= pass(&mut b, (bx, by), emitted).map_err(|e| e.with_ghost_moves(b.moves()))?;
    }
    // Then the rings, from wherever the raster left the tool: the
    // Some(clearance) marker makes the first ring's level-change
    // choreography climb up before anything else.
    rings_and_tail(b, p, r, facets, emitted)
}

/// The blend strategy (M2.5 D): Parallel's raster, then the ring
/// ladder with the border moved DOWN to the band line - every level
/// walks its loops, but a run survives when the tangency reaches
/// past 30 degrees instead of past 45. The 30-45° transition is
/// therefore ridden twice, once from each direction: the cusp
/// promises of the two families differ by less than the tolerance
/// itself there (`4/3` of the ring's own law at the band's flat
/// edge, per `BLEND_MZ`'s note), so the double cut is a shave, not
/// a waste - it removes the staircase the hard 45° border leaves
/// where the raster's last line and the ladder's first ring fail to
/// meet. Flat ground answers with lines only; the ladder never
/// rides a loop that touches nothing past the band.
pub fn blend(facets: &[Triangle], p: &Finish3DParams) -> Result<Toolpath, GenError> {
    validate(p, facets)?;
    if !p.waterlines {
        return Err(GenError::Invalid(
            "Blend 3D finish needs the waterline ring pass across the 30-45 deg band - enable waterlines or pick Parallel".into(),
        ));
    }
    let r = p.tool_diameter * 0.5;
    let sups = build_sups(facets, r);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    let emitted = raster_pass(&mut b, p, r, &sups, 1.0, 0.0, false)?;
    rings_and_tail(b, p, r, facets, emitted)
}

/// The shared close of every raster-family strategy: the steep
/// flanks ride the waterline rings from wherever the shallow pass
/// left the tool, then the clearance exit, the emptiness refusal
/// and the finiteness gate. `parallel`, `radial` and `spiral` all
/// end here, so no strategy can drift from the ladder.
pub(super) fn rings_and_tail(
    b: PathBuilder,
    p: &Finish3DParams,
    r: f64,
    facets: &[Triangle],
    emitted: bool,
) -> Result<Toolpath, GenError> {
    rings_and_tail_with_trim(b, p, r, facets, emitted, true)
}

pub(super) fn rings_and_tail_with_trim(
    mut b: PathBuilder,
    p: &Finish3DParams,
    r: f64,
    facets: &[Triangle],
    emitted: bool,
    trim_columns: bool,
) -> Result<Toolpath, GenError> {
    let mut emitted = emitted;
    if p.waterlines {
        // #1015: the rings refuse with the shallow pass (and any rings) built.
        let zs = levels(p, r, facets).map_err(|e| e.with_ghost_moves(b.moves()))?;
        let ds = dirs(r, p.tolerance);
        let mut last = Some(p.clearance_z);
        emitted |= emit_rings_with_trim(&mut b, p, facets, &zs, &ds, &mut last, trim_columns)
            .map_err(|e| e.with_ghost_moves(b.moves()))?;
    } else if p.top_z < p.bottom_z {
        return Err(
            GenError::Invalid("waterline bottom is above its top".into())
                .with_ghost_moves(b.moves()),
        );
    }
    if !emitted {
        let msg = if p.waterlines {
            "no surface reaches within one ball radius of the requested depths"
        } else {
            "no shallow surface inside the requested depths, and the waterline ring pass is off - enable waterlines to cut steep flanks"
        };
        return Err(GenError::Empty(msg.into()));
    }
    if !p.waterlines {
        note_waterlines_off(&mut b, p, r, facets);
    }
    let cur = b.at();
    b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);
    let path = b.finish();
    if !path.all_finite() {
        return Err(GenError::Invalid("path left the finite horizon".into()));
    }
    Ok(path)
}
