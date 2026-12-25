// Provenance: clean-room implementation from public 5-axis XYZAC trunnion geometry and Rodrigues rotation math.

//! Pure-Rust inverse kinematics: the table-table XYZAC solver, and `RotaryChain` (#4597) for
//! table/table, head/table and head/head machines.
//!
//! Shared between machine reachability validation and post processors so
//! simulated and posted `X/Y/Z/A/C` coordinates agree identically.

mod chain;
mod chain_solve;
mod emit;
mod math;
mod orient;
mod position;
mod segment;
mod path;
mod solve;
#[cfg(test)]
mod tests;
mod travel;
pub mod turning_chain;
mod turning_chain_geom;
mod types;

pub use crate::post::g93::{
    solve_g93_solved_moves, AxisSpeedLimits, G93Decision, G93Error, G93Options, G93Timing,
};
pub use chain::{sign_factor, ChainRotary, ChainSpec, LayoutClass, RotaryChain, RotarySpec, Side};
pub use chain_solve::{ChainPose, ChainSolver};
pub use orient::{orient_candidates, subproblem1, subproblem2, tool_axis_in_part, OrientCandidate};
pub use segment::{MoveInput, MoveLimits, MoveSolution};
pub use position::{head_tip_offset, machine_xyz, part_point, table_point, tip_from_xyz};
pub use math::{forward_machine, forward_part, validate_trunnion};
pub use path::{solve_path, solve_path_from, solve_path_platter, solve_path_wound, solve_toolpath};
pub use solve::{analytical_branches, AcSolver};
pub use types::{
    AcCandidate, AcTrunnionConfig, KinematicsError, MachinePose, PartPose, PathMove, PathOptions,
    RotaryAxisConfig, RotarySignConvention, SectionBoundary, SolvedMove, ValidatedTrunnion,
};
