//! The shared 2D sheet-cutting kernel (#1883): contour nesting and the
//! inner-first cut order, the kerf ring of one contour and the walks
//! along it, the kerf and cover laws, the ring by arc length, and the
//! one-sided offset of an open run, the path rules and action
//! points (#4583), the holding tabs (#4585), and the corner loops and
//! overcut of a closed contour (#4584). Plasma, wire EDM, laser and
//! waterjet cut with it; each names itself in the refusals by its [`Voice`].
//!
//! Provenance: moved out of `plasma` (#670, #672) and `wire_edm`
//! (#539, #1109) without change of behaviour; each file's head cites
//! its public sources (Hypertherm, the LinuxCNC Plasma Primer, Tormach's
//! 1300PL manual, general wire EDM practice). Our own code.

pub mod arclen;
pub mod corner;
mod corner_finish;
mod corner_room;
pub mod laws;
#[cfg(test)]
mod laws_tests;
pub mod lead;
pub mod lead_plan;
pub mod nest;
pub mod open;
pub mod order;
// #3334, #3983: the start and exit picks of the plasma and jet cuts.
pub mod picks;
#[cfg(test)]
mod plan_tests;
pub mod punch;
// #4588: the crop cut and the skeleton chops, laid after every part cut.
pub mod remnant;
#[cfg(test)]
mod remnant_tests;
pub mod ring;
pub mod start;
pub mod rules;
pub mod rules_apply;
pub mod rules_dwell;
pub mod rules_lay;
pub mod tabs;
pub mod tabs_auto;
pub mod tabs_marks;
mod tabs_suppress;

use crate::cl::ContourRole;
use crate::machining2d::GenError;

pub use corner::{ContourFinish, CornerLoops, LoopShape};
pub use nest::Contour;

/// Who speaks in a refusal: the operation's name (`plasma profile`),
/// the cutting tool's (`torch`) and the short word its notes start
/// with (`plasma`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice {
    pub who: &'static str,
    pub tool: &'static str,
    pub short: &'static str,
}

impl Voice {
    pub const PLASMA: Voice = Voice { who: "plasma profile", tool: "torch", short: "plasma" };
    pub const WIRE: Voice = Voice { who: "wire contour", tool: "wire", short: "wire" };
    pub const WATERJET: Voice = Voice { who: "waterjet profile", tool: "jet", short: "waterjet" };
    /// #4081: the laser profile cut rides the waterjet generator.
    pub const LASER: Voice = Voice { who: "laser profile", tool: "beam", short: "laser" };

    /// A refusal by name, prefixed with the operation's name.
    #[must_use]
    pub fn invalid(self, why: String) -> GenError {
        GenError::Invalid(format!("{}: {why}", self.who))
    }
}

/// One lit stretch of a cut, for the laws: the contour it cuts (its
/// cut-order id), that contour's role, and the first and last move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lit {
    pub contour: u32,
    pub role: ContourRole,
    pub on: usize,
    pub off: usize,
}

#[cfg(test)]
mod corner_tests;
#[cfg(test)]
mod lead_tests;
