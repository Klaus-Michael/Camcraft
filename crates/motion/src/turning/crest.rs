//! The blank level the revolved verdict's crest law reads
//! ([`super::revolve::scan`]), level or tilted for a tapered thread
//! (#5565).
//!
//! A level crest is one height: the model's tallest claim when the
//! caller names it, else [`span_max`] over the passes' window. A
//! tapered thread's blank leans by `slope` (`dr/ds`): its crest is
//! the lowest line of that slope standing on or above the window's
//! shell. Slope 0 is the level crest, bit for bit.
//!
//! Provenance: our own construction over the revolved verdict's shell
//! (`revolve.rs`) and the taper line of `thread_taper.rs`; no outside
//! source.

use super::revolve::{span_max, Segs};

/// The crest the scan clips form floors to and measures a missing
/// pass against.
pub(crate) struct Crest {
    /// The window's own shell top ([`span_max`]); 0 with no window.
    top: f64,
    /// The level crest, or the tilted line's height at station 0.
    level: f64,
    /// `dr/ds` of the blank; 0 for a straight thread.
    slope: f64,
}

impl Crest {
    /// `crest` is the caller's blank level (None: the window's span),
    /// `slope` the tapered blank's lean.
    pub(crate) fn new(sg: &Segs, window: Option<(f64, f64)>, (crest, slope): (Option<f64>, f64)) -> Self {
        let top = window.map(|(w0, w1)| span_max(sg, w0, w1)).unwrap_or(0.0);
        let level = match window {
            Some((w0, w1)) if slope != 0.0 => tilted_top(sg, w0, w1, slope),
            _ => crest.unwrap_or(top),
        };
        Self { top, level, slope }
    }

    /// The cap a form floor at station `s` is clipped to.
    pub(crate) fn cap(&self, s: f64) -> f64 {
        if self.slope == 0.0 { self.level } else { self.level + self.slope * s }
    }

    /// The height a floor no band reached rests from at station `s`:
    /// the window shell when level, the tilted crest when tapered.
    pub(crate) fn rest(&self, s: f64) -> f64 {
        if self.slope == 0.0 { self.top } else { self.cap(s) }
    }
}

/// The height at station 0 of the lowest line of slope `k` that stands
/// on or above the shell over `[lo, hi]` (#5565): each chord is linear,
/// so its clipped ends are enough.
fn tilted_top(sg: &Segs, lo: f64, hi: f64, k: f64) -> f64 {
    let mut top = f64::NEG_INFINITY;
    for &(s0, s1, a, b) in sg {
        let (x0, x1) = (s0.max(lo), s1.min(hi));
        if x1 >= x0 {
            top = top.max(a + b * (x0 - s0) - k * x0).max(a + b * (x1 - s0) - k * x1);
        }
    }
    if top.is_finite() { top } else { span_max(sg, lo, hi) - k * hi }
}
