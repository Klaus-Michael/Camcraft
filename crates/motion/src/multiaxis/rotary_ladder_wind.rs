//! A stepdown level cut as one continuous curve: the hold and the air of
//! Rotary Flow's spiral link styles (`rotary_flow_wind`).
//!
//! The Lift ladder splits each pass at its air ([`Air::spans`]). A spiral
//! stays in the cut, so a level is the whole finishing curve held outside
//! its floor, with only the air before its first cut and after its last
//! one left off ([`Air::trim`]). A move inside the curve that cuts
//! nothing is ridden, and counted ([`Ride`]).
//!
//! [`Air::hold_wind`] holds every station as [`Air::hold`] does, and also
//! the chords between them: a chord of the finishing curve is as long as
//! the part's own skin lets it be, and once its ends stand on the larger
//! floor cylinder its middle passes under that cylinder by more than the
//! chord budget. Such a chord is halved - on the finishing curve's own
//! chord, so the pieces are the same at every level - and its middle held
//! too, until no chord passes under the floor by more than the budget.
//!
//! The retrace test reads the same predicate. A chord is the level
//! above's own move where both its ends stand outside that level's floor
//! AND the chord itself does not pass under it by more than the budget:
//! the level above then neither moved its ends nor halved it. (It did
//! reach it: raising a floor by `d` raises a held chord's nearest
//! approach by at most `d`, so every chord a level halves, each level
//! above it halves too.)
//!
//! Provenance: our own composition over `rotary_ladder`'s laws. No vendor
//! material consulted.

use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::rotary_ladder::{chord_to_axis, Air};

/// Halvings of one chord. Each one cuts the sag to a quarter, so a chord
/// of half a turn is inside any budget long before this.
const MAX_HALVINGS: usize = 24;

/// The words of the note of a spiral level that dives under the level
/// above's hold (#8033): the GUI shows that note as a warning line.
pub const DIVE_WORDS: &str = "dives radially down a wall";

/// What one level's curve rides without cutting: moves and millimetres
/// of ball-centre path, and the whole curve's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Ride {
    pub air: (usize, f64),
    pub all: (usize, f64),
}

impl Ride {
    pub(super) fn add(&mut self, o: Ride) {
        self.air = (self.air.0 + o.air.0, self.air.1 + o.air.1);
        self.all = (self.all.0 + o.all.0, self.all.1 + o.all.1);
    }
}

impl Air<'_> {
    /// The curve `centers` held outside the level's floor, stations and
    /// chords: no chord of the answer passes under `floor + r` by more
    /// than `tol`. With no floor, the curve as it is.
    pub(super) fn hold_wind(&self, centers: &[Point3], tol: f64) -> Result<Vec<Point3>, GenError> {
        let Some(need) = self.need() else { return Ok(centers.to_vec()) };
        let held = self.hold(centers);
        let mut out = Vec::with_capacity(held.len());
        out.extend(held.first().copied());
        for (raw, h) in centers.windows(2).zip(held.windows(2)) {
            self.halve((raw[0], raw[1]), (h[0], h[1]), need - tol, 0, &mut out)?;
        }
        Ok(out)
    }

    /// Appends the held chord `h` of the finishing chord `raw`, halved
    /// while it passes under `low`.
    fn halve(&self, raw: (Point3, Point3), h: (Point3, Point3), low: f64, depth: usize, out: &mut Vec<Point3>) -> Result<(), GenError> {
        if chord_to_axis(self.axis(), h.0, h.1) >= low {
            out.push(h.1);
            return Ok(());
        }
        if depth >= MAX_HALVINGS {
            return Err(GenError::invalid_at(
                "Rotary Flow: a stepdown level cannot hold the spiral outside its floor here - the curve \
                 crosses the rotation axis; use the Lift link style, or leave the stepdown empty",
                h.0,
            ));
        }
        let (a, b) = raw;
        let mid = Point3::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y), 0.5 * (a.z + b.z));
        let hm = self.hold(&[mid])[0];
        self.halve((a, mid), (h.0, hm), low, depth + 1, out)?;
        self.halve((mid, b), (hm, h.1), low, depth + 1, out)
    }

    /// Whether the move `a -> b` of a held curve cuts nothing: the tests
    /// of [`Air::is_air`], the retrace read on the whole chord.
    pub(super) fn is_wind_air(&self, a: Point3, b: Point3, tol: f64) -> bool {
        self.misses(a, b) || self.above_need().is_some_and(|need| self.retraces(a, b) && chord_to_axis(self.axis(), a, b) >= need - tol)
    }

    /// The moves `from..to` of the held curve between its first and its
    /// last cut, or `None` where it cuts nothing.
    pub(super) fn cut_range(&self, held: &[Point3], tol: f64) -> Option<(usize, usize)> {
        let air = |w: &[Point3]| self.is_wind_air(w[0], w[1], tol);
        let from = held.windows(2).position(|w| !air(w))?;
        let to = held.windows(2).rposition(|w| !air(w))?;
        Some((from, to + 1))
    }

    /// The air inside the stretch `held`, and the stretch itself.
    pub(super) fn ride(&self, held: &[Point3], tol: f64) -> Ride {
        let mut out = Ride::default();
        for w in held.windows(2) {
            let d = w[1] - w[0];
            let l = d.dot(d).sqrt();
            out.all = (out.all.0 + 1, out.all.1 + l);
            if self.is_wind_air(w[0], w[1], tol) {
                out.air = (out.air.0 + 1, out.air.1 + l);
            }
        }
        out
    }

    /// The held curve from its first cut to its last (`None`: it cuts
    /// nothing), the moves left off counted, and what it rides between.
    pub(super) fn trim<'c>(&self, held: &'c [Point3], tol: f64) -> Option<(&'c [Point3], Ride)> {
        let moves = held.len().saturating_sub(1);
        let Some((from, to)) = self.cut_range(held, tol) else {
            self.skip(moves);
            return None;
        };
        self.skip(moves - (to - from));
        let kept = &held[from..=to];
        Some((kept, self.ride(kept, tol)))
    }

    fn level(&self) -> String {
        match self.floor() {
            Some(f) => format!("the level outside {f:.3} mm"),
            None => "the last level".into(),
        }
    }

    /// The note of a level's curve that rides ground with nothing to cut:
    /// the price of staying in the cut. `None` where it rides none.
    pub(super) fn ride_note(&self, r: &Ride) -> Option<String> {
        (r.air.0 > 0).then(|| {
            format!(
                "Rotary Flow: {} stays in the cut as one spiral - {} of its {} moves ({:.0} of {:.0} mm of \
                 ball-centre path) feed where no stock is left; the Lift link style skips them",
                self.level(),
                r.air.0,
                r.all.0,
                r.air.1,
                r.all.1
            )
        })
    }

    /// The places where the finishing curve `raw` dives radially (a run
    /// of chords that move mostly towards the axis or away from it) to
    /// under the level above's hold. There this level's ball goes deeper
    /// than the level above's at the same spot, and a deeper ball sweeps
    /// a wider angle: its side meets stock that no ball above it reached.
    /// A hold by radius cannot bound that; the note says so. The count is
    /// conservative: it reads only the curve, not the stock beside the
    /// dive, so it also names levels whose side stays within a stepdown.
    pub(super) fn dives(&self, raw: &[Point3], tol: f64) -> usize {
        let Some(above) = self.above_hold() else { return 0 };
        let rho = |p: Point3| chord_to_axis(self.axis(), p, p);
        let (mut n, mut inside) = (0, false);
        for w in raw.windows(2) {
            let d = w[1] - w[0];
            let l = d.dot(d).sqrt();
            if l <= tol {
                continue; // a repeated station neither starts nor ends a run
            }
            let dive = (rho(w[1]) - rho(w[0])).abs() >= 0.7 * l && rho(w[0]).min(rho(w[1])) < above - tol;
            n += usize::from(dive && !inside);
            inside = dive;
        }
        n
    }

    /// The note of a level that dives under the level above's hold.
    pub(super) fn dive_note(&self, n: usize) -> Option<String> {
        (n > 0).then(|| {
            format!(
                "Rotary Flow: {} {DIVE_WORDS} at {n} place(s), deeper than the level above; there the ball's \
                 side may meet more than one stepdown of stock in a thin sliver along the wall, and its core a \
                 little more than one stepdown; the Lift link style does not dive",
                self.level()
            )
        })
    }
}

#[cfg(test)]
#[path = "rotary_ladder_wind_tests.rs"]
mod tests;
