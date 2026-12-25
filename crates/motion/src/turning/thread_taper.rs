//! Tapered threads (issue #5565): the thread's diameter changes along
//! its length at a constant rate, so every pass rides a cone instead of
//! a cylinder. The plan states the taper as the change of DIAMETER per
//! unit of axial length along the cut (toward the chuck, the way every
//! pass travels): positive grows toward the chuck - the external pipe
//! thread cut from its small end at the free end - and 0 is the
//! straight thread every operation cut before the field existed.
//!
//! The taper line is anchored at the model: of all the lines of the
//! taper's slope it is the lowest that stands on or above the model's
//! silhouette in the window, so on a tapered model it runs through every
//! crest, and every pass keeps its depth below the local crest. The line is judged where it is laid: the wave verdict
//! reads each half-turn's own end radius, and the dip laws read the
//! radius about the taper line.
//!
//! Provenance: the taper of 1 in 16 on diameter of taper pipe threads,
//! as the public standards state it (ASME B1.20.1 for NPT, ISO 7-1 for
//! BSPT); the G32 rule that a taper whose diameter change stays under
//! its Z travel keeps F the Z lead, from public lathe programming
//! references (behaviour only). The anchoring and the line are our own.

use crate::cl::{ThreadCycle, Toolpath};

use super::profile::Frame;
use super::revolve::Segs;

/// The taper of NPT (ASME B1.20.1) and BSPT (ISO 7-1) pipe threads: 1 in
/// 16 on diameter.
pub const PIPE_TAPER: f64 = 1.0 / 16.0;

/// The steepest taper a thread may state, exclusive: a diameter change
/// as large as the axial travel is past the line where a G32 control
/// reads F as the Z lead.
pub const MAX_TAPER: f64 = 1.0;

/// The smallest non-zero taper a thread may state: the stream writes the
/// taper to 6 decimals, so a smaller one would post as a straight thread.
pub const MIN_TAPER: f64 = 1e-6;

/// Why `taper` cannot be cut (`None`: it can). A taper is refused by
/// name, never clamped.
#[must_use]
pub fn refusal(taper: f64, dips_on: bool) -> Option<String> {
    if !taper.is_finite() {
        return Some(format!("a thread taper of {taper} is not a number - give 0 for a straight thread"));
    }
    if taper.abs() >= MAX_TAPER {
        return Some(format!(
            "a thread taper of {taper} (diameter per length) is too steep - a threading pass whose \
             diameter changes as fast as it travels along the axis is past the line where the \
             control reads the lead along Z; keep it under {MAX_TAPER} (pipe threads are {PIPE_TAPER})"
        ));
    }
    if taper != 0.0 && taper.abs() < MIN_TAPER {
        return Some(format!(
            "a thread taper of {taper} (diameter per length) is too small to state - the program \
             writes the taper to 6 decimals and would post a straight thread; give 0 for a straight \
             thread or at least {MIN_TAPER}"
        ));
    }
    if taper != 0.0 && dips_on {
        return Some(
            "chip-break dips are laid on a straight pass - a tapered thread cannot carry them; turn \
             the dips off, or cut a straight thread"
                .into(),
        );
    }
    None
}

/// The taper line of a window: the crest a tapered thread's passes
/// keep their depth below. Its slope is the taper's; its height is the
/// lowest that stands on or above the model's whole silhouette in the
/// window, so on a tapered model it runs through every crest (the
/// flanks fall away from it far faster than the taper does).
#[derive(Clone, Copy, Debug)]
pub(super) struct Line {
    /// Radius change per unit of station travelled toward the chuck
    /// (toward lower stations).
    g: f64,
    /// The line's height minus the straight crest `ref_top` the passes
    /// were laid from, at station 0.
    c: f64,
}

impl Line {
    /// The line of `taper` over the silhouette `sg` in `[s_lo, s_hi]`,
    /// for passes laid below the straight crest `ref_top`.
    pub(super) fn new(taper: f64, sg: &Segs, s_lo: f64, s_hi: f64, ref_top: f64) -> Self {
        let g = taper * 0.5;
        if g == 0.0 {
            return Line { g, c: 0.0 };
        }
        // The height of the line `r + g * s`, maximised over the window:
        // each segment is linear, so its clipped ends are enough.
        let mut top = f64::NEG_INFINITY;
        for &(s0, s1, a, b) in sg {
            let (x0, x1) = (s0.max(s_lo), s1.min(s_hi));
            if x1 < x0 {
                continue;
            }
            for x in [x0, x1] {
                top = top.max(a + b * (x - s0) + g * x);
            }
        }
        if !top.is_finite() {
            top = ref_top + g * s_hi;
        }
        Line { g, c: top - ref_top }
    }

    /// A tip radius `t` (laid below the straight crest) at station `s`
    /// on the taper line. A straight line returns `t` itself, bit for bit.
    pub(super) fn at(&self, t: f64, s: f64) -> f64 {
        if self.g == 0.0 {
            return t;
        }
        t + self.c - self.g * s
    }
}

/// The record's radius change per unit of station (`dr/ds`): 0 for a
/// straight thread.
#[must_use]
pub fn slope_of(f: &Frame, rec: &ThreadCycle) -> f64 {
    if rec.taper == 0.0 {
        return 0.0;
    }
    let dir = if f.sr(rec.end).0 < f.sr(rec.start).0 { -1.0 } else { 1.0 };
    dir * rec.taper * 0.5
}

/// The `dr/ds` of the record whose span holds move `i` (0 when none
/// does, or it is straight).
pub(super) fn slope_at(f: &Frame, path: &Toolpath, i: usize) -> f64 {
    path.threads
        .iter()
        .find(|r| r.first <= i && i <= r.last)
        .map_or(0.0, |r| slope_of(f, r))
}

/// The lowest root radius the record's thread line reaches over the
/// station band `[lo, hi]`: the stated minor radius on a straight
/// thread; on a tapered one the root line at the band's lower end
/// (the minor diameter is stated at the record's end).
#[must_use]
pub fn band_root(f: &Frame, rec: &ThreadCycle, lo: f64, hi: f64) -> f64 {
    let root = rec.minor_diameter * 0.5;
    let k = slope_of(f, rec);
    if k == 0.0 {
        return root;
    }
    let s_end = f.sr(rec.end).0;
    (root + k * (lo - s_end)).min(root + k * (hi - s_end))
}
