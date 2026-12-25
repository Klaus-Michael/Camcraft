// Provenance: clean-room branch filter and tie-break of docs/decisions/4597-rotary-chain-solver.md
// section 3.4 over the closed-form candidates of `orient` and the forward chain of `position`.

//! `ChainSolver`: one pose of a two-rotary chain, with rotary and linear travel in the branch
//! filter and a stated tie-break (#4597).
//!
//! Tie-break, in order: the smallest weighted joint motion from the modal pose; then (within
//! 1e-9) the tilt sign of the preferred branch, else of the modal pose; the smaller absolute tilt
//! angle; the positive tilt angle; the smaller absolute turn angle.

use super::chain::RotaryChain;
use super::math::{cross, dot, norm, normalize_finite};
use super::orient::{orient_candidates, tool_axis_in_part};
use super::position::{machine_xyz, tip_from_xyz};
use super::types::KinematicsError;

/// Turns of 360° tried on each side of the base angle for a limited axis.
const MAX_TURNS: i32 = 4;
/// Travel bounds are met within this (deg).
const TRAVEL_EPS_DEG: f64 = 1e-9;
/// Linear bounds are met within this (mm).
const LINEAR_EPS_MM: f64 = 1e-9;
/// Costs within this count as a tie (deg).
const TIE_EPS: f64 = 1e-9;
/// A pole pose's tool axis meets the pole tolerance within this (rad).
const POLE_AXIS_EPS_RAD: f64 = 1e-12;

/// A solved machine pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChainPose {
    /// Machine X/Y/Z minus the work datum (mm); see `position` for the controlled point.
    pub xyz: [f64; 3],
    /// Command angles of the two rotaries, in chain order (deg).
    pub angles: [f64; 2],
    /// True when the pose sits at the pole and the turn rotary kept its hold angle.
    pub at_pole: bool,
}

/// A solver that keeps the modal pose between calls.
#[derive(Clone, Debug)]
pub struct ChainSolver {
    chain: RotaryChain,
    modal: Option<[f64; 2]>,
    preferred_tilt_sign: Option<f64>,
}

pub(crate) fn wrap_deg(d: f64) -> f64 {
    let r = d.rem_euclid(360.0);
    if r > 180.0 { r - 360.0 } else { r }
}

fn unwrap_near(d: f64, reference: f64) -> f64 {
    reference + wrap_deg(d - reference)
}

/// Command turns of `base` inside `travel`, or the unwrapped value for a continuous axis.
fn turns(base: f64, travel: Option<(f64, f64)>, reference: Option<f64>) -> Vec<f64> {
    match travel {
        None => vec![reference.map_or(base, |r| unwrap_near(base, r))],
        Some((lo, hi)) => (-MAX_TURNS..=MAX_TURNS)
            .map(|k| base + 360.0 * f64::from(k))
            .filter(|c| *c >= lo - TRAVEL_EPS_DEG && *c <= hi + TRAVEL_EPS_DEG)
            .collect(),
    }
}

impl ChainSolver {
    /// A solver for a validated chain, with no modal pose.
    #[must_use]
    pub fn new(chain: RotaryChain) -> Self {
        Self { chain, modal: None, preferred_tilt_sign: None }
    }

    /// The chain.
    #[must_use]
    pub fn chain(&self) -> &RotaryChain {
        &self.chain
    }

    /// The modal command angles, if a pose was solved or set.
    #[must_use]
    pub fn modal(&self) -> Option<[f64; 2]> {
        self.modal
    }

    /// Sets the modal command angles (for example the angles at the start of a section).
    pub fn set_modal(&mut self, angles: [f64; 2]) {
        self.modal = Some(angles);
    }

    /// States the preferred sign of the tilt angle for ties (`+1.0` or `-1.0`), or none.
    pub fn set_preferred_tilt_sign(&mut self, sign: Option<f64>) {
        self.preferred_tilt_sign = sign.map(f64::signum);
    }

    pub(crate) fn phi_of(&self, i: usize, command_deg: f64) -> f64 {
        let r = &self.chain.rotaries[i];
        (r.factor * (command_deg - r.zero_offset_deg)).to_radians()
    }

    pub(crate) fn command_of(&self, i: usize, phi_rad: f64) -> f64 {
        let r = &self.chain.rotaries[i];
        wrap_deg(r.zero_offset_deg + r.factor * phi_rad.to_degrees())
    }

    /// Solves the machine pose for part tool tip `tip`, part tool axis `axis` and tool length
    /// `tool_length` (mm). Updates the modal pose.
    pub fn solve_pose(
        &mut self,
        tip: [f64; 3],
        axis: [f64; 3],
        tool_length: f64,
    ) -> Result<ChainPose, KinematicsError> {
        if !tip.iter().all(|x| x.is_finite()) {
            return Err(KinematicsError::NonFiniteInput { field: "part tip" });
        }
        if !tool_length.is_finite() {
            return Err(KinematicsError::NonFiniteInput { field: "tool length" });
        }
        if tool_length < 0.0 {
            return Err(KinematicsError::InvalidConfig {
                message: format!("tool length {tool_length} mm must not be negative"),
            });
        }
        let u = normalize_finite(axis, "part tool axis")?;
        let turn = self.chain.turn_index();
        let tilt = 1 - turn;
        // At the pole the turn is free: it keeps the modal angle, or the nearest angle in travel.
        // The tilt is solved for that held turn. A pose that still misses the pole tolerance (the
        // tilt cannot correct a miss along its own axis) is refused in the loop below.
        let hold_cmd = self.modal.map_or(0.0, |m| m[turn]);
        let hold_cmd = self.chain.rotaries[turn].travel.map_or(hold_cmd, |(lo, hi)| hold_cmd.clamp(lo, hi));
        let cands = orient_candidates(&self.chain, u, self.phi_of(turn, hold_cmd))?;

        let reference = self.modal.unwrap_or([0.0, 0.0]);
        let mut best: Option<(ChainPose, f64)> = None;
        let mut rotary_err: Option<KinematicsError> = None;
        let mut linear_err: Option<KinematicsError> = None;
        let mut pole_err: Option<KinematicsError> = None;
        // A held turn moved into travel can leave a tool axis that no tilt brings within the pole
        // tolerance. Such a pose is refused, never posted.
        let pole_allowed = self.chain.pole_sin_tol.asin() + POLE_AXIS_EPS_RAD;

        for cand in &cands {
            let mut per_axis: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
            for i in 0..2 {
                let r = &self.chain.rotaries[i];
                per_axis[i] = if cand.at_pole && i == turn {
                    vec![hold_cmd]
                } else {
                    turns(self.command_of(i, cand.phi[i]), r.travel, self.modal.map(|m| m[i]))
                };
                if per_axis[i].is_empty() && rotary_err.is_none() {
                    let base = self.command_of(i, cand.phi[i]);
                    let (lo, hi) = r.travel.unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
                    rotary_err = Some(KinematicsError::TravelLimitExceeded {
                        axis_name: r.letter.clone(),
                        required_deg: base,
                        min_deg: lo,
                        max_deg: hi,
                        hint: "no turn of this branch fits the rotary travel".to_owned(),
                    });
                }
            }
            for &c0 in &per_axis[0] {
                for &c1 in &per_axis[1] {
                    let angles = [c0, c1];
                    let phi = [self.phi_of(0, c0), self.phi_of(1, c1)];
                    if cand.at_pole {
                        let got = tool_axis_in_part(&self.chain, phi);
                        let miss = norm(cross(got, u)).atan2(dot(got, u));
                        if miss.is_nan() || miss > pole_allowed {
                            pole_err.get_or_insert(KinematicsError::UnreachableOrientation {
                                axis_name: self.chain.rotaries[turn].letter.clone(),
                                reason: format!(
                                    "at the pole the held angle {:.6} deg leaves the tool axis \
                                     {miss:.9} rad from the target, above the pole tolerance \
                                     {pole_allowed:.9} rad",
                                    angles[turn]
                                ),
                            });
                            continue;
                        }
                    }
                    let xyz = machine_xyz(&self.chain, phi, tip, tool_length);
                    if let Some(err) = self.linear_problem(xyz) {
                        linear_err.get_or_insert(err);
                        continue;
                    }
                    let cost = self.chain.weights[0] * (c0 - reference[0]).abs()
                        + self.chain.weights[1] * (c1 - reference[1]).abs();
                    let pose = ChainPose { xyz, angles, at_pole: cand.at_pole };
                    let better = match &best {
                        None => true,
                        Some((b, bc)) => {
                            if cost < bc - TIE_EPS {
                                true
                            } else if cost > bc + TIE_EPS {
                                false
                            } else {
                                self.tie_prefers(&pose, b, tilt, turn)
                            }
                        }
                    };
                    if better {
                        best = Some((pose, cost));
                    }
                }
            }
        }

        match best {
            Some((pose, _)) => {
                self.modal = Some(pose.angles);
                Ok(pose)
            }
            None => Err(linear_err.or(rotary_err).or(pole_err).unwrap_or(KinematicsError::UnreachableOrientation {
                axis_name: self.chain.rotaries[tilt].letter.clone(),
                reason: "no solution of the tool axis".to_owned(),
            })),
        }
    }

    pub(crate) fn linear_problem(&self, xyz: [f64; 3]) -> Option<KinematicsError> {
        if !xyz.iter().all(|v| v.is_finite()) {
            return Some(KinematicsError::NonFiniteInput { field: "machine xyz" });
        }
        for (k, name) in ["X", "Y", "Z"].iter().enumerate() {
            if let Some((lo, hi)) = self.chain.linear_travel[k]
                && (xyz[k] < lo - LINEAR_EPS_MM || xyz[k] > hi + LINEAR_EPS_MM)
            {
                return Some(KinematicsError::LinearTravel {
                    axis: (*name).to_owned(),
                    needs: xyz[k],
                    min: lo,
                    max: hi,
                });
            }
        }
        None
    }

    /// True when `a` wins a tie against `b`.
    fn tie_prefers(&self, a: &ChainPose, b: &ChainPose, tilt: usize, turn: usize) -> bool {
        let sign = self.preferred_tilt_sign.or_else(|| {
            self.modal.and_then(|m| (m[tilt].abs() > TIE_EPS).then(|| m[tilt].signum()))
        });
        if let Some(s) = sign {
            let am = a.angles[tilt] * s > 0.0;
            let bm = b.angles[tilt] * s > 0.0;
            if am != bm {
                return am;
            }
        }
        let (at, bt) = (a.angles[tilt].abs(), b.angles[tilt].abs());
        if (at - bt).abs() > TIE_EPS {
            return at < bt;
        }
        let (ap, bp) = (a.angles[tilt] > 0.0, b.angles[tilt] > 0.0);
        if ap != bp {
            return ap;
        }
        a.angles[turn].abs() < b.angles[turn].abs() - TIE_EPS
    }

    /// The part-frame tool tip and tool axis of a machine pose (the forward chain).
    #[must_use]
    pub fn forward(&self, pose: &ChainPose, tool_length: f64) -> ([f64; 3], [f64; 3]) {
        let phi = [self.phi_of(0, pose.angles[0]), self.phi_of(1, pose.angles[1])];
        (
            tip_from_xyz(&self.chain, phi, pose.xyz, tool_length),
            tool_axis_in_part(&self.chain, phi),
        )
    }
}
