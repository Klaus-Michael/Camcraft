//! The file form of the Drill operation's deep-hole pecking group (#4095):
//! the DTO of the group and of its record on a cached cycle. Our own project
//! grammar; the numbers are millimetres (and mm/min for the feed), as the
//! operation holds them.

use camcraft_cl::cl::DeepPeck;
use serde::{Deserialize, Serialize};

/// One group, as the file writes it. Absent in every file that never
/// turned the group on.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct DeepPeckDto {
    pub decrement: f64,
    pub min_peck: f64,
    pub chip_break_depth: f64,
    pub chip_break_retract: f64,
    pub advance_stop: f64,
    pub start_depth: f64,
    /// Absent is the plunge feed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preposition_feed: Option<f64>,
}

impl From<&DeepPeck> for DeepPeckDto {
    fn from(d: &DeepPeck) -> Self {
        Self {
            decrement: d.decrement,
            min_peck: d.min_peck,
            chip_break_depth: d.chip_break_depth,
            chip_break_retract: d.chip_break_retract,
            advance_stop: d.advance_stop,
            start_depth: d.start_depth,
            preposition_feed: d.preposition_feed,
        }
    }
}

impl From<&DeepPeckDto> for DeepPeck {
    fn from(d: &DeepPeckDto) -> Self {
        Self {
            decrement: d.decrement,
            min_peck: d.min_peck,
            chip_break_depth: d.chip_break_depth,
            chip_break_retract: d.chip_break_retract,
            advance_stop: d.advance_stop,
            start_depth: d.start_depth,
            preposition_feed: d.preposition_feed,
        }
    }
}
