//! The joint angles of a two-rotary tilt chain (#4417), as the post's
//! machine side reaches them: a thin facade over the shared solver
//! [`camcraft_cl::tilt_chain`], which sits next to the pose law it
//! solves for. The prelude's `chainAngles` (the host call in
//! `post::tilt_chain`), this machine check and the simulation's replay
//! (#4500) all call the same [`Chain::solve`] with the same held state,
//! so the check judges the joint solution that the post writes and the
//! replay turns it.
//!
//! Provenance: a thin facade over `cl::tilt_chain` (the product of
//! rotations along a serial chain, J. J. Craig, "Introduction to
//! Robotics", ch. 2-4, and our `cl::pose` law).

use super::Machine;
use crate::cl::{Move, MoveKind, Toolpath};

pub use crate::cl::tilt_chain::{CUT_TURN_MAX, Chain, Rotary, Step, TiltNest, tilt_nest};

/// The tilt pair of `m`, read from the rotaries that a post script
/// sees for it (`post::machine::mirror`, then `script_props`).
#[must_use]
pub fn of_machine(m: &Machine) -> Chain {
    let props = crate::post::machine::script_props(&crate::post::machine::mirror(m));
    props.get("rotaries").map(Chain::from_rotaries).unwrap_or_default()
}

/// #8085: `m` posts a turn of the part about X the short way round
/// ([`crate::cl::tilt_chain::posts_a_turn_short`] over the rotaries a
/// post script sees for it).
#[must_use]
pub fn posts_a_turn_short(m: &Machine) -> bool {
    let props = crate::post::machine::script_props(&crate::post::machine::mirror(m));
    props.get("rotaries").is_some_and(crate::cl::tilt_chain::posts_a_turn_short)
}

/// The joint angles [A, B, C] that the machine's rotaries hold for the
/// pose-law `letters` of a lone pose (no held angles): the first
/// solution inside the travel. A machine without the pair, and a pose
/// that turns at most one of the two, keep the letters.
///
/// # Errors
/// The refusal text, shared word for word with the post prelude.
pub fn joint_angles(m: &Machine, letters: [f64; 3]) -> Result<[f64; 3], String> {
    of_machine(m).solve(letters, None, false).map(|s| s.joints)
}

/// The held state of one toolpath, as the post keeps it for a section:
/// the joints of the last leaning move. The machine check steps it over
/// each move in order.
#[derive(Clone, Debug)]
pub struct JointTrack {
    chain: Chain,
    held: Option<[f64; 2]>,
}

impl JointTrack {
    #[must_use]
    pub fn new(m: &Machine) -> Self {
        Self { chain: of_machine(m), held: None }
    }

    #[must_use]
    pub fn has_pair(&self) -> bool {
        self.chain.has_pair()
    }

    /// The joint solution of a leaning move, the one the post writes.
    /// None for a move that states no lean: no axis, an upright axis, or
    /// a C-axis live-tool move. A rapid is not a cut.
    pub fn step(&mut self, mv: &Move) -> Option<Result<Step, String>> {
        if mv.rotary.is_some() {
            return None;
        }
        let axis = mv.axis.filter(|a| !crate::cl::is_vertical(a))?;
        let letters = crate::cl::axis_to_angles(axis);
        let step = self.chain.solve(letters, self.held, mv.kind != MoveKind::Rapid);
        if let Ok(s) = &step {
            self.held = s.held;
        }
        Some(step)
    }
}

/// The joint solution that [`JointTrack`] judges for each move of `path`
/// (None where a move states no lean).
#[must_use]
pub fn path_joints(m: &Machine, path: &Toolpath) -> Vec<Option<Result<Step, String>>> {
    let mut track = JointTrack::new(m);
    path.moves.iter().map(|mv| track.step(mv)).collect()
}
