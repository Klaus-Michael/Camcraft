// Provenance: clean-room closed-form interior proof of a move (docs/decisions/4597-rotary-chain-solver.md
// 3.4-3.6): sinusoid extremes on a great-circle arc, the subproblem-2 tilt relation of Murray, Li and
// Sastry (1994, ch. 3), and the monotone-azimuth argument for orthogonal chains.

//! One move of a two-rotary chain, proven in closed form (#4597 stage 2).
//!
//! The tool axis moves on the great-circle arc `u(φ) = a cos φ + b sin φ`, `φ ∈ [0, Φ]`.
//! Let `k` be the turn axis (the pole), `w` the tilt axis and `s` the spindle. In each class the
//! tilt angle `t` (physical tilt = `sgn · t`) solves `k · R(w, t) s = k · u(φ)`:
//! `c0 + r cos(t − δ) = g(φ)`, with `g(φ) = (k·a) cos φ + (k·b) sin φ`. So along one branch
//! `t(φ) = t(0) + σ (acos h(φ) − acos h(0))`, `h = (g − c0) / r`: no ±π wrap can fall inside a
//! move, and the range of `t` follows from the range of `g`, which is closed form.
//! The two branches meet where `h = 1` (the pole for a reachable pole): an arc through the pole
//! continues on the other branch with the turn held, which is the continuous joint curve.

use std::f64::consts::PI;

use super::chain::LayoutClass;
use super::chain_solve::{wrap_deg, ChainPose, ChainSolver};
use super::math::{cross, dot, norm, normalize_finite, scale, sub};
use super::orient::{orient_candidates, tool_axis_in_part};
use super::position::machine_xyz;
use super::types::KinematicsError;

/// Dot products under this count as zero for the orthogonal-chain test.
const ORTHO_TOL: f64 = 1e-9;

/// Limits for the interior of a move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveLimits {
    /// An arc closer than this to the pole passes through it (deg): the turn is held. The tool
    /// axis error is at most this angle; use the operation's angular tolerance.
    pub pole_tol_deg: f64,
    /// An arc closer than this to the pole (but not through it) is judged for the turn rate (deg).
    pub pole_cone_deg: f64,
    /// Rotary rate ceilings, chain order (deg/min); `None` = unstated, which refuses a pole pass.
    pub rate_deg_min: [Option<f64>; 2],
}

/// One move in the part frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveInput {
    /// Index of the move, for messages.
    pub index: usize,
    /// Tool tip at the end of the move (part frame, mm).
    pub to_tip: [f64; 3],
    /// Tool axis at the start of the move (part frame).
    pub from_axis: [f64; 3],
    /// Tool axis at the end (part frame).
    pub to_axis: [f64; 3],
    /// Tool tip path length of the move (mm).
    pub tip_length: f64,
    /// Programmed feed (mm/min); `None` for a rapid.
    pub feed: Option<f64>,
    /// Tool length (mm).
    pub tool_length: f64,
}

/// What the closed-form proof found for one move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveSolution {
    /// The end pose on the continuous joint curve.
    pub end: ChainPose,
    /// Range of the tilt command along the move (deg).
    pub tilt_range: (f64, f64),
    /// Change of the turn command along the move (deg).
    pub turn_delta: f64,
    /// Smallest angle from the arc to the pole (deg).
    pub pole_clearance_deg: f64,
    /// True when the arc passes through the pole and the tilt changes branch through zero.
    pub through_pole: bool,
}

fn wrap_pi(x: f64) -> f64 {
    let r = (x + PI).rem_euclid(2.0 * PI) - PI;
    if r <= -PI { r + 2.0 * PI } else { r }
}

/// Range of `g(φ) = ka cos φ + kb sin φ` on `[0, Φ]`, and the `φ` of its maximum.
fn sinusoid_range(ka: f64, kb: f64, big_phi: f64) -> (f64, f64, f64) {
    let g = |p: f64| ka * p.cos() + kb * p.sin();
    let lo0 = g(0.0).min(g(big_phi));
    let (mut hi, mut at) = if g(0.0) >= g(big_phi) { (g(0.0), 0.0) } else { (g(big_phi), big_phi) };
    let mut lo = lo0;
    let crit = kb.atan2(ka);
    for c in [crit, crit + PI, crit - PI, crit + 2.0 * PI] {
        if c > 0.0 && c < big_phi {
            lo = lo.min(g(c));
            if g(c) > hi {
                hi = g(c);
                at = c;
            }
        }
    }
    (lo, hi, at)
}

fn finite_input(mv: &MoveInput, lim: &MoveLimits, start: &ChainPose) -> Result<(), KinematicsError> {
    let bad = |field: &'static str| Err(KinematicsError::NonFiniteInput { field });
    if !mv.to_tip.iter().all(|v| v.is_finite()) {
        return bad("move end tip");
    }
    if !start.angles.iter().chain(start.xyz.iter()).all(|v| v.is_finite()) {
        return bad("move start pose");
    }
    if !mv.tool_length.is_finite() || !mv.tip_length.is_finite() {
        return bad("move lengths");
    }
    if mv.feed.is_some_and(|f| !f.is_finite()) {
        return bad("move feed");
    }
    let invalid = |message: String| Err(KinematicsError::InvalidConfig { message });
    if mv.tool_length < 0.0 || mv.tip_length < 0.0 || mv.feed.is_some_and(|f| f <= 0.0) {
        return invalid(format!("move {}: lengths must be >= 0 and the feed > 0", mv.index));
    }
    let tol_ok = lim.pole_tol_deg.is_finite() && lim.pole_tol_deg > 0.0;
    let cone_ok = lim.pole_cone_deg.is_finite() && lim.pole_cone_deg >= lim.pole_tol_deg;
    let rates_ok = lim.rate_deg_min.iter().flatten().all(|r| r.is_finite() && *r > 0.0);
    if !(tol_ok && cone_ok && rates_ok) {
        return invalid(format!("move limits {lim:?}: tolerances must be finite, positive and ordered"));
    }
    Ok(())
}

impl ChainSolver {
    /// Solves `mv` from the pose `start` along the continuous joint curve, and proves its
    /// interior: tilt travel, pole passage and pole rate. Updates the modal pose.
    pub fn solve_move(
        &mut self,
        start: &ChainPose,
        mv: &MoveInput,
        lim: &MoveLimits,
    ) -> Result<MoveSolution, KinematicsError> {
        let sol = self.prove_move(start, mv, lim)?;
        self.set_modal(sol.end.angles);
        Ok(sol)
    }

    /// Checks that `end` is the continuous end of `mv` from `start`; a jump to another branch
    /// inside a cut is refused with `BranchChange`.
    pub fn check_move(
        &self,
        start: &ChainPose,
        end: &ChainPose,
        mv: &MoveInput,
        lim: &MoveLimits,
    ) -> Result<MoveSolution, KinematicsError> {
        let sol = self.prove_move(start, mv, lim)?;
        for i in 0..2 {
            if (sol.end.angles[i] - end.angles[i]).abs() > 1e-6 {
                return Err(KinematicsError::BranchChange {
                    move_index: mv.index,
                    axis: self.chain().rotaries[i].letter.clone(),
                    from_deg: sol.end.angles[i],
                    to_deg: end.angles[i],
                });
            }
        }
        Ok(sol)
    }

    fn prove_move(
        &self,
        start: &ChainPose,
        mv: &MoveInput,
        lim: &MoveLimits,
    ) -> Result<MoveSolution, KinematicsError> {
        let chain = self.chain();
        let turn = chain.turn_index();
        let tilt = 1 - turn;
        let k = chain.rotaries[turn].axis;
        let w = chain.rotaries[tilt].axis;
        let s = chain.spindle_axis;
        let sgn = if chain.class == LayoutClass::TableTable { -1.0 } else { 1.0 };
        let shape = |message: String| KinematicsError::SegmentShape { move_index: mv.index, message };
        finite_input(mv, lim, start)?;

        let a = normalize_finite(mv.from_axis, "move start axis")?;
        let u1 = normalize_finite(mv.to_axis, "move end axis")?;
        let cos_big = dot(a, u1).clamp(-1.0, 1.0);
        let big_phi = norm(cross(a, u1)).atan2(cos_big);
        if big_phi > PI - 1e-6 {
            return Err(shape("the tool axis turns by 180 degrees in one move; split the move".into()));
        }
        let start_phi = [self.phi_of(0, start.angles[0]), self.phi_of(1, start.angles[1])];
        let start_axis = tool_axis_in_part(chain, start_phi);
        if norm(cross(start_axis, a)) > 1e-6 || dot(start_axis, a) < 0.0 {
            return Err(shape("the start pose does not give the move's start tool axis".into()));
        }
        let b = if big_phi > 1e-12 {
            let raw = sub(u1, scale(a, cos_big));
            scale(raw, 1.0 / norm(raw))
        } else {
            [0.0; 3]
        };

        // The tilt relation c0 + r cos(t − δ) = g.
        let c0 = dot(k, w) * dot(w, s);
        let c1 = dot(k, s) - c0;
        let c2 = dot(k, cross(w, s));
        let r = c1.hypot(c2);
        let delta = c2.atan2(c1);
        let (g_lo, g_hi, phi_at_hi) = sinusoid_range(dot(k, a), dot(k, b), big_phi);
        let pole_clearance = g_hi.clamp(-1.0, 1.0).acos();
        if (-g_lo).clamp(-1.0, 1.0).acos() <= lim.pole_tol_deg.to_radians() {
            return Err(shape("the tool axis passes the anti-pole of the turn axis".into()));
        }
        let h = |g: f64| (g - c0) / r;
        let (h_lo, h_hi) = (h(g_lo), h(g_hi));
        if h_hi > 1.0 + 1e-9 || h_lo < -1.0 - 1e-9 {
            return Err(KinematicsError::UnreachableOrientation {
                axis_name: chain.rotaries[tilt].letter.clone(),
                reason: format!("move {}: the tool axis leaves the reachable cone inside the move", mv.index),
            });
        }
        let acos_h = |x: f64| x.clamp(-1.0, 1.0).acos();
        // Through the pole only when its nearest point is strictly inside the arc: an end beside
        // the pole stays on its branch, and the turn there is judged for its rate.
        let tol_rad = lim.pole_tol_deg.to_radians();
        let near = |v: [f64; 3]| dot(k, v).clamp(-1.0, 1.0).acos() <= tol_rad;
        let (start_near, end_near) = (near(a), near(u1));
        let through = r > 0.0
            && (c0 + r) >= 1.0 - 1e-12
            && pole_clearance <= tol_rad
            && phi_at_hi > 0.0
            && phi_at_hi < big_phi
            && !start_near
            && !end_near;

        // Start on the branch: σ = sign of (t − δ).
        let t0 = sgn * self.phi_of(tilt, start.angles[tilt]);
        let alpha0 = wrap_pi(t0 - delta);
        let h0 = h(dot(k, a));
        let h1 = h(dot(k, u1));
        let sigmas: Vec<f64> = if start_near || end_near || alpha0.abs() < 1e-9 || (PI - alpha0.abs()) < 1e-9 {
            vec![1.0, -1.0]
        } else {
            vec![alpha0.signum()]
        };

        let orthogonal = dot(k, w).abs() < ORTHO_TOL && dot(w, s).abs() < ORTHO_TOL;
        let mut best: Option<(MoveSolution, f64)> = None;
        for sigma in sigmas {
            let (t_end, t_lo, t_hi) = if through {
                let t_pole = t0 - sigma * acos_h(h0);
                let t_end = t_pole - sigma * acos_h(h1);
                (t_end, t0.min(t_pole).min(t_end), t0.max(t_pole).max(t_end))
            } else {
                let t_end = t0 + sigma * (acos_h(h1) - acos_h(h0));
                let ta = t0 + sigma * (acos_h(h_hi) - acos_h(h0));
                let tb = t0 + sigma * (acos_h(h_lo) - acos_h(h0));
                (t_end, ta.min(tb).min(t0).min(t_end), ta.max(tb).max(t0).max(t_end))
            };
            let factor = chain.rotaries[tilt].factor;
            let to_cmd = |t: f64| start.angles[tilt] + factor * sgn * (t - t0).to_degrees();
            let (ca, cb) = (to_cmd(t_lo), to_cmd(t_hi));
            let tilt_range = (ca.min(cb), ca.max(cb));

            // The turn angle at the end: the closed-form candidate on this tilt.
            let hold = self.phi_of(turn, start.angles[turn]);
            let phys_tilt_end = sgn * t_end;
            // The closed-form candidate on this tilt. At the pole the candidate's tilt (with the
            // turn held) differs from the continued tilt by at most twice the pole angle.
            let match_tol = 1e-7 + 2.0 * chain.pole_sin_tol.min(1.0).asin();
            let cand = orient_candidates(chain, u1, hold)?
                .into_iter()
                .map(|c| (wrap_pi(c.phi[tilt] - phys_tilt_end).abs(), c))
                .filter(|(d, _)| *d <= match_tol)
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .map(|(_, c)| c);
            let Some(cand) = cand else { continue };
            let t_cand = t_end + wrap_pi(sgn * cand.phi[tilt] - t_end);
            let tilt_end = to_cmd(t_cand);
            let raw_turn = self.command_of(turn, cand.phi[turn]);
            let turn_delta = wrap_deg(raw_turn - start.angles[turn]);
            let turn_end = start.angles[turn] + turn_delta;
            let cost = turn_delta.abs();
            let mut angles = [0.0; 2];
            angles[tilt] = tilt_end;
            angles[turn] = turn_end;
            let phi = [self.phi_of(0, angles[0]), self.phi_of(1, angles[1])];
            let end = ChainPose {
                xyz: machine_xyz(chain, phi, mv.to_tip, mv.tool_length),
                angles,
                at_pole: cand.at_pole,
            };
            let sol = MoveSolution {
                end,
                tilt_range,
                turn_delta,
                pole_clearance_deg: pole_clearance.to_degrees(),
                through_pole: through,
            };
            if best.as_ref().is_none_or(|(_, c)| cost < *c) {
                best = Some((sol, cost));
            }
        }
        let Some((sol, _)) = best else {
            return Err(KinematicsError::UnreachableOrientation {
                axis_name: chain.rotaries[tilt].letter.clone(),
                reason: format!("move {}: no continuous joint curve reaches the end axis", mv.index),
            });
        };
        self.judge(&sol, mv, lim, orthogonal, tilt, turn)?;
        Ok(sol)
    }

    fn judge(
        &self,
        sol: &MoveSolution,
        mv: &MoveInput,
        lim: &MoveLimits,
        orthogonal: bool,
        tilt: usize,
        turn: usize,
    ) -> Result<(), KinematicsError> {
        let chain = self.chain();
        let tr = &chain.rotaries[tilt];
        if let Some((lo, hi)) = tr.travel {
            let (a, b) = sol.tilt_range;
            if a < lo - 1e-9 || b > hi + 1e-9 {
                return Err(KinematicsError::InteriorTravel {
                    move_index: mv.index,
                    axis: tr.letter.clone(),
                    needs: if a < lo - 1e-9 { a } else { b },
                    min: lo,
                    max: hi,
                });
            }
        }
        let rr = &chain.rotaries[turn];
        if let Some((lo, hi)) = rr.travel
            && sol.turn_delta.abs() > 1e-12
        {
            if !orthogonal {
                return Err(KinematicsError::ChainShape {
                    message: format!(
                        "interior travel of axis {} is not proven for a non-orthogonal chain",
                        rr.letter
                    ),
                });
            }
            // Orthogonal chain: the turn angle is monotone along the arc, so its ends bound it.
            let end = sol.end.angles[turn];
            if end < lo - 1e-9 || end > hi + 1e-9 {
                return Err(KinematicsError::InteriorTravel {
                    move_index: mv.index,
                    axis: rr.letter.clone(),
                    needs: end,
                    min: lo,
                    max: hi,
                });
            }
        }
        if !orthogonal && sol.turn_delta.abs() > 90.0 {
            return Err(KinematicsError::ChainShape {
                message: format!(
                    "move {}: a turn of {:.1} deg on a non-orthogonal chain is not proven; split the move",
                    mv.index, sol.turn_delta
                ),
            });
        }
        if let Some(err) = self.linear_problem(sol.end.xyz) {
            return Err(err);
        }
        let clearance = sol.pole_clearance_deg;
        if clearance < lim.pole_cone_deg && sol.turn_delta.abs() > 1e-9 {
            let allows = lim.rate_deg_min[turn];
            // A feed move with a tip length has the tip time: the turn must fit in it. A move
            // with no tip length (a pure reorientation) and a rapid have no tip time: their block
            // time is the rotary bound alone (decision record 3.10), so the post slows them to the
            // ceiling and they need no more than it. Only an unstated ceiling refuses them.
            let needs = match mv.feed {
                Some(f) if f > 0.0 && mv.tip_length > 0.0 => sol.turn_delta.abs() / (mv.tip_length / f),
                _ => 0.0,
            };
            if allows.is_none_or(|a| needs > a) {
                return Err(KinematicsError::PoleRate {
                    move_index: mv.index,
                    axis: rr.letter.clone(),
                    clearance_deg: clearance,
                    turn_deg: sol.turn_delta,
                    needs_deg_min: needs,
                    allows_deg_min: allows.unwrap_or(0.0),
                });
            }
        }
        Ok(())
    }
}
