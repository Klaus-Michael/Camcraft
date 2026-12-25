//! Saved control-compensated span DTOs (M13.11, `crate::cl::CompSpan`).
//! Provenance: our own `.camproj` JSON format; no vendor material.

use serde::{Deserialize, Serialize};

use super::MoveDto;

/// One cached control-compensated span: the engage / cancel move
/// indices, the side, the register's radius, and the programmed
/// moves the post writes in place of the centre ones - written
/// exact, as `MoveDto` writes every coordinate (#5790), so a span
/// round-trips byte-identically with its moves.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CompSpanDto {
    pub side: CompSideDto,
    pub radius: f64,
    /// Wear compensation (#38): written only when on; absent is the
    /// control variant, every cache before the option.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wear: bool,
    pub first: u64,
    pub last: u64,
    pub programmed: Vec<MoveDto>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CompSideDto {
    Left,
    Right,
}

impl CompSpanDto {
    pub(super) fn from_span(c: &crate::cl::CompSpan) -> Self {
        CompSpanDto {
            side: match c.side {
                crate::cl::CompSide::Left => CompSideDto::Left,
                crate::cl::CompSide::Right => CompSideDto::Right,
            },
            radius: c.radius,
            wear: c.wear,
            first: c.first as u64,
            last: c.last as u64,
            programmed: c.programmed.iter().map(MoveDto::from_move).collect(),
        }
    }

    pub(super) fn to_span(&self) -> crate::cl::CompSpan {
        crate::cl::CompSpan {
            side: match self.side {
                CompSideDto::Left => crate::cl::CompSide::Left,
                CompSideDto::Right => crate::cl::CompSide::Right,
            },
            radius: self.radius,
            wear: self.wear,
            first: usize::try_from(self.first).unwrap_or(usize::MAX),
            last: usize::try_from(self.last).unwrap_or(usize::MAX),
            programmed: self.programmed.iter().map(|m| m.to_move()).collect(),
        }
    }
}
