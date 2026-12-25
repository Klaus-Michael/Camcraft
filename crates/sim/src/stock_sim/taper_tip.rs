//! The tip of a tapered mill as the stock engines read it (#3371, the
//! first slice: the taper family with a flat or a ball tip). The tool is
//! the union of convex atoms on one axis: a flat face of radius `flat`,
//! a corner arc of radius `corner` tangent to it, and the flank cone of
//! slope `cot` tangent to the arc, out to the tool radius (the shank
//! above it, as on every column atom). A tapered ball nose is
//! `flat = 0`; a flat-tip taper with a square corner is `corner = 0`.
//! The tip IS the anchor: moves carry the tool's lowest point on its
//! axis, the codebase's tip-first convention.
//!
//! Provenance: elementary plane geometry (a circle tangent to a line),
//! the tapered end mill and tapered ball-nose forms of the machine-tool
//! handbooks, and the convex composition law `dexel_bull` states. Our
//! own design; no vendor source or file consulted.
//!
//! ## The law here
//!
//! - **The `SimOp` pair law.** `cone` and `corner` both set state a tip
//!   (before #3371 `check_ops` refused that pair, so no caller sent it):
//!   `ball` set picks a ball of radius `corner`, `ball` clear a flat
//!   face of radius `corner`. Every other combination keeps its old
//!   atom bit for bit.
//! - **The profile is convex and nondecreasing** in the distance from
//!   the axis (flat, then a circle, then a line, each tangent to the
//!   next), so each column engine search that holds for the bull nose
//!   holds here, and a search only ever stops at or above the true
//!   bottom: the column cut is the inner bound of the removal.
//! - **Exact, so the bounds meet.** The arc and the flank are read in
//!   closed form, never through chords, so the inner bound (what a later
//!   operation may count as gone) and the outer bound (what the gouge
//!   verdict must see) are the same solid, apart from the search floor.
//!   A concave arc (a cove, a later slice) is where they part: that
//!   slice adds an atom whose outer and inner profiles are its two chord
//!   polygons, and the union law below stays.
//! - **The carried history's side rays keep the pointed cone**
//!   (`carry_history`'s `Shape::Cone`): it lies inside the tip tool, so
//!   the stock a later setup reads side-on is the inner bound, the safe
//!   side; its upright rays read the tip (`carry_profile::floor`).
//! - **The field engine refuses it by name** until it carries the same
//!   solid ([`field_refusal`]): a pointed cone there would be a silent
//!   wrong picture.

use super::cut::SimOp;
use super::kernel::StockError;

/// The field engine's refusal of a tapered tip, said once.
pub const FIELD_TIP_REFUSAL: &str =
    "the field engine does not cut a flat- or ball-tip tapered mill yet (#3371); the column engine does";

/// One tapered tip: a flat face, a corner arc and a flank cone, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaperTip {
    /// Radius of the flat face (0 on a ball tip).
    pub flat: f64,
    /// Radius of the corner arc, the ball on a ball tip (0 on a square
    /// flat tip).
    pub corner: f64,
    /// The flank's slope: cot of the half-angle from the axis.
    pub cot: f64,
}

impl TaperTip {
    /// The tip a `SimOp` states (the pair law above), `None` for every
    /// other atom.
    #[must_use]
    pub fn of(op: &SimOp<'_>) -> Option<Self> {
        Self::from_parts(op.ball, op.cone, op.corner)
    }

    /// The pair law on the three atom fields a `SimOp` copy carries.
    #[must_use]
    pub fn from_parts(ball: bool, cone: Option<f64>, corner: Option<f64>) -> Option<Self> {
        match (cone, corner) {
            (Some(cot), Some(c)) if ball => Some(Self { flat: 0.0, corner: c, cot }),
            (Some(cot), Some(w)) => Some(Self { flat: w, corner: 0.0, cot }),
            _ => None,
        }
    }

    /// The `(ball, cone, corner)` fields that state this tip; `None` for
    /// a flat face with a rounded corner, which the pair cannot state.
    #[must_use]
    pub fn parts(&self) -> Option<(bool, Option<f64>, Option<f64>)> {
        match (self.flat > 0.0, self.corner > 0.0) {
            (false, true) => Some((true, Some(self.cot), Some(self.corner))),
            (true, false) => Some((false, Some(self.cot), Some(self.flat))),
            _ => None,
        }
    }

    /// Sine and cosine of the half-angle from the axis.
    fn half_angle(&self) -> (f64, f64) {
        let n = self.cot.hypot(1.0);
        (1.0 / n, self.cot / n)
    }

    /// Where the corner arc meets the flank: its distance from the axis.
    #[must_use]
    pub fn r_t(&self) -> f64 {
        self.flat + self.corner * self.half_angle().1
    }

    /// Where the corner arc meets the flank: its height above the tip.
    #[must_use]
    pub fn z_t(&self) -> f64 {
        self.corner * (1.0 - self.half_angle().0)
    }

    /// Height of the lowest steel above the tip at distance `d` from
    /// the axis: 0 on the face, the arc, then the flank.
    #[must_use]
    pub fn lift(&self, d: f64) -> f64 {
        let e = d - self.flat;
        if e <= 0.0 {
            return 0.0;
        }
        let rt = self.r_t();
        if d <= rt {
            let c = self.corner;
            c - (c * c - e * e).max(0.0).sqrt()
        } else {
            self.z_t() + (d - rt) * self.cot
        }
    }

    /// The radii where the profile changes its law (the face's edge and
    /// the tangent circle): the column searches split there.
    #[must_use]
    pub fn edges(&self) -> [f64; 2] {
        [self.flat, self.r_t()]
    }

    /// Why this tip cannot stand on a tool of radius `r`, or `None`.
    #[must_use]
    pub fn why_not(&self, r: f64) -> Option<String> {
        let (w, c, cot) = (self.flat, self.corner, self.cot);
        if !(w.is_finite() && c.is_finite() && cot.is_finite() && r.is_finite()) {
            return Some(format!("tapered tip numbers are not finite (flat {w}, corner {c}, cone slope {cot}, radius {r})"));
        }
        if !(cot > 0.0 && w >= 0.0 && c >= 0.0 && (w > 0.0 || c > 0.0)) {
            return Some(format!(
                "tapered tip needs a positive cone slope and a flat face or a corner (flat {w}, corner {c}, cone slope {cot})"
            ));
        }
        let rt = self.r_t();
        (rt > r).then(|| format!("tapered tip meets its cone {} mm across, wider than the {} mm tool", 2.0 * rt, 2.0 * r))
    }
}

/// The program's tip gate for `check_ops`: a tip that cannot stand on
/// its tool refuses by name, before any column is lowered.
pub(crate) fn check_tip(i: usize, op: &SimOp<'_>) -> Result<(), StockError> {
    match TaperTip::of(op).and_then(|t| t.why_not(op.radius)) {
        Some(why) => Err(StockError::Invalid(format!("op {i}: {why}"))),
        None => Ok(()),
    }
}

/// The field engine's gate: the first op with a tapered tip refuses the
/// program by name ([`FIELD_TIP_REFUSAL`]).
pub(crate) fn field_refusal(ops: &[SimOp<'_>]) -> Result<(), StockError> {
    match ops.iter().position(|op| TaperTip::of(op).is_some()) {
        Some(i) => Err(StockError::Invalid(format!("op {i}: {FIELD_TIP_REFUSAL}"))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pair_law_round_trips_and_leaves_the_old_atoms() {
        let ball = TaperTip { flat: 0.0, corner: 0.5, cot: 2.0 };
        let flat = TaperTip { flat: 0.4, corner: 0.0, cot: 2.0 };
        for t in [ball, flat] {
            let (b, cone, corner) = t.parts().expect("stated by the pair");
            assert_eq!(TaperTip::from_parts(b, cone, corner), Some(t));
        }
        assert_eq!(TaperTip { flat: 0.4, corner: 0.1, cot: 2.0 }.parts(), None, "a rounded flat is not stated yet");
        for (b, cone, corner) in [(false, None, None), (true, None, None), (false, Some(1.0), None), (false, None, Some(0.5)), (true, None, Some(0.5))] {
            assert_eq!(TaperTip::from_parts(b, cone, corner), None, "{b} {cone:?} {corner:?}");
        }
    }

    #[test]
    fn the_profile_is_the_tangent_circle_and_line() {
        // 10 degrees a side, a 1 mm ball: the circle meets the flank at
        // cos 10 = 0.98481 out and 1 - sin 10 = 0.82635 up.
        let t = TaperTip { flat: 0.0, corner: 1.0, cot: 1.0 / 10f64.to_radians().tan() };
        assert!((t.r_t() - 0.984_807_753).abs() < 1e-9 && (t.z_t() - 0.826_351_822).abs() < 1e-9);
        assert!((t.lift(0.6) - (1.0 - 0.8)).abs() < 1e-12, "on the ball");
        assert!((t.lift(2.0) - (t.z_t() + (2.0 - t.r_t()) * t.cot)).abs() < 1e-12, "on the flank");
        let (below, above) = (t.lift(t.r_t() - 1e-9), t.lift(t.r_t() + 1e-9));
        assert!((above - below).abs() < 1e-6, "continuous at the tangent circle");
        let f = TaperTip { flat: 0.5, corner: 0.0, cot: 3.0 };
        assert_eq!((f.lift(0.5), f.r_t(), f.z_t()), (0.0, 0.5, 0.0));
        assert!((f.lift(0.75) - 0.75).abs() < 1e-12);
        assert!(f.why_not(0.5).is_none() && f.why_not(0.49).is_some(), "the face fits its tool");
    }
}
