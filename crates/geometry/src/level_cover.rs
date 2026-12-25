//! How much of a level edge the proved moves of a ride cover (#6594 S3a).
//! [`crate::level_edge::prove`] says that each move stands on some edge. It
//! does not say that each edge got its move: a loop that was merged with its
//! neighbour loses their shared edge and every move left is still proved.
//! [`Cover`] collects, for each edge, the stretches that proved moves ran
//! over, and [`Cover::whole`] asks that no edge has an open place.
//! Provenance: our own design (#6594); a sweep over sorted intervals. No
//! HSMWorks material consulted.

use std::f64::consts::{PI, TAU};

use crate::level_edge::{FlatCurve, LevelEdge, P2, Piece};

/// The longest open place that still counts as covered, mm: the budget of a
/// ride, at a corner where two moves meet.
pub const OPEN_MM: f64 = 0.01;

/// The covered stretches of each edge of one list, in mm along the edge.
#[derive(Debug, Clone, Default)]
pub struct Cover(Vec<Vec<(f64, f64)>>);

impl Cover {
    /// No stretch yet, for `edges` edges.
    #[must_use]
    pub fn new(edges: usize) -> Self {
        Self(vec![Vec::new(); edges])
    }

    /// The piece `m` stands whole on `edge`, which is number `i` of the list.
    pub fn add(&mut self, i: usize, edge: &LevelEdge, m: &Piece) {
        let Some(spans) = self.0.get_mut(i) else { return };
        let (p, q) = (m.at(0.0), m.at(1.0));
        match edge.curve {
            FlatCurve::Line { a, b } => {
                let (s, t) = (along(p, a, b), along(q, a, b));
                spans.push((s.min(t), s.max(t)));
            }
            FlatCurve::Arc { c, r, lo, span } => {
                let angle = |w: P2| (w[1] - c[1]).atan2(w[0] - c[0]);
                let mut s = (angle(p) - lo).rem_euclid(TAU);
                // A point a hair before the start of the arc.
                if s > span + 0.5 * (TAU - span) {
                    s -= TAU;
                }
                // A piece turns less than half a turn about the centre.
                let t = s + (angle(q) - angle(p) + PI).rem_euclid(TAU) - PI;
                let (s, t) = (s.min(t) * r, s.max(t) * r);
                spans.push((s, t));
                if is_ring(span) {
                    spans.push((s - TAU * r, t - TAU * r));
                    spans.push((s + TAU * r, t + TAU * r));
                }
            }
        }
    }

    /// Whether the stretches cover each of `edges` from end to end, with no
    /// open place over [`OPEN_MM`]. An edge that is not in the list, or whose
    /// length is no number, is not covered.
    #[must_use]
    pub fn whole(mut self, edges: &[LevelEdge]) -> bool {
        self.0.len() == edges.len()
            && self.0.iter_mut().zip(edges).all(|(spans, e)| {
                let len = match e.curve {
                    FlatCurve::Line { a, b } => (b[0] - a[0]).hypot(b[1] - a[1]),
                    FlatCurve::Arc { r, span, .. } => r * span,
                };
                spans.sort_by(|x, y| x.0.total_cmp(&y.0));
                let mut reach = 0.0_f64;
                for (s, t) in spans.iter() {
                    if s - reach > OPEN_MM {
                        return false;
                    }
                    reach = reach.max(*t);
                }
                !spans.is_empty() && len.is_finite() && len - reach <= OPEN_MM
            })
    }
}

fn is_ring(span: f64) -> bool {
    span >= TAU - 1e-6
}

/// Where `p` stands along the segment `a` to `b`, mm, inside its ends.
fn along(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if len > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len).clamp(0.0, len) } else { 0.0 }
}

#[cfg(test)]
#[path = "level_cover_tests.rs"]
mod tests;
