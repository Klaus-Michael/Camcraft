//! The column engine's tapered-tip atom (#3371): a flat- or ball-tip
//! tapered mill swept along a chord or an XY arc, the lowest steel above
//! every column found exactly - the bull nose's search (`dexel_bull`) on
//! the tip's profile (`taper_tip`). Split beside `dexel.rs` by the
//! 400-line law.
//!
//! Provenance: the profile of `taper_tip` (a convex nondecreasing
//! function of the distance from the axis), the composition law of
//! elementary convex analysis (a convex nondecreasing map of a convex
//! function is convex), and the reach and golden-section laws of
//! `dexel` and `dexel_bull`. Nothing from vendor binaries.
//!
//! ## The law here
//!
//! - **The bottom is convex in the move parameter.** Above a cell
//!   centre at distance `rho(t)` from the axis the lowest steel sits at
//!   `z(t) + lift(rho(t))`: `rho(t)` is convex, `lift` convex and
//!   nondecreasing, `z(t)` linear. Its minimum is a window end, the
//!   XY-nearest instant, a profile edge's window end, or the one
//!   interior stationary point a golden section finds.
//! - **Never an over-claim.** Every value is a real evaluation, so a
//!   column is lowered to at most the true bottom (`cut_bull`'s law).

use super::dexel::{reach, Dexel};
use super::dexel_arc::Atom;
use super::dexel_bull::golden;
use super::taper_tip::TaperTip;

use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

impl Dexel {
    /// The tapered-tip atom: a tool of radius `r` with `tip`, its TIP
    /// travelling the straight, Z-linear chord `a -> b`. Non-finite or
    /// nonsense numbers cut nothing (the `cut_chord` gate: validation
    /// lives upstream, in `check_ops`).
    pub fn cut_tip(&mut self, a: Point3, b: Point3, r: f64, tip: TaperTip) {
        if !(a.is_finite() && b.is_finite()) || tip.why_not(r).is_some() || r < 0.0 {
            return;
        }
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let dd = dx * dx + dy * dy;
        let k = b.z - a.z;
        let fx = |v: f64| ((v - self.x0) / self.cell).floor();
        let fy = |v: f64| ((v - self.y0) / self.cell).floor();
        let lo_x = fx(a.x.min(b.x) - r).max(0.0) as usize;
        let hi_x = fx(a.x.max(b.x) + r).clamp(0.0, self.nx as f64 - 1.0) as usize;
        let lo_y = fy(a.y.min(b.y) - r).max(0.0) as usize;
        let hi_y = fy(a.y.max(b.y) + r).clamp(0.0, self.ny as f64 - 1.0) as usize;
        if lo_x >= self.nx || lo_y >= self.ny {
            return;
        }
        for iy in lo_y..=hi_y {
            for ix in lo_x..=hi_x {
                let q = self.center(ix, iy);
                let (wx, wy) = (q.x - a.x, q.y - a.y);
                let Some((t0, t1)) = reach(wx, wy, dx, dy, r) else {
                    continue;
                };
                let f = |t: f64| a.z + k * t + tip.lift((wx - dx * t).hypot(wy - dy * t));
                let t_c = if dd > f64::EPSILON { (wx * dx + wy * dy) / dd } else { 0.0 };
                let mut cut = f(t0).min(f(t1)).min(f(t_c.clamp(t0, t1)));
                // A plunge's bottom is linear (ends suffice); a level
                // move's is least where rho is (t_c, above).
                if dd > f64::EPSILON && k != 0.0 {
                    for e in tip.edges().into_iter().filter(|e| *e > 0.0) {
                        if let Some((e0, e1)) = reach(wx, wy, dx, dy, e) {
                            cut = cut.min(f(e0.clamp(t0, t1))).min(f(e1.clamp(t0, t1)));
                        }
                    }
                    cut = cut.min(golden(&f, t0, t1));
                }
                self.lower(ix + iy * self.nx, cut);
            }
        }
    }

    /// Tapered-tip version of `subtract`: moves carry TIP positions (no
    /// lift, the cone's convention); XY arcs sweep the true arc
    /// (`dexel_arc`), XZ / YZ arcs their own 3-D chords.
    pub fn subtract_tip(&mut self, m: &Move, r: f64, tip: TaperTip, chord_tol: f64) {
        if m.kind == MoveKind::Rapid || !m.is_finite() {
            return;
        }
        match m.arc {
            None => self.cut_tip(m.from, m.to, r, tip),
            Some(arc) if !arc.plane.is_xy() => {
                for (a, b) in super::arc_true::arc_chords3(m, chord_tol) {
                    self.cut_tip(a, b, r, tip);
                }
            }
            Some(arc) => self.cut_xy_arc(m, arc, r, Atom::Tip(tip)),
        }
    }
}
