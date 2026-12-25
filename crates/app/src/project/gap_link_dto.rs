//! The file mirror of `finishing3d::GapLink` and its two conversions.
//! Split out of `project/params.rs` (#6762 part 1b, the 400-line law).
//!
//! Provenance: our own design notes; no vendor material consulted.

use serde::{Deserialize, Serialize};

/// The file mirror of `finishing3d::GapLink`; `default` is `jump`,
/// the hop every pre-gap-link file ran. `straight` is a new word in
/// an existing grammar - older files never carried it and still read
/// unchanged, so no version step-up.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GapLinkDto {
    #[default]
    Jump,
    Straight,
}

impl From<GapLinkDto> for crate::finishing3d::GapLink {
    fn from(v: GapLinkDto) -> Self {
        match v {
            GapLinkDto::Jump => crate::finishing3d::GapLink::Jump,
            GapLinkDto::Straight => crate::finishing3d::GapLink::Straight,
        }
    }
}

impl From<crate::finishing3d::GapLink> for GapLinkDto {
    fn from(v: crate::finishing3d::GapLink) -> Self {
        match v {
            crate::finishing3d::GapLink::Jump => GapLinkDto::Jump,
            crate::finishing3d::GapLink::Straight => GapLinkDto::Straight,
        }
    }
}
