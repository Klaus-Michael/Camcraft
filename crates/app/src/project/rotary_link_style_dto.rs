//! The file mirror of the Rotary Flow link style. Split out of
//! `params.rs` (#7472, the 400-line law).
//!
//! Provenance: our own design notes (#5084, #5584); no vendor material
//! consulted.

use serde::{Deserialize, Serialize};

/// The file mirror of the Rotary Flow link style (#5084); `default`
/// is `lift`, the hop every pre-spiral file ran. `spiral` and
/// `spiral_lap` are new words in an existing grammar - older files
/// never carried them and still read unchanged, so no version step-up.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RotaryLinkStyleDto {
    #[default]
    Lift,
    Spiral,
    /// The #5084 lap+link ramp kept selectable (#5584).
    SpiralLap,
}

impl RotaryLinkStyleDto {
    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl From<RotaryLinkStyleDto> for crate::multiaxis::RotaryLinkStyle {
    fn from(v: RotaryLinkStyleDto) -> Self {
        match v {
            RotaryLinkStyleDto::Lift => crate::multiaxis::RotaryLinkStyle::Lift,
            RotaryLinkStyleDto::Spiral => crate::multiaxis::RotaryLinkStyle::Spiral,
            RotaryLinkStyleDto::SpiralLap => crate::multiaxis::RotaryLinkStyle::SpiralLap,
        }
    }
}

impl From<crate::multiaxis::RotaryLinkStyle> for RotaryLinkStyleDto {
    fn from(v: crate::multiaxis::RotaryLinkStyle) -> Self {
        match v {
            crate::multiaxis::RotaryLinkStyle::Lift => RotaryLinkStyleDto::Lift,
            crate::multiaxis::RotaryLinkStyle::Spiral => RotaryLinkStyleDto::Spiral,
            crate::multiaxis::RotaryLinkStyle::SpiralLap => RotaryLinkStyleDto::SpiralLap,
        }
    }
}
