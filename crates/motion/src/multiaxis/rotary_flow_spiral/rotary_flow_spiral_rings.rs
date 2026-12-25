//! The Rotary Flow spiral's edge rings (#7388): which band edges a spiral
//! closes with a ring, what the band's note says of them, and the name
//! each walk of the spiral answers to in a refusal.
//!
//! Provenance: our own design (docs/decisions/7388-spiral-edge-rings.md);
//! no vendor material consulted.

use std::fmt;

/// Which band edges the spiral closes with a ring. A lap band's two edges
/// are one chain; a later band's first edge is the previous band's last
/// cut. So only a first band rings its entry edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::multiaxis) struct EdgeRings {
    pub entry: bool,
    pub exit: bool,
}

impl EdgeRings {
    pub(in crate::multiaxis) fn of(lap: bool, band: usize) -> Self {
        Self {
            entry: !lap && band == 0,
            exit: !lap,
        }
    }

    /// The words the band's spiral note appends for the rings walked: the
    /// note's revolution count is the wind's own, and the rings turn the
    /// part once more each.
    pub(in crate::multiaxis) fn words(self) -> &'static str {
        match (self.entry, self.exit) {
            (true, true) => ", closed by a ring on each edge",
            (false, true) => ", closed by a ring on its exit edge",
            (true, false) => ", closed by a ring on its entry edge",
            (false, false) => "",
        }
    }
}

/// One walk of the spiral, by the name a refusal gives it: revolution `m`
/// of the wind, or one of the two edge rings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Leg {
    Rev(usize),
    Entry,
    Exit,
}

impl fmt::Display for Leg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Leg::Rev(m) => write!(f, "revolution {m}"),
            Leg::Entry => f.write_str("the entry ring"),
            Leg::Exit => f.write_str("the exit ring"),
        }
    }
}
