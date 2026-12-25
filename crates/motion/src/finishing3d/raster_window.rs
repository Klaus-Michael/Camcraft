//! #7666 step 2: the raster of a 3D Finish limited to an area marches only the lines that can reach the area.
//!
//! The caller clips the finished path to the tool-centre area (`finish_clip` in the app). The lines stay the whole
//! pass's lines - the same frame, step, offsets and serpentine parity, each one marched whole - but only these are
//! marched: every grid line whose offset `v` lies within the area's `v` extent (the band), and outward from the band
//! on each side every line up to and including the first one that finds ground. With them the rim rows (#46) where
//! the whole pass would lay one inside that span.
//!
//! Why the moves that the clip keeps are the same moves: a line's march, its bridges and its reversal read only its
//! own offset and the whole model's supports, so a marched line is the whole pass's line. The moves into a run read
//! only where the run before it ended. The lines from the first line with ground below the band to the first one
//! above it are the whole pass's lines in the same order, so every run there, and every link into a run there but
//! the first, is the whole pass's run and link. What the window leaves out, and the link into its first run, lies at
//! or below the offset of that first line, or at or above the offset of its last line: outside the band, where the
//! clip keeps no piece of a cut and no rapid (the clip keeps a rapid only where it continues a kept piece). Where a
//! side has no line with ground, the window runs to the grid's end on that side and is the whole pass there.
//!
//! Provenance: our own design notes; clipping a raster finish to a containment boundary is the textbook vocabulary
//! of any CAM manual's 3D finishing chapter. No vendor material consulted.

use std::cell::Cell;

use crate::geo2d::{Point2, Region};
use crate::machining2d::GenError;

use super::rim::rim_rows;

/// One marched piece of a line: XY samples with their ball-centre heights.
pub(super) type Piece = Vec<(Point2, f64)>;
/// One raster line: its offset, its marched pieces, and whether it runs back.
pub(super) type Line = (f64, Vec<Piece>, bool);

/// The band is widened by this much (mm) on each side: far more than the rounding of a point's `v`, far less than
/// any stepover, so a line that the rounding could put on the area's edge is marched.
const SLACK_MM: f64 = 1e-3;

/// The line grid of one raster pass: `n` lines at `vmin + step * j`, `vmax` the padded bound past the last one,
/// `tol` the spacing tolerance that the rim rows read.
pub(super) struct Grid {
    pub(super) vmin: f64,
    pub(super) vmax: f64,
    pub(super) step: f64,
    pub(super) n: i64,
    pub(super) tol: f64,
}

/// The band of offsets across lines of direction `(ux, uy)` that `area` spans, widened by [`SLACK_MM`]. `None` for
/// an empty area or one with a point that is not finite: then the whole pass is marched.
pub(super) fn band(area: &Region, (ux, uy): (f64, f64)) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for q in area.loops().iter().flat_map(|l| l.points()) {
        // The same `v` as the raster frame's: `q.y * ux - q.x * uy`.
        let v = q.y * ux - q.x * uy;
        if !v.is_finite() {
            return None;
        }
        (lo, hi) = (lo.min(v), hi.max(v));
    }
    (lo <= hi).then_some((lo - SLACK_MM, hi + SLACK_MM))
}

/// The lines of the pass that can reach the band `(a0, a1)`, in grid order with the rim rows in place, as the whole
/// pass lays them (see the module note). `line(v)` marches the line at `v`; the rim rows' probes do not count as
/// refused samples (`trimmed`), as on the whole pass.
pub(super) fn lines_within(
    g: &Grid,
    (a0, a1): (f64, f64),
    line: &dyn Fn(f64) -> Vec<Piece>,
    trimmed: &Cell<usize>,
) -> Result<Vec<Line>, GenError> {
    let n = g.n.max(1);
    let v_of = |j: i64| g.vmin + g.step * j.min(g.n - 1) as f64;
    let march = |j: i64| -> Result<Line, GenError> {
        crate::progress::expect(1); // #4444: one progress step per line marched
        crate::cancel::check()?; // #3035: a cancel point before each line's march
        let v = v_of(j);
        Ok((v, line(v), j % 2 == 1))
    };
    // The grid lines within the band: `lo_in..=hi_in`, empty when the band falls between two lines or off the grid.
    // Every line below `lo_in` stands below the band, so `lo_in <= hi_in + 1` and the three spans below meet.
    let lo_in = (0..n).find(|&j| v_of(j) >= a0).unwrap_or(n);
    let hi_in = (0..n).rev().find(|&j| v_of(j) <= a1).unwrap_or(-1);
    let mut lines: Vec<Line> = Vec::new();
    for j in (0..lo_in).rev() {
        let l = march(j)?;
        let ground = !l.1.is_empty();
        lines.push(l);
        if ground {
            break;
        }
    }
    lines.reverse();
    let lo = lo_in - lines.len() as i64; // the grid index of `lines[0]`
    for j in lo_in..=hi_in {
        lines.push(march(j)?);
    }
    let mut j = hi_in + 1;
    while j < n {
        let l = march(j)?;
        let ground = !l.1.is_empty();
        lines.push(l);
        j += 1;
        if ground {
            break;
        }
    }
    let vs: Vec<f64> = lines.iter().map(|l| l.0).collect();
    let filled: Vec<bool> = lines.iter().map(|l| !l.1.is_empty()).collect();
    // The rim rows of the whole pass lie outside its first and last line with ground. Below: when the window does
    // not start at the grid's first line, its first line has ground, so `rim_rows` lays no low row. Above: when it
    // does not end at the grid's last line, its last line has ground and the whole pass's high row lies past it;
    // the bound is that line, so `rim_rows` sees no gap and probes nothing.
    let top = vs.last().copied().filter(|_| j < n).unwrap_or(g.vmax);
    let seen = trimmed.get();
    let (low, high) = rim_rows(&vs, &filled, top, g.step, g.tol, &mut |v| !line(v).is_empty());
    trimmed.set(seen);
    if let Some(v) = high {
        let jl = filled.iter().rposition(|f| *f).unwrap_or(0);
        lines.insert(jl + 1, (v, line(v), (lo + jl as i64 + 1) % 2 == 1));
    }
    if let Some(v) = low {
        let jf = filled.iter().position(|f| *f).unwrap_or(0);
        lines.insert(jf, (v, line(v), (lo + jf as i64) % 2 == 0));
    }
    Ok(lines)
}
