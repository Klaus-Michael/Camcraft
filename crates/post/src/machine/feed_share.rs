//! #6981: a feed move's share of each axis, and the largest feed the move
//! may be commanded at under the machine's per-axis feed limits.
//!
//! A straight move at commanded feed `F` along `(dx, dy, dz)` of length
//! `L` drives axis `k` at `F |dk| / L`. The move is inside axis `k`'s
//! stated maximum `Fk` exactly when `F |dk| / L <= Fk`, so the largest
//! feed it may be commanded at is the least of `Fk L / |dk|` over the
//! axes it drives. A pure plunge is held to the Z maximum, a pure X move
//! to the X maximum; a 1:10 slope on a router with X 4000 and Z 1500
//! mm/min may feed about 4020 (X binds), where the slowest-axis rule
//! ([`Machine::feed_ceiling`]) held every move that moves Z at all to
//! 1500.
//!
//! An arc (and a helix, an arc whose endpoints differ along the plane's
//! normal) turns its in-plane velocity through the sweep: each in-plane
//! axis is bounded by the whole in-plane speed `F a / L` (`a` the
//! in-plane arc length, `L` the helical length), the normal axis runs
//! at `F |dw| / L` throughout. The in-plane bound is exact when the
//! sweep passes the axis's direction and conservative otherwise. A
//! degenerate arc is judged by the slowest-axis rule over the axes it
//! names, never by a chord that could hide an axis.
//!
//! The shares are read in the path's own coordinates, so they are the
//! machine axes' shares only where those coordinates ARE the machine's
//! linear X, Y, Z slides: on a mill ([`Kind::Mill`]), with the tool
//! upright and no C turning. Every other kind keeps the slowest-axis
//! rule (a lathe lays its radius on the +Y meridian, its X slide, and
//! threads in XY half turns about the spindle; a mill-turn turns the
//! same way), and so does a path with any leaning or C-turning move
//! ([`path_posed`]) and a path its caller says is not on the slides (a
//! part turned in a mill spindle): [`feed_problem_in`].
//!
//! This judges the AXIS limits only. The plunge, ramp and helix feeds an
//! operation states for the cutter's sake are the generator's and are
//! not read or changed here.
//!
//! Provenance: general machine-tool kinematics (a coordinated move's
//! axis velocities are the path velocity's components); our own code.

use super::{Kind, Machine, kind};
use crate::cl::{ArcPlane, Move};

/// The binding limit of one move: the axis (0=X, 1=Y, 2=Z), its stated
/// maximum feed, and the largest feed the move may be commanded at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveFeedCeiling {
    pub axis: usize,
    pub axis_max: f64,
    pub feed: f64,
}

/// The fraction of the commanded feed this move drives each of X, Y, Z
/// at: the direction cosines of a straight move, the in-plane and
/// normal shares of an arc (module doc). Every share is in `[0, 1]`; a
/// zero-length straight move drives nothing.
#[must_use]
pub fn axis_shares(mv: &Move) -> [f64; 3] {
    let d = chord(mv);
    let moved = d.map(|x| if x.abs() > 0.0 { 1.0 } else { 0.0 });
    if let Some(arc) = mv.arc {
        let (u, v, w) = plane_axes(arc.plane);
        let (r, sweep) = arc.radius_sweep(mv.from, mv.to);
        let a = r * sweep;
        let dw = d[w].abs();
        let l = a.hypot(dw);
        let mut s = [0.0; 3];
        if a > 0.0 && l.is_finite() && l > 0.0 {
            s[u] = a / l;
            s[v] = a / l;
            s[w] = dw / l;
        } else {
            // Degenerate: every axis the arc names counts in full.
            s[u] = 1.0;
            s[v] = 1.0;
            s[w] = moved[w];
        }
        return s;
    }
    // `hypot`: a move too short to square is still a move (review of 723b20cd3).
    let l = d[0].hypot(d[1]).hypot(d[2]);
    if !l.is_finite() {
        return moved;
    }
    if l <= 0.0 {
        return [0.0; 3];
    }
    d.map(|x| x.abs() / l)
}

fn chord(mv: &Move) -> [f64; 3] {
    [
        mv.to.x - mv.from.x,
        mv.to.y - mv.from.y,
        mv.to.z - mv.from.z,
    ]
}

/// The axis indices of a plane's `(u, v, w)` frame ([`ArcPlane::uvw`]).
fn plane_axes(p: ArcPlane) -> (usize, usize, usize) {
    match p {
        ArcPlane::Xy => (0, 1, 2),
        ArcPlane::Xz => (2, 0, 1),
        ArcPlane::Yz => (1, 2, 0),
    }
}

impl Machine {
    /// The largest feed a move with these [`axis_shares`] may be
    /// commanded at so that no axis exceeds its own stated maximum, and
    /// the axis that binds. `None` when no driven axis states a feed.
    #[must_use]
    pub fn move_feed_ceiling(&self, share: [f64; 3]) -> Option<MoveFeedCeiling> {
        let mut best: Option<MoveFeedCeiling> = None;
        for (k, s) in share.iter().enumerate() {
            if s.is_nan() || *s <= 0.0 {
                continue;
            }
            let Some(fk) = self.axis(k).and_then(|a| a.feed) else {
                continue;
            };
            let feed = fk / s.min(1.0);
            if best.is_none_or(|b| feed < b.feed) {
                best = Some(MoveFeedCeiling {
                    axis: k,
                    axis_max: fk,
                    feed,
                });
            }
        }
        best
    }
}

/// Does any move of the path lean the tool or turn C? Then the rotaries
/// move during the path: a move that ENDS upright still turns from the
/// pose before it (a 4th-axis turn timed over the move), or runs on a
/// turned platter (a non-RTCP trunnion section), so no move of that path
/// is judged per axis.
#[must_use]
pub fn path_posed(moves: &[Move]) -> bool {
    moves.iter().any(posed)
}

/// Whether a machine's program X, Y, Z are its linear X, Y, Z slides: a
/// mill (declared, or a file of X, Y and Z). Every other kind keeps the
/// slowest-axis rule (review of 723b20cd3: a lathe's meridian).
fn on_slides(machine: &Machine) -> bool {
    kind(Some(machine)) == Kind::Mill
}

fn posed(mv: &Move) -> bool {
    mv.rotary.is_some() || mv.axis.is_some_and(|a| !crate::cl::is_vertical(&a))
}

/// The feed finding of move `i` alone (without the operation's name), or
/// `None` when the move states no feed or every axis stays within its own
/// maximum. A path's caller uses [`feed_problem_in`].
#[must_use]
pub fn feed_problem(machine: &Machine, i: usize, mv: &Move) -> Option<String> {
    feed_problem_in(machine, i, mv, false)
}

/// The feed finding of move `i` of a path; `slowest` (the caller's word:
/// the path has a posed move, [`path_posed`], or its X, Y, Z are not the
/// machine's slides) keeps the slowest-axis rule for every move of it.
///
/// The per-axis rule is a mill's alone (`on_slides`). A leaning move
/// (tool axis off vertical) or a C-axis move states its ends in the PART
/// frame, which the rotaries turn against the machine's linear axes, and
/// a lathe's or a mill-turn's turning path is laid on the spindle's
/// meridian: their shares are not the machine axes' shares. Those keep
/// the slowest-axis rule and its wording ([`Machine::feed_ceiling`] over
/// the chord), word for word as before #6981. Otherwise a move along one
/// axis names that axis's limit, and a move that shares its feed names
/// the axis speed and the move's largest feed. A feed that is not a
/// number is refused under either rule.
#[must_use]
pub fn feed_problem_in(machine: &Machine, i: usize, mv: &Move, slowest: bool) -> Option<String> {
    let feed = mv.feed?;
    if slowest || posed(mv) || !on_slides(machine) {
        let ceil = machine.feed_ceiling(chord(mv))?;
        if feed <= ceil {
            return None;
        }
        let name = super::slowest_axis(&machine.axes, ceil);
        return Some(format!("move {i} feeds {feed:.0} mm/min, {name} tops out at {ceil:.0}"));
    }
    let share = axis_shares(mv);
    let c = machine.move_feed_ceiling(share)?;
    if feed <= c.feed {
        return None;
    }
    let name = machine.axis(c.axis).map_or("an axis", |a| a.name.as_str());
    let max = c.axis_max;
    if c.feed <= max {
        return Some(format!(
            "move {i} feeds {feed:.0} mm/min, {name} tops out at {max:.0}"
        ));
    }
    let at = feed * share[c.axis];
    let most = c.feed;
    Some(format!(
        "move {i} feeds {feed:.0} mm/min, which drives {name} at {at:.0}; {name} tops out at {max:.0}, \
         so this move may feed at most {most:.0}"
    ))
}
