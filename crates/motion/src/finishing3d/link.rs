//! The link law of the locus strategies - Pencil, Corner, Geodesic
//! (#4753): how the tool leaves one run and enters the next.
//!
//! Provenance: retract, traverse, plunge is general machining practice
//! (machine-tool handbooks); the certifier is our own swept-ball column
//! test, `support::column_clear`. No vendor material consulted.
//!
//! ## The laws here
//!
//! - **A link is three moves, each on one axis set.** A Z-only lift to
//!   the clearance plane, an XY traverse on that plane, a Z-only
//!   plunge. No rapid changes XY and Z together: a post writes it as
//!   one `G0 X Y Z` block, and its straight line crosses whatever
//!   stands between the two runs.
//! - **Each vertical move is certified.** The plunge at the start of a
//!   run and the lift at its end sweep the ball along a column. A
//!   resting center proves the STOP, not the column above it: under a
//!   shelf the stop is clear and the column is not.
//! - **A run is trimmed to its clear ends, or refused.** The ends of a
//!   run move inward to the first place where the column is clear. The
//!   stretch between them stays: a feed can take the ball under a
//!   canopy, where the run's own strategy certified it. A run with no
//!   clear column at any vertex is not cut, and the caller says so.

use crate::cl::{MoveKind, PathBuilder};
use crate::geometry::Point3;

use super::grid::SupSet;
use super::support::column_clear;

/// Bisection steps for a trimmed end: 2^-24 of one leg.
const TRIM_STEPS: usize = 24;

/// The column question of one operation. `limit` is the currency of
/// the strategy's own resting test (`support::column_clear` explains
/// the two currencies).
pub(super) struct LinkLaw<'a> {
    pub clearance_z: f64,
    pub r: f64,
    pub limit: f64,
    pub sups: &'a SupSet,
}

/// A run after the column test: its centers, and how many of its ends
/// moved inward.
pub(super) struct Certified {
    pub pts: Vec<Point3>,
    pub trimmed: usize,
}

impl LinkLaw<'_> {
    /// May the ball travel between the clearance plane and the center
    /// `c` on the vertical column through `c`?
    fn clear(&self, c: Point3) -> bool {
        self.limit.is_finite()
            && self.limit > 0.0
            && column_clear(c.x, c.y, c.z, self.clearance_z + self.r, self.limit, self.sups)
    }

    /// The point nearest to `blocked` on the leg `blocked -> open`
    /// whose column is clear. `open` is clear, so the answer is clear.
    fn edge(&self, blocked: Point3, open: Point3) -> Point3 {
        let at = |t: f64| {
            Point3::new(
                blocked.x + (open.x - blocked.x) * t,
                blocked.y + (open.y - blocked.y) * t,
                blocked.z + (open.z - blocked.z) * t,
            )
        };
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        for _ in 0..TRIM_STEPS {
            let mid = 0.5 * (lo + hi);
            if self.clear(at(mid)) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        if hi < 1.0 {
            at(hi)
        } else {
            open
        }
    }

    /// Trim `run` (ball centers) to the stretch whose two ends have a
    /// clear column. `None`: no vertex of the run has one, or less than
    /// one leg is left.
    pub(super) fn certify(&self, run: &[Point3]) -> Option<Certified> {
        let first = run.iter().position(|&c| self.clear(c))?;
        let last = run.iter().rposition(|&c| self.clear(c))?;
        let mut pts: Vec<Point3> = Vec::with_capacity(last - first + 3);
        let mut trimmed = 0usize;
        if let Some(&before) = first.checked_sub(1).and_then(|i| run.get(i)) {
            trimmed += 1;
            let e = self.edge(before, run[first]);
            if e != run[first] {
                pts.push(e);
            }
        }
        pts.extend_from_slice(&run[first..=last]);
        if let Some(&after) = run.get(last + 1) {
            trimmed += 1;
            let e = self.edge(after, run[last]);
            if e != run[last] {
                pts.push(e);
            }
        }
        (pts.len() >= 2).then_some(Certified { pts, trimmed })
    }

    /// Leave the cut on Z alone: the tool goes straight up to the
    /// clearance plane from where it stands. Nothing to do when it is
    /// on the plane already.
    pub(super) fn lift(&self, b: &mut PathBuilder) {
        let cur = b.at();
        if cur.z != self.clearance_z {
            b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, self.clearance_z), None);
        }
    }

    /// Link to a certified run and cut it: lift, traverse on the
    /// clearance plane, plunge down the column, feed along the centers.
    /// Moves speak TIPS (the center lowered by `r`).
    pub(super) fn ride(&self, b: &mut PathBuilder, run: &Certified, plunge_feed: f64, feed: f64) {
        let Some((&c0, rest)) = run.pts.split_first() else { return };
        self.lift(b);
        b.push(MoveKind::Rapid, Point3::new(c0.x, c0.y, self.clearance_z), None);
        b.push(MoveKind::Plunge, Point3::new(c0.x, c0.y, c0.z - self.r), Some(plunge_feed));
        for &c in rest {
            b.push(MoveKind::Feed, Point3::new(c.x, c.y, c.z - self.r), Some(feed));
        }
    }
}

/// #7072: the note of the run ends that moved inward. The stretch between
/// an old end and its new end is not cut, so the note is lost coverage.
pub(super) fn note_trimmed_ends(b: &mut PathBuilder, what: &str, trimmed: usize) {
    if trimmed > 0 {
        b.note_lost(format!(
            "{what}: {trimmed} run ends moved to the nearest clear column - the plunge and the lift keep clear of the overhang"
        ));
    }
}

/// #7072: the note of the geodesic contour points that were refused. The
/// loop opens there and its stretch is not cut, so the note is lost coverage.
pub(super) fn note_refused_points(b: &mut PathBuilder, refused: usize) {
    if refused > 0 {
        b.note_lost(format!(
            "geodesic: {refused} contour points refused where the lifted tangent bites or leaves the programmed window - the loops opened there, counted not hidden"
        ));
    }
}

#[cfg(test)]
mod lost_note_tests {
    use super::*;

    #[test]
    fn trimmed_ends_and_refused_points_are_lost_coverage() {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 10.0));
        note_trimmed_ends(&mut b, "pencil", 0);
        note_refused_points(&mut b, 0);
        assert!(b.lost().is_empty(), "no trim, no refusal: no note");
        note_trimmed_ends(&mut b, "pencil", 2);
        note_refused_points(&mut b, 3);
        let path = b.finish();
        assert_eq!(path.notes.len(), 2, "{:?}", path.notes);
        assert_eq!(path.lost, path.notes, "both notes leave a stretch uncut");
        assert!(path.notes[0].starts_with("pencil: 2 run ends moved"), "{:?}", path.notes);
        assert!(path.notes[1].starts_with("geodesic: 3 contour points refused"), "{:?}", path.notes);
    }
}
