//! What the Rotary Contour rings leave uncut (#7175, slice 2), and
//! where: each kind of stop is counted with the axial stations it
//! spans and the deepest stated stock standing over the part there, so
//! the note says where to aim the operation that finishes it. The
//! finish verify does not report a missing pass (its scope law), so
//! this note is the only place that rest is named.
//!
//! The depth at a stop is the stock's ball-centre radius less the
//! part's, both by the same radial ball drop at that station: the stock
//! the rings did not touch there, read against the stated stock (the
//! raw blank when no rest model is carried, so an upper bound).
//!
//! Provenance: our own bookkeeping over this crate's radial drop. No
//! vendor material consulted.

use super::radial_drop::RadialDrop;
use super::rotary_contour_ring::{BODY_MARGIN, KIND};

/// Why a ring station, or a span between two, was left uncut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Left {
    /// The ball would cross the rotation axis.
    Thin,
    /// A face touches the ball at or above its equator.
    Side,
    /// The stated shank or holder would come too near the part.
    Body,
    /// The push-out cannot clear the part within its corridor.
    Blocked,
    /// A radius jump past the ball radius between two stations.
    Wall,
    /// A span whose walk met a gap narrower than the grid.
    Inner,
    /// A single station between two gaps, too short to cut.
    Lone,
}

const ALL: [Left; 7] = [Left::Body, Left::Side, Left::Thin, Left::Blocked, Left::Wall, Left::Inner, Left::Lone];

/// One kind's count, axial range and deepest stock.
#[derive(Clone, Copy)]
struct Band {
    count: usize,
    lo: f64,
    hi: f64,
    depth: f64,
}

impl Default for Band {
    fn default() -> Self {
        Band { count: 0, lo: f64::INFINITY, hi: f64::NEG_INFINITY, depth: 0.0 }
    }
}

/// The ladder's uncut stations and spans.
pub(super) struct Rest<'a> {
    part: &'a RadialDrop,
    stock: Option<&'a RadialDrop>,
    /// Stations where the drop met no facet: nothing there to cut.
    pub air: usize,
    bands: [Band; 7],
}

impl<'a> Rest<'a> {
    pub(super) fn new(part: &'a RadialDrop, stock: Option<&'a RadialDrop>) -> Self {
        Rest { part, stock, air: 0, bands: [Band::default(); 7] }
    }

    /// Counts one stop of kind `why` at axial station `v`, angle `th`.
    pub(super) fn add(&mut self, why: Left, v: f64, th: f64) {
        let deep = match (self.part.centre_radius(v, th), self.stock.and_then(|s| s.centre_radius(v, th))) {
            (Some(p), Some(s)) if p.is_finite() && s.is_finite() => (s - p).max(0.0),
            _ => 0.0,
        };
        let b = &mut self.bands[why as usize];
        b.count += 1;
        b.lo = b.lo.min(v);
        b.hi = b.hi.max(v);
        b.depth = b.depth.max(deep);
    }

    /// How many stops of kind `why` were counted.
    pub(super) fn count(&self, why: Left) -> usize {
        self.bands[why as usize].count
    }

    /// The note naming what is left, kind by kind, with its axial
    /// stations and depth; None when the rings left nothing.
    pub(super) fn note(&self) -> Option<String> {
        let said: Vec<String> = ALL
            .iter()
            .filter(|&&w| self.count(w) > 0)
            .map(|&w| {
                let b = self.bands[w as usize];
                let deep = match self.stock {
                    Some(_) if b.depth >= 5e-4 => format!("up to {:.3} mm of the stated stock deep", b.depth),
                    Some(_) => "no stated stock stands over the part there".to_string(),
                    None => "depth not read (no stock stated)".to_string(),
                };
                format!("{} {}, at axial stations {:.3} to {:.3} mm, {deep}", b.count, words(w), b.lo, b.hi)
            })
            .collect();
        if said.is_empty() {
            return None;
        }
        let air = if self.air > 0 { format!("; {} ring station(s) met air (nothing to cut there)", self.air) } else { String::new() };
        Some(format!(
            "{KIND}: the rings stop where the radial ball cannot finish and leave stock there - {}{air}; \
             the verify does not report a missing pass, so finish what is left with another operation",
            said.join("; ")
        ))
    }
}

/// The note's words for one kind of stop, its unit first.
fn words(w: Left) -> String {
    match w {
        Left::Thin => "ring station(s) stood on ground thinner than the ball (it would cross the rotation axis)".into(),
        Left::Side => "ring station(s) touched a face at or above the ball's equator".into(),
        Left::Body => format!("ring station(s) would bring the stated shank or holder within {BODY_MARGIN} mm of the part"),
        Left::Blocked => "ring station(s) could not push the ball clear along the radial (it runs along a face there)".into(),
        Left::Wall => "span(s) cross a wall in a ring (a radius jump past the ball radius)".into(),
        Left::Inner => "span(s) between two stations met a gap narrower than the grid".into(),
        Left::Lone => "lone station(s) between two gaps were too short to cut".into(),
    }
}
