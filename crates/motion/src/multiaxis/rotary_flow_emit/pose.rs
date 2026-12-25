//! The lean's poses at a pass's ends (#7342). With a lead or lag, the
//! tool takes the pass's first cut pose in the air: the plunge (or the
//! index above it) turns the axis on the hop or clearance cylinder and
//! the plunge runs under that pose, so the first cut chord turns only by
//! the station step - never the whole lean inside one feed move that
//! starts a few microns off the part. The retract leaves under the last
//! cut pose and turns in the air on the next index. With no lean every
//! pose is the radial, as before, bit for bit.
//!
//! A machine with one rotary (`about`) leans only about the part axis:
//! the lead turns the tool about it ([`command_axis_about`]), and a lag,
//! which no turn about the axis reaches, cannot be framed. The side the
//! lead leans to is the pass's own turn about the axis, read once per
//! pass and length-weighted ([`turn_sense`]); a pass with no turn (it
//! runs along the axis) or with both (an S-curve) is refused by name,
//! never leaned to a side float noise picks chord by chord.
//!
//! Provenance: our own code (#7342); the in-air turn is #6762's rule
//! for its lead arcs ("the tool holds the pass's start pose").

use crate::cl::MoveKind;
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::super::retip::tip_of;
use super::super::rotary_flow_frame::station_radial;
use super::super::tilt::{command_axis, command_axis_about};
use super::Emitter;

/// The floor below which a pass's length-weighted turn about the axis
/// states no sense (#7342): the sine of a 0.06 degree crossing, as the
/// climb sense's floor (`rotary_flow_sense`).
const TURN_FLOOR: f64 = 1e-3;

/// The pass about to be entered: its first chord's travel (the pose the
/// plunge arrives under) and, on a one-rotary machine, its turn.
#[derive(Default)]
pub(super) struct Aim {
    first: Option<Point3>,
    turn: Option<f64>,
}

/// A pass's turn about the unit line `k`, read once over its chords
/// (`n` the unit radial at a chord's start, `t` the chord): `Ok(1.0)` or
/// `Ok(-1.0)`, the sign of the length-weighted `(n x t) . k`. `Err` says
/// why there is none: the turn is under the floor (the pass runs along
/// the axis), or the chords turning against it weigh over the floor (it
/// turns both ways about the axis).
pub(super) fn turn_sense(steps: impl IntoIterator<Item = (Point3, Point3)>, k: Point3) -> Result<f64, &'static str> {
    let (mut pos, mut neg, mut len) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (n, t) in steps {
        len += t.dot(t).sqrt();
        let s = k.dot(n.cross(t));
        if s > 0.0 { pos += s } else { neg -= s }
    }
    if !(len.is_finite() && len > 0.0 && pos.is_finite() && neg.is_finite()) || pos.max(neg) <= TURN_FLOOR * len {
        return Err("runs along the part axis, with no turn about it to lead with");
    }
    if pos.min(neg) > TURN_FLOOR * len {
        return Err("turns both ways about the part axis");
    }
    Ok(if pos > neg { 1.0 } else { -1.0 })
}

impl Emitter<'_> {
    /// The same emitter, its refusals naming `kind` (#6461).
    pub(in crate::multiaxis) fn named(mut self, kind: &'static str) -> Self {
        self.kind = kind;
        self
    }

    /// The same emitter, leaning only about the part axis when `about`
    /// (a machine with one rotary).
    pub(in crate::multiaxis) fn leaning_about(mut self, about: bool) -> Self {
        self.about = about;
        self
    }

    /// The pass `centres` is entered next: its first chord's travel is
    /// the pose the plunge arrives under.
    pub(in crate::multiaxis) fn aim(&mut self, centres: &[Point3]) -> Result<(), GenError> {
        self.aim.first = match centres {
            [a, b, ..] => Some(*b - *a),
            _ => None,
        };
        self.read_turn(centres)
    }

    /// A seam ramp's cut moves between two passes (the lap spiral's):
    /// posed with the turn of the pass it joins. A ramp runs nearly along
    /// the axis and is no pass of its own, so its turn is never read -
    /// it would refuse every ring band as running along the axis.
    pub(in crate::multiaxis) fn ramp(&mut self, centres: &[Point3]) -> Result<(), GenError> {
        if centres.len() < 2 {
            return Err(GenError::Invalid(format!("{}: a seam ramp holds fewer than two stations", self.kind)));
        }
        self.chords(centres)
    }

    /// A one-rotary lead's side for the pass `centres` (#7342): its turn
    /// about the axis, read once, or the pass refused by name.
    pub(super) fn read_turn(&mut self, centres: &[Point3]) -> Result<(), GenError> {
        if !(self.about && self.tilted()) {
            return Ok(());
        }
        let steps = centres.windows(2).filter_map(|w| station_radial(self.ax, self.basis, w[0]).map(|n| (Point3::new(n[0], n[1], n[2]), w[1] - w[0])));
        match turn_sense(steps, self.ax.dir) {
            Ok(turn) => {
                self.aim.turn = Some(turn);
                Ok(())
            }
            Err(why) => Err(GenError::invalid_at(
                format!(
                    "{}: a machine with one rotary leans the tool only about the part axis, and this pass {why} - \
                     set the tool lead to 0, or mount a machine with a second rotary",
                    self.kind
                ),
                centres.first().copied().unwrap_or(self.ax.origin),
            )),
        }
    }

    /// Whether a lead or lag leans the tool off the radial.
    pub(super) fn tilted(&self) -> bool {
        self.c.lead_deg != 0.0 || self.c.lag_deg != 0.0
    }

    /// The lean law at radial `n`, unit travel `t`: with no lean, the
    /// free law's radial on every machine, bit for bit.
    pub(super) fn lean(&self, n: Point3, t: Point3) -> Option<Point3> {
        if self.about && self.tilted() {
            command_axis_about(n, t, self.ax.dir, self.c, self.aim.turn?)
        } else {
            command_axis(n, t, self.c)
        }
    }

    /// The plunge's pose from `above` (on the cylinder) into `into`.
    /// Leaning: the first cut chord's pose, and the tool turns to it at
    /// `above` first, in the air. Else the radial along the plunge.
    pub(super) fn entry_pose(&mut self, above: Point3, into: Point3) -> Result<[f64; 3], GenError> {
        let aim = self.aim.first.take();
        let Some(t) = aim.filter(|_| self.tilted()) else {
            return self.cut_pose(into, into - above);
        };
        let pose = self.cut_pose(into, t)?;
        if self.held != Some(pose) {
            let tip = tip_of(above, Some(pose), self.r);
            let b = self.b()?;
            b.set_axis(Some(pose));
            b.push(MoveKind::Rapid, tip, None);
        }
        Ok(pose)
    }

    /// The retract's pose from `last` up to `top`: leaning, the last
    /// cut pose held; else the radial along the retract.
    pub(super) fn exit_pose(&self, top: Point3, last: Point3) -> Result<[f64; 3], GenError> {
        match self.held.filter(|_| self.tilted()) {
            Some(pose) => Ok(pose),
            None => self.cut_pose(top, top - last),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chords round, along and across the axis `+X` at the radial `+Y`.
    fn steps(ts: &[(f64, f64, f64)]) -> Vec<(Point3, Point3)> {
        ts.iter().map(|&(x, y, z)| (Point3::new(0.0, 1.0, 0.0), Point3::new(x, y, z))).collect()
    }

    #[test]
    fn the_turn_is_read_once_length_weighted_with_a_floor() {
        let k = Point3::new(1.0, 0.0, 0.0);
        assert_eq!(turn_sense(steps(&[(0.0, 0.0, 1.0), (0.5, 0.0, 1.0)]), k), Ok(1.0));
        assert_eq!(turn_sense(steps(&[(0.0, 0.0, -1.0), (0.5, 0.0, -1.0)]), k), Ok(-1.0));
        // A pass round the part with float dust against it keeps its side.
        assert_eq!(turn_sense(steps(&[(0.0, 0.0, 1.0), (1.0, 0.0, -1e-12)]), k), Ok(1.0));
        // Along the axis with a wobble under the floor: no side.
        let along = turn_sense(steps(&[(1.0, 0.0, 1e-7), (1.0, 0.0, -2e-7), (1.0, 0.0, 3e-7)]), k);
        assert!(along.is_err_and(|e| e.contains("runs along the part axis")), "{along:?}");
        // An S-curve: each way weighs over the floor.
        let both = turn_sense(steps(&[(1.0, 0.0, 0.3), (1.0, 0.0, -0.3)]), k);
        assert!(both.is_err_and(|e| e.contains("turns both ways")), "{both:?}");
        assert!(turn_sense(Vec::new(), k).is_err(), "no chord, no turn");
    }
}
