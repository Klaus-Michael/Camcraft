//! The move proof of the seated flat and bull-nose passes (#7523): a
//! straight move of the tip, its pose turning on its great circle,
//! carries no point of the part deeper than a stated depth under the
//! cutter's skin. It is a proof, not a reading at samples: what lies
//! between two samples is bounded by how far a cutter point can move
//! there.
//!
//! Provenance: our own composition on the swept and offset cutter of
//! [`super::rotary_shaped_drop`]; the step bounded by the clearance found
//! is the conservative advancement of public collision literature.

use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::rotary_parallel_shaped::Seat;
use super::rotary_shaped_geom::{dist, lerp, perp, slerp};

/// A pose further than this from another is a turn.
pub(super) const RADIAL: f64 = 1e-9;
/// The most swept pieces a turning move is read in, however few samples
/// would do.
const MAX_PIECES: f64 = 32.0;
/// What one swept piece may cost in samples: a move is read in pieces
/// while they are that many times fewer than its samples.
const PIECE_SAMPLES: f64 = 8.0;
/// The most samples one move's proof may take.
const MAX_SAMPLES: usize = 1_000_000;

impl Seat<'_> {
    /// Proves the straight move from `a` to `b` (tip, pose; the pose
    /// turning on its great circle) carries the cutter no deeper into the
    /// part than `depth - tier`. A move wholly past an end of the part is
    /// clear ([`past_an_end`]). A move that does not turn is read as one
    /// swept cutter ([`swept_clear`]); one that turns little for its
    /// length as swept pieces, each at its middle pose, the farthest any
    /// cutter point near the part stands off that pose (the lever times
    /// half the piece's turn) taken off the room. Otherwise the move is
    /// sampled ([`Seat::sampled`]). False when the proof fails.
    ///
    /// [`past_an_end`]: super::rotary_shaped_drop::ShapedDrop::past_an_end
    /// [`swept_clear`]: super::rotary_shaped_drop::ShapedDrop::swept_clear
    pub(super) fn march(&self, a: (Point3, Point3), b: (Point3, Point3), tier: f64) -> Result<bool, GenError> {
        let ((ta, pa), (tb, pb)) = (a, b);
        if self.drop.past_an_end(ta, tb) {
            return Ok(true);
        }
        let room = self.depth - tier;
        // Without a turn the swept cutter is read whole.
        if dist(pa, pb) <= RADIAL {
            return self.drop.swept_clear(ta, tb, pa, room.max(0.0));
        }
        let turn = pa.dot(pb).clamp(-1.0, 1.0).acos();
        let lever = self.lever(a, b, turn, self.depth);
        let close = dist(ta, tb) + lever * turn;
        if !close.is_finite() {
            return Ok(false);
        }
        if room > 0.0 {
            // The swing to a piece's ends is a quarter of the room or less.
            let k = (2.0 * lever * turn / room).ceil().max(1.0);
            if k <= MAX_PIECES.max(close / (self.depth * PIECE_SAMPLES)) {
                let swing = lever * turn / (2.0 * k);
                for j in 0..k as usize {
                    crate::cancel::check_every(j, 255)?;
                    let (u0, u1) = (j as f64 / k, (j + 1) as f64 / k);
                    if !self.drop.swept_clear(lerp(ta, tb, u0), lerp(ta, tb, u1), slerp(pa, pb, 0.5 * (u0 + u1)), room - swing)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
        }
        self.sampled(a, b, tier, turn, close)
    }

    /// The sampled proof of [`Seat::march`], for a move that turns by
    /// `turn` and moves no near point of the cutter further than `close`.
    /// At each sample the cutter grown by `g` is clear, and the next
    /// sample may stand that far on; `g` halves until it is and doubles
    /// after. Where the part is nearer than twice the depth, the cutter
    /// offset by `tier + s - depth` is clear, for `s` seven eighths or half
    /// the depth, and the next sample stands `s` on. No point of the
    /// cutter moves further than the step between samples: its tip's share
    /// of the travel plus the turn times the farthest cutter point that
    /// the step can carry into the part ([`Seat::lever`]). False at the
    /// first sample that fails.
    fn sampled(&self, a: (Point3, Point3), b: (Point3, Point3), tier: f64, turn: f64, close: f64) -> Result<bool, GenError> {
        let ((ta, pa), (tb, pb)) = (a, b);
        let grow = 0.5 * self.r;
        let far = dist(ta, tb) + self.lever(a, b, turn, grow) * turn;
        if !far.is_finite() {
            return Ok(false);
        }
        let mut g = grow;
        // Near the part no grown cutter is clear: it is asked again only
        // every few samples there.
        let mut near = 0u32;
        let mut u = 0.0f64;
        for n in 0..MAX_SAMPLES {
            crate::cancel::check_every(n, 1023)?;
            let (tip, pose) = (lerp(ta, tb, u), slerp(pa, pb, u));
            let mut clear = None;
            while near == 0 && clear.is_none() {
                if self.drop.clear_by(tip, pose, g)? {
                    clear = Some(g);
                    g = (2.0 * g).min(grow);
                } else if g > 4.0 * self.depth {
                    g *= 0.5;
                } else {
                    near = 16;
                }
            }
            let (step, rate) = if let Some(g) = clear {
                (g, far)
            } else if self.drop.clear_by(tip, pose, tier - 0.125 * self.depth)? {
                (0.875 * self.depth, close)
            } else if self.drop.clear_by(tip, pose, tier - 0.5 * self.depth)? {
                (0.5 * self.depth, close)
            } else {
                return Ok(false);
            };
            near = near.saturating_sub(1);
            if u >= 1.0 {
                return Ok(true);
            }
            u = if rate > 0.0 { (u + step / rate).min(1.0) } else { 1.0 };
        }
        Ok(false)
    }

    /// The farthest from the tip any point of the cutter can stand while
    /// it is within `near` of the part's cylinder (the only points that a
    /// step of at most `near` can carry into the part), over the move
    /// `a..b`: the poses turn by `turn` about the rotary axis, so such a
    /// point moves at most this far per radian more than the tip. Across
    /// the cutter it reaches its widest body; along the pose, from its
    /// bottom up to where the pose leaves that cylinder - past the axis's
    /// distance along the pose, which is least at a move's lowest tip
    /// turned the whole turn.
    fn lever(&self, (ta, pa): (Point3, Point3), (tb, pb): (Point3, Point3), turn: f64, near: f64) -> f64 {
        let wide = if self.cut.shank_radius.is_finite() { self.cut.radius.max(self.cut.shank_radius) } else { self.cut.radius };
        let low = |t: Point3, pose: Point3| {
            let w = perp(self.ax, t);
            let along = w.dot(pose);
            let rest = (w.dot(w) - along * along).max(0.0).sqrt();
            along.min(along * turn.cos()) - rest
        };
        let high = (self.rho + near - low(ta, pa).min(low(tb, pb))).max(0.0);
        (wide * wide + high * high).sqrt()
    }
}
