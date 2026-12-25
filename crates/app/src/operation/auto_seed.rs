//! The seed behind every "Auto" row (#6888): the number a field takes the
//! moment the user turns Auto off. One home, so the property pages and the
//! MCP catalog publish one figure, and a page holds no seed literal of its
//! own.
//!
//! A seed becomes a cut: the number lands in an operation field that the
//! generator then obeys. So a kind that has no such field, and a law whose
//! input the operation does not state, answer [`AutoSeedError`]: the row
//! stays on Auto and says why. No family invents a stand-in number.
//!
//! Provenance: our own authoring seeds over this repo's operation model.
//! The scallop families read the motion crate's own laws
//! (`finishing3d::scallop_stepover` / `scallop_stepdown`); the plasma
//! table's numbers are ordinary shop figures for the stated material and
//! amperage, and a controller's material table owns the Auto figure.

use crate::finishing3d::{scallop_stepdown, scallop_stepover};

use super::auto_seed_field::*;
use super::types::{OpParams, OpType};

/// The operation's own numbers that a seed derives from. A law reads only
/// the ones it needs, and answers [`AutoSeedError::NoInput`] for a missing
/// one.
#[derive(Clone, Copy, Debug, Default)]
pub struct SeedInputs {
    /// The finish budget (cusp height), mm.
    pub tolerance: Option<f64>,
    /// The cutting feed, mm/min.
    pub feed: Option<f64>,
    /// The trochoidal slot's width, mm.
    pub width: Option<f64>,
    /// The operation's own lead length, mm.
    pub lead: Option<f64>,
}

impl SeedInputs {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn tolerance(mut self, tolerance: f64) -> Self {
        self.tolerance = Some(tolerance);
        self
    }

    #[must_use]
    pub fn feed(mut self, feed: f64) -> Self {
        self.feed = Some(feed);
        self
    }

    #[must_use]
    pub fn width(mut self, width: f64) -> Self {
        self.width = Some(width);
        self
    }

    #[must_use]
    pub fn lead(mut self, lead: f64) -> Self {
        self.lead = Some(lead);
        self
    }

    /// The numbers that the operation's own params state, where a kind
    /// keeps one of them at the top of its params.
    #[must_use]
    pub fn of_params(p: &OpParams) -> Self {
        let mut out = Self::new();
        match p {
            // #5591/#6888: the 3D Finish boundary pass's feed row seeds from
            // the operation's own feed, so this kind states both numbers.
            OpParams::Finish3D { tolerance, feed, .. } => {
                out.tolerance = Some(*tolerance);
                out.feed = Some(*feed);
            }
            OpParams::Parallel5D { tolerance, .. }
            | OpParams::Contour5D { tolerance, .. }
            | OpParams::Flow5D { tolerance, .. }
            | OpParams::Swarf { tolerance, .. }
            | OpParams::AdvancedSwarf { tolerance, .. }
            | OpParams::RotaryContour { tolerance, .. }
            | OpParams::RotaryParallel { tolerance, .. }
            | OpParams::RotaryFlow { tolerance, .. }
            | OpParams::RotaryGuided { tolerance, .. } => out.tolerance = Some(*tolerance),
            OpParams::Adaptive2D { feed, .. } => out.feed = Some(*feed),
            OpParams::TrochoidalSlot { width, .. } => out.width = Some(*width),
            OpParams::PlasmaProfile(p) => out.lead = Some(p.lead_in),
            OpParams::LaserProfile(p) => out.lead = Some(p.lead_in),
            OpParams::WaterjetProfile(p) => out.lead = Some(p.lead_in),
            _ => {}
        }
        out
    }
}

/// Why a field has no seed: a cut never starts from a stand-in number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AutoSeedError {
    /// The kind's page draws no Auto row for this field.
    NotAField { kind: OpType, field: AutoField },
    /// The seed derives from a number that the operation does not state.
    NoInput { field: AutoField, input: &'static str },
    /// The number is there but cannot author a seed (not finite, or below
    /// the law's floor).
    Unusable { field: AutoField, input: &'static str },
}

impl core::fmt::Display for AutoSeedError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotAField { kind, field } => {
                write!(f, "a {kind:?} operation has no {} Auto row", name(*field))
            }
            Self::NoInput { field, input } => write!(
                f,
                "the {} seed comes from {input}, and this operation states none",
                name(*field)
            ),
            Self::Unusable { field, input } => write!(
                f,
                "the {} seed comes from {input}, which cannot author one here",
                name(*field)
            ),
        }
    }
}

impl std::error::Error for AutoSeedError {}

/// The field's name as the pages label it, for a refusal a user reads.
fn name(field: AutoField) -> &'static str {
    match field {
        AutoField::Stepover => "Stepover",
        AutoField::SteepStepover => "Steep stepover",
        AutoField::MinStep => "Minimum step",
        AutoField::Stepdown => "Stepdown",
        AutoField::RotaryRadialStepdown => "Stepdown (radial)",
        AutoField::ChordTolerance => "Chord tolerance",
        AutoField::ReferenceBall => "Reference ball",
        AutoField::FillOpenings => "Fill openings",
        AutoField::HolderTilt => "Holder tilt",
        AutoField::LoopWidth => "Loop width",
        AutoField::SlotLoopWidth => "Loop width",
        AutoField::ReturnFeed => "Return feed",
        AutoField::BoundaryFeed => "Boundary feed",
        AutoField::BreakThrough => "Break-through",
        AutoField::Kerf => "Kerf width",
        AutoField::CutFeed => "Cut feed",
        AutoField::PierceHeight => "Pierce height",
        AutoField::CutHeight => "Cut height",
        AutoField::PierceDelay => "Pierce delay",
        AutoField::RetractFeed => "Retract feed",
        AutoField::PrepositionFeed => "Pre-positioning feed",
        AutoField::SinkerLayer => "Layer step",
        AutoField::SinkerWear => "Measured wear",
        AutoField::SinkerWearOver => "Measured over",
        AutoField::LeadIn => "Lead-in length",
        AutoField::LeadOut => "Lead-out length",
    }
}

/// A seed, or the reason the field has none. Only [`auto_seed`] builds
/// one, so a page cannot pass a literal where a law belongs. It names the
/// kind and field it was asked for, so a test can pin a page's wiring.
#[derive(Clone, Debug)]
pub struct Seed {
    kind: OpType,
    field: AutoField,
    value: Result<f64, AutoSeedError>,
}

impl Seed {
    /// The operation kind the seed was asked for.
    #[must_use]
    pub fn kind(&self) -> OpType {
        self.kind
    }

    /// The field the seed was asked for.
    #[must_use]
    pub fn field(&self) -> AutoField {
        self.field
    }

    /// The number the field takes, or the refusal the row shows instead.
    ///
    /// # Errors
    /// The reason the field has no seed.
    pub fn number(&self) -> Result<f64, &AutoSeedError> {
        self.value.as_ref().copied()
    }

    /// The reason the field has no seed, if it has none.
    #[must_use]
    pub fn refusal(&self) -> Option<&AutoSeedError> {
        self.value.as_ref().err()
    }
}

/// The seed of `field` for an operation of kind `kind`, from the numbers
/// that `inputs` states.
#[must_use]
pub fn auto_seed(kind: OpType, field: AutoField, inputs: SeedInputs) -> Seed {
    Seed { kind, field, value: law(kind, field, inputs) }
}

fn law(kind: OpType, field: AutoField, inputs: SeedInputs) -> Result<f64, AutoSeedError> {
    if !field.on(kind) {
        return Err(AutoSeedError::NotAField { kind, field });
    }
    let number = match field {
        AutoField::Stepover => scallop_stepover(REFERENCE_BALL_R, positive(field, "cusp height", inputs.tolerance)?),
        // The steep-shallow border's own level spacing is the ladder's
        // stepdown, not the raster's sideways spacing: the flank's levels
        // stand 2*sqrt(r tol) apart.
        AutoField::SteepStepover => {
            scallop_stepdown(REFERENCE_BALL_R, positive(field, "cusp height", inputs.tolerance)?)
        }
        AutoField::MinStep => {
            MIN_STEP_SHARE * scallop_stepdown(REFERENCE_BALL_R, positive(field, "cusp height", inputs.tolerance)?)
        }
        AutoField::ChordTolerance => positive(field, "cusp height", inputs.tolerance)? * CHORD_OF_CUSP,
        AutoField::Stepdown => STEPDOWN_SEED_MM,
        // #7470's row keeps the number it drew before #6888 put the pages on
        // this law: the seed moved house, its value did not.
        AutoField::RotaryRadialStepdown => ROTARY_RADIAL_STEPDOWN_MM,
        AutoField::ReferenceBall => PENCIL_REFERENCE_MM,
        AutoField::FillOpenings => FILL_OPENING_MM,
        AutoField::HolderTilt => HOLDER_TILT_DEG,
        AutoField::LoopWidth => LOOP_WIDTH_MM,
        AutoField::SlotLoopWidth => {
            (positive(field, "slot width", inputs.width)? * SLOT_LOOP_SHARE).max(SLOT_LOOP_FLOOR_MM)
        }
        AutoField::ReturnFeed => positive(field, "cutting feed", inputs.feed)?,
        // The boundary pass cuts at the operation's own feed until the user
        // states another (#5591): the same quantity ReturnFeed seeds from.
        AutoField::BoundaryFeed => positive(field, "cutting feed", inputs.feed)?,
        AutoField::BreakThrough => crate::drilling::THROUGH_CLEAR,
        AutoField::Kerf => kerf_of(kind, field)?,
        AutoField::CutFeed => PLASMA_CUT_FEED,
        AutoField::PierceHeight => PLASMA_PIERCE_HEIGHT,
        AutoField::CutHeight => PLASMA_CUT_HEIGHT,
        AutoField::PierceDelay => PLASMA_PIERCE_DELAY,
        AutoField::RetractFeed => RETRACT_FEED,
        AutoField::PrepositionFeed => PREPOSITION_FEED,
        AutoField::SinkerLayer => SINKER_LAYER_MM,
        AutoField::SinkerWear => SINKER_WEAR_MM,
        AutoField::SinkerWearOver => SINKER_WEAR_OVER_MM,
        // A lead of 0 is legal (the operation's own and an override's), so
        // the override starts at 0 too.
        AutoField::LeadIn | AutoField::LeadOut => non_negative(field, "own lead length", inputs.lead)?,
    };
    Ok(number)
}

/// A stated number that a law can divide by, or the refusal that names it.
fn positive(field: AutoField, input: &'static str, value: Option<f64>) -> Result<f64, AutoSeedError> {
    let v = value.ok_or(AutoSeedError::NoInput { field, input })?;
    if !(v.is_finite() && v > 0.0) {
        return Err(AutoSeedError::Unusable { field, input });
    }
    Ok(v)
}

/// A stated number that may be zero (a lead length), or the refusal that
/// names it.
fn non_negative(field: AutoField, input: &'static str, value: Option<f64>) -> Result<f64, AutoSeedError> {
    let v = value.ok_or(AutoSeedError::NoInput { field, input })?;
    if !(v.is_finite() && v >= 0.0) {
        return Err(AutoSeedError::Unusable { field, input });
    }
    Ok(v)
}

/// The stated kerf a sheet process starts from. Not the mounted head's
/// diameter (#6888 moves seeds, it changes none), so no tool can refuse
/// it; the Auto (`None`) kerf still resolves in the generator.
fn kerf_of(kind: OpType, field: AutoField) -> Result<f64, AutoSeedError> {
    match kind {
        OpType::PlasmaProfile => Ok(PLASMA_KERF_MM),
        OpType::LaserProfile => Ok(LASER_KERF_MM),
        OpType::WaterjetProfile => Ok(WATERJET_KERF_MM),
        _ => Err(AutoSeedError::NotAField { kind, field }),
    }
}

#[cfg(test)]
#[path = "auto_seed_tests.rs"]
mod tests;
