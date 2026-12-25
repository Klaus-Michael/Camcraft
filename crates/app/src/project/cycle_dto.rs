//! The file mirror of a drill op's canned cycle, and its two
//! conversions. Split out of `params.rs` and `params_impl.rs` (#3482,
//! the 400-line law).
//!
//! Provenance: our own file format (the drill cycle words of RS-274 /
//! ISO 6983, read for behaviour only).

use serde::{Deserialize, Serialize};

use crate::drilling::CycleChoice;

/// Which canned cycle a drill op runs; the file mirror of
/// `drilling::CycleChoice`. `Auto` resolves at generate time (tool kind
/// first, then the depth-vs-diameter law), so the file stores only the
/// user's ask, like `StrategyDto::Auto` and `SideDto::Auto`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CycleChoiceDto {
    #[default]
    Auto,
    Spot,
    Drill,
    Peck,
    /// #2443: full-retract pecking (G83). Older files never carry it.
    Deep,
    Tap,

    Bore,
    BackBore,
    FloatingTap,
    /// #3482: a rigid tap that breaks the chip, `chip_break_tap`; its
    /// peck is the operation's `peck`. Older files never carry it.
    ChipBreakTap,
    /// #1445: feed in, feed out (G85). Older files never carry it.
    Ream,
    /// #1445: fine boring (G76) with its required shift, mm along X and Y
    /// of the hole list: `{"fine_bore": {"shift_x": 0.3, "shift_y": 0.0}}`.
    /// There is no default shift. Older files never carry it.
    FineBore { shift_x: f64, shift_y: f64 },
    /// #897: spot to a mouth diameter, mm: `{"spot_to": {"mouth": 6.0}}`. Older files never carry it.
    SpotTo { mouth: f64 },
}

impl CycleChoiceDto {
    /// The file record of a drill op's cycle.
    pub(crate) fn from_cycle(cycle: &CycleChoice) -> Self {
        match cycle {
            CycleChoice::Auto => CycleChoiceDto::Auto,
            CycleChoice::Spot => CycleChoiceDto::Spot,
            CycleChoice::Drill => CycleChoiceDto::Drill,
            CycleChoice::Peck => CycleChoiceDto::Peck,
            CycleChoice::Deep => CycleChoiceDto::Deep,
            CycleChoice::Tap => CycleChoiceDto::Tap,
            CycleChoice::FloatingTap => CycleChoiceDto::FloatingTap,
            CycleChoice::ChipBreakTap => CycleChoiceDto::ChipBreakTap,
            CycleChoice::Bore => CycleChoiceDto::Bore,
            CycleChoice::BackBore => CycleChoiceDto::BackBore,
            CycleChoice::Ream => CycleChoiceDto::Ream,
            CycleChoice::FineBore { shift_x_um, shift_y_um } => CycleChoiceDto::FineBore { shift_x: f64::from(*shift_x_um) / 1000.0, shift_y: f64::from(*shift_y_um) / 1000.0 },
            CycleChoice::SpotTo { mouth_um } => CycleChoiceDto::SpotTo { mouth: f64::from(*mouth_um) / 1000.0 },
        }
    }

    /// The drill op's cycle that a file record states.
    pub(crate) fn to_cycle(self) -> CycleChoice {
        match self {
            CycleChoiceDto::Auto => CycleChoice::Auto,
            CycleChoiceDto::Spot => CycleChoice::Spot,
            CycleChoiceDto::Drill => CycleChoice::Drill,
            CycleChoiceDto::Peck => CycleChoice::Peck,
            CycleChoiceDto::Deep => CycleChoice::Deep,
            CycleChoiceDto::Tap => CycleChoice::Tap,
            CycleChoiceDto::FloatingTap => CycleChoice::FloatingTap,
            CycleChoiceDto::ChipBreakTap => CycleChoice::ChipBreakTap,
            CycleChoiceDto::Bore => CycleChoice::Bore,
            CycleChoiceDto::BackBore => CycleChoice::BackBore,
            CycleChoiceDto::Ream => CycleChoice::Ream,
            // #1445: whole micrometres, as the command stored them.
            // A number that is not a usable shift (a hand-edited
            // file) keeps its nearest value and is refused by name
            // at the command and at generation; a float cast
            // saturates and reads NaN as 0, which is refused too.
            CycleChoiceDto::FineBore { shift_x, shift_y } => CycleChoice::FineBore {
                shift_x_um: (shift_x * 1000.0).round() as i32,
                shift_y_um: (shift_y * 1000.0).round() as i32,
            },
            // #897: whole micrometres; no usable mouth reads as 0 and is refused at generation.
            CycleChoiceDto::SpotTo { mouth } => CycleChoice::SpotTo { mouth_um: (mouth * 1000.0).round() as u32 },
        }
    }
}
