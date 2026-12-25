//! The radial stepdown of the rotary ball kinds (#7470): the ladder of
//! levels a roughing run cuts, and the air test that lets a level skip
//! what the setup's stock never held.
//!
//! Level `k` of `n` (0 at the top) is the kind's own finishing plan at
//! its stock to leave `s` (#7409), its ball held outside the cylinder of
//! radius `R - (k + 1) * step` about the axis, `R` the stock's outer
//! radius ([`level_floors`]); the last level is the plan itself. At each
//! station the ball's lowest radius is `max(part + s, floor_k)`, so it
//! stands at most one stepdown below the level above it: no level cuts
//! deeper than the stepdown radially, in a groove the upper levels could
//! not enter as on the open diameter (Rotary Offset's rho law). The
//! guards of every level read the part grown by `s`.
//!
//! The air test reads the setup stock as its enclosing cylinder about
//! the axis (the farthest vertex). The stock left by earlier levels and
//! operations lies inside the blank, so a move whose swept ball misses
//! the cylinder misses every stock the setup can hold there. A level
//! also skips the moves it would only retrace: with no lead and no lag
//! a pose is the station radial of its own centre, so a move whose two
//! centres both stand outside the level above's floor (plus the ball)
//! is that level's own move, the same ball swept the same way - cut
//! there, or skipped there for one of these same two reasons. Neither
//! test skips a move with stock on it. Nothing here reads a kind's own
//! params, so Rotary Guided and Rotary Parallel (#7471, #7472) can use it.
//!
//! #7574 adds two reads a kind may hand in, each one more way a move is
//! air (so with neither, nothing changes): the stock read station by
//! station with the whole swept tool (`rotary_ladder_field`), and under
//! a lead or a lag the moves a level above emitted, motion for motion
//! (`rotary_ladder_trace`, run by `rotary_ladder_run`).
//!
//! The flat-face pose law (#7344) breaks both premises: it joins a flat
//! into one chord between two far stations, and its pose is not the
//! station radial. So a level held outside a floor plans WITHOUT the
//! law (`flow_core` leaves the frame's `flats` empty there: [`Air::hold`]
//! moves stations, and a long chord between two held stations would
//! pass under the floor), and a level that does carry the law - the
//! last one - runs no retrace test: its stations are not the level
//! above's, so no move of it is that level's own move. The stock test
//! reads the frame's true pose ([`tool_axis`]) on every level (#7380).
//!
//! Provenance: radial stepdown roughing of 4-axis rotary work from
//! general machining practice; the drift bound is the swept-ball guard's
//! own law (`rotary_flow_guard_sweep::axis_drift`). Our own composition.
//! No vendor material consulted.

use std::cell::Cell;

use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::axis::Axis;
use super::rotary_flow_frame::tool_axis;
use super::rotary_ladder_field::StockRead;
use super::rotary_ladder_trace::{record, retraced, Retraced, Trace};
use super::rotary_flow_unwrap::Basis;
use super::tilt::AxisControl;

/// The most levels one ladder may plan (Rotary Offset's pass budget).
pub const MAX_LEVELS: usize = 200;

/// The stepdown of a rotary ball kind: the radial depth of each level,
/// and an optional cap on the number of levels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladder {
    /// Radial depth of cut, mm (above 0).
    pub stepdown: f64,
    /// The most levels the ladder may cut; `None` sets no cap.
    pub max_passes: Option<u32>,
}

/// The refusal of an unusable stepdown or cap, in the words of `kind`.
pub fn check_ladder(kind: &str, l: &Ladder) -> Result<(), GenError> {
    if !(l.stepdown.is_finite() && l.stepdown > 0.0) {
        return Err(GenError::Invalid(format!(
            "{kind}: the stepdown must be a radial depth above 0 mm, not {} - leave it empty for \
             one pass at full depth",
            l.stepdown
        )));
    }
    if l.max_passes == Some(0) {
        return Err(GenError::Invalid(format!(
            "{kind}: max passes must be 1 or more - leave it empty for no cap"
        )));
    }
    Ok(())
}

/// The allowances of the ladder, top level first, the last one `s`:
/// enough levels that the top one stands within one stepdown of
/// `depth` (the stock's thickness over the lowest part radius).
pub fn allowances(kind: &str, s: f64, depth: f64, l: &Ladder) -> Result<Vec<f64>, GenError> {
    check_ladder(kind, l)?;
    if !depth.is_finite() {
        return Err(GenError::Invalid(format!("{kind}: the stock's depth over the part is not finite")));
    }
    let over = (depth - s) / l.stepdown;
    // A whole-number depth must not round up into an extra air level.
    let n = if over > 1e-9 { (over - 1e-9).ceil() } else { 1.0 };
    if !(n.is_finite() && n <= MAX_LEVELS as f64) {
        return Err(GenError::Invalid(format!(
            "{kind}: {depth:.3} mm of stock at a {:.3} mm stepdown needs more than {MAX_LEVELS} \
             levels - raise the stepdown",
            l.stepdown
        )));
    }
    let n = (n as usize).max(1);
    if let Some(cap) = l.max_passes.filter(|&m| (m as usize) < n) {
        return Err(GenError::Invalid(format!(
            "{kind}: {depth:.3} mm of stock at a {:.3} mm stepdown needs {n} levels, but max \
             passes is {cap} - raise max passes or the stepdown",
            l.stepdown
        )));
    }
    Ok((0..n).map(|k| s + (n - 1 - k) as f64 * l.stepdown).collect())
}

/// The radius each of `n` levels holds the ball's lowest point outside,
/// top first: one stepdown per level inside the stock's outer radius
/// `stock_r`. The last level holds nothing: it is the finishing plan.
#[must_use]
pub fn level_floors(stock_r: f64, l: &Ladder, n: usize) -> Vec<Option<f64>> {
    (0..n).map(|k| (k + 1 < n).then(|| stock_r - (k + 1) as f64 * l.stepdown)).collect()
}

/// What a level's air test reads: the setup stock's enclosing radius
/// about the axis, the REAL ball's radius, the radius the level holds
/// the ball's lowest point outside ([`level_floors`]), the floor of the
/// level above it (`None` on the top level), and where the count of the
/// air moves it skipped goes. #7574: the stock read station by station
/// with the whole tool (`None`: the cylinder alone), and under a lead
/// or a lag the trace the level's cut chords are written to and the
/// chords the levels above already cut ([`super::rotary_ladder_trace`]).
#[derive(Clone, Copy)]
pub(super) struct AirSpec<'a> {
    pub stock_r: f64,
    pub r: f64,
    pub floor: Option<f64>,
    pub above: Option<f64>,
    pub skipped: &'a Cell<usize>,
    pub read: Option<&'a StockRead>,
    pub trace: Option<&'a Trace>,
    pub retraced: Option<&'a Retraced>,
}

impl<'a> AirSpec<'a> {
    /// The cylinder's spec, as #7470 read it: no station read, no trace.
    pub(super) fn cylinder(stock_r: f64, r: f64, floor: Option<f64>, above: Option<f64>, skipped: &'a Cell<usize>) -> Self {
        AirSpec { stock_r, r, floor, above, skipped, read: None, trace: None, retraced: None }
    }
}

/// The air test of one level: the setup stock read as its enclosing
/// cylinder of radius `stock_r` about the axis, the real ball `r`.
pub(super) struct Air<'a> {
    ax: &'a Axis,
    basis: &'a Basis,
    stock_r: f64,
    r: f64,
    /// The most a pose leans off its station radial, radians: the lean
    /// law turns the radial by the lead, then by the lag.
    lean: f64,
    floor: Option<f64>,
    /// The ball-centre radius outside which the level above swept the
    /// same moves: only with no lead and no lag (a pose then reads its
    /// own centre alone) and no flat-face law in the frame (#7380: the
    /// law's stations are its own, never the level above's).
    retrace: Option<f64>,
    /// The ball-centre radius the level above held outside, whatever the
    /// lean (#8033: where a dive goes under it).
    above_hold: Option<f64>,
    skipped: &'a Cell<usize>,
    read: Option<&'a StockRead>,
    trace: Option<&'a Trace>,
    retraced: Option<&'a Retraced>,
}

impl<'a> Air<'a> {
    pub(super) fn new(ax: &'a Axis, basis: &'a Basis, spec: AirSpec<'a>, c: &AxisControl) -> Self {
        let lean = (c.lead_deg.abs() + c.lag_deg.abs()).to_radians();
        let still = c.lead_deg == 0.0 && c.lag_deg == 0.0 && basis.flats.is_none();
        let above_hold = spec.above.filter(|a| a.is_finite()).map(|a| a + spec.r);
        let retrace = above_hold.filter(|_| still);
        let AirSpec { stock_r, r, floor, skipped, read, trace, retraced, .. } = spec;
        Air { ax, basis, stock_r, r, lean, floor, retrace, above_hold, skipped, read, trace, retraced }
    }

    /// The pass's ball centres held outside the level's floor: a centre
    /// nearer the axis than `floor + r` moves out along the line from the
    /// axis through it (its azimuth about the axis and its place along
    /// the axis unchanged; under a lateral shift its station, read from
    /// the shifted frame, turns slightly). With no floor, the centres as
    /// they are. Only the stations move: a floored level's frame carries
    /// no flat-face law (#7380), so its stations stand a chord budget
    /// apart and no chord between two of them passes under the floor
    /// by more than its own sag.
    pub(super) fn hold(&self, centers: &[Point3]) -> Vec<Point3> {
        let Some(floor) = self.floor else { return centers.to_vec() };
        let need = floor + self.r;
        centers
            .iter()
            .map(|&q| {
                let w = self.perp(q);
                let foot = q - w;
                let rho = w.dot(w).sqrt();
                if !(rho < need && rho > 1e-9 && need.is_finite()) {
                    return q; // outside already, or on the axis (stock to the air test)
                }
                let k = need / rho;
                Point3::new(foot.x + w.x * k, foot.y + w.y * k, foot.z + w.z * k)
            })
            .collect()
    }

    /// Whether the move between the centres `a` and `b` cuts nothing:
    /// [`outside`](Self::outside) the stock, or a retrace of the level
    /// above (both centres outside its floor plus the ball), or (#7574)
    /// the whole tool swept clear of the stock read by station, or a
    /// move a level above cut, tips and poses bit for bit.
    pub(super) fn is_air(&self, a: Point3, b: Point3) -> bool {
        self.retraces(a, b) || self.misses(a, b)
    }

    /// Both centres stand outside the level above's floor plus the ball,
    /// where that test may run at all.
    pub(super) fn retraces(&self, a: Point3, b: Point3) -> bool {
        let rho = |q: Point3| {
            let w = self.perp(q);
            w.dot(w).sqrt()
        };
        self.retrace.is_some_and(|need| rho(a) >= need && rho(b) >= need)
    }

    /// The other tests of [`is_air`](Self::is_air): outside the stock,
    /// by either read, or a motion a level above emitted.
    pub(super) fn misses(&self, a: Point3, b: Point3) -> bool {
        self.outside(a, b)
            || self.retraced.is_some_and(|m| retraced(m, a, b))
            || self.read.is_some_and(|s| self.by_station(s, a, b))
    }

    /// What `rotary_ladder_wind` reads of the level.
    pub(super) fn axis(&self) -> &Axis {
        self.ax
    }
    pub(super) fn floor(&self) -> Option<f64> {
        self.floor
    }
    pub(super) fn above_need(&self) -> Option<f64> {
        self.retrace
    }
    pub(super) fn above_hold(&self) -> Option<f64> {
        self.above_hold
    }
    /// Counts `n` more moves as skipped.
    pub(super) fn skip(&self, n: usize) {
        self.skipped.set(self.skipped.get() + n);
    }

    /// The station read of [`is_air`](Self::is_air): the frame's cut
    /// poses at both ends, their turn plus twice the lean.
    fn by_station(&self, s: &StockRead, a: Point3, b: Point3) -> bool {
        let (Some(na), Some(nb)) = (tool_axis(self.ax, self.basis, a), tool_axis(self.ax, self.basis, b)) else {
            return false;
        };
        let dot = (na[0] * nb[0] + na[1] * nb[1] + na[2] * nb[2]).clamp(-1.0, 1.0);
        let turn = (crate::det_trig::acos(dot) + 2.0 * self.lean).min(std::f64::consts::PI);
        s.field.swept_clear(&s.column, a, b, na, nb, turn, self.lean, self.r)
    }

    /// Writes the span's chords to the level's trace (#7574): the
    /// emitter's moves `n0..n1` are the span's own chords, one a window.
    pub(super) fn record(&self, span: &[Point3], n0: usize, n1: usize) {
        if let Some(t) = self.trace {
            record(t, span, n0, n1);
        }
    }

    /// The ball-centre radius the level holds its centres outside
    /// (its floor plus the ball); `None` with no floor.
    pub(super) fn need(&self) -> Option<f64> {
        self.floor.map(|f| f + self.r)
    }

    fn perp(&self, p: Point3) -> Point3 {
        perp(self.ax, p)
    }

    /// Whether the real ball, swept on the move between the centres `a`
    /// and `b`, stays outside the stock's cylinder. The chord's nearest
    /// approach to the axis is exact; the controller's interpolated
    /// ball leaves the chord by at most `r (1 - cos(theta / 2))`, theta
    /// the turn of the pose (the frame's own cut poses - the station
    /// radial, or the flat-face law's pose where the frame carries it,
    /// #7380 - plus the lean at both ends). Anything not finite, or on
    /// the axis, is stock.
    pub(super) fn outside(&self, a: Point3, b: Point3) -> bool {
        let (Some(na), Some(nb)) = (tool_axis(self.ax, self.basis, a), tool_axis(self.ax, self.basis, b)) else {
            return false;
        };
        let dot = (na[0] * nb[0] + na[1] * nb[1] + na[2] * nb[2]).clamp(-1.0, 1.0);
        let turn = (crate::det_trig::acos(dot) + 2.0 * self.lean).min(std::f64::consts::PI);
        let drift = self.r * (1.0 - crate::det_trig::sin_cos(0.5 * turn).1);
        let near = chord_to_axis(self.ax, a, b);
        let clear = near - self.r - drift;
        clear.is_finite() && self.stock_r.is_finite() && clear > self.stock_r
    }

    /// The spans of one pass that meet stock: the runs of moves that
    /// are not air, each with its two end stations. An all-air pass has
    /// none. The air moves dropped are counted.
    pub(super) fn spans<'c>(&self, centers: &'c [Point3]) -> Vec<&'c [Point3]> {
        let mut out = Vec::new();
        let mut from: Option<usize> = None;
        for (i, w) in centers.windows(2).enumerate() {
            if self.is_air(w[0], w[1]) {
                self.skipped.set(self.skipped.get() + 1);
                if let Some(s) = from.take() {
                    out.push(&centers[s..=i]);
                }
            } else if from.is_none() {
                from = Some(i);
            }
        }
        if let Some(s) = from {
            out.push(&centers[s..]);
        }
        out
    }
}

/// The component of `p - origin` across the axis.
fn perp(ax: &Axis, p: Point3) -> Point3 {
    let d = p - ax.origin;
    let v = d.dot(ax.dir);
    d - Point3::new(ax.dir.x * v, ax.dir.y * v, ax.dir.z * v)
}

/// The least distance from the chord `a..b` to the axis line: exact.
pub(super) fn chord_to_axis(ax: &Axis, a: Point3, b: Point3) -> f64 {
    let (wa, wb) = (perp(ax, a), perp(ax, b));
    let d = wb - wa;
    let dd = d.dot(d);
    let t = if dd > 1e-30 { (-wa.dot(d) / dd).clamp(0.0, 1.0) } else { 0.0 };
    let w = Point3::new(wa.x + d.x * t, wa.y + d.y * t, wa.z + d.z * t);
    w.dot(w).sqrt()
}

/// The ladder's note: the level count, the stepdown and the floors.
#[must_use]
pub fn ladder_note(kind: &str, l: &Ladder, floors: &[Option<f64>], stock_r: f64) -> String {
    let list: Vec<String> = floors.iter().flatten().map(|f| format!("{f:.3}")).collect();
    let held = if list.is_empty() { String::new() } else { format!(", held outside radii {} mm", list.join(", ")) };
    format!(
        "{kind}: radial stepdown {:.3} mm from the stock's {stock_r:.3} mm radius - {} levels{held}, \
         the last one the part at its stock to leave",
        l.stepdown,
        floors.len(),
    )
}

#[cfg(test)]
#[path = "rotary_ladder_tests.rs"]
mod tests;
