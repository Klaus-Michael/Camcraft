//! The families of "Auto" row and the stated numbers they seed from
//! (#6888): the field list a page names, and the constants that the law
//! reads. Split from `auto_seed.rs` for the 400-line law.
//!
//! Provenance: our own authoring seeds over this repo's operation model.
//! The plasma table's numbers are ordinary shop figures for the stated
//! material and amperage, and a controller's material table owns the Auto
//! figure.

use super::types::OpType;

/// The reference ball the scallop families seed from, radius in mm: the
/// spacing a stated stepover starts at is the scallop law's on this ball.
/// A stated reference, not the mounted tool: a flat end mill states a
/// stepover too, and its own radius would author none.
pub const REFERENCE_BALL_R: f64 = 3.0;

/// The share of the cusp height a chord fit starts from.
pub const CHORD_OF_CUSP: f64 = 0.25;

/// The share of the march's own coarse step that a minimum step starts
/// from.
pub const MIN_STEP_SHARE: f64 = 0.1;

/// The stepdown a stated 3D Finish Waterline level drop starts from, mm.
pub const STEPDOWN_SEED_MM: f64 = 0.5;

/// The rotary ball kinds' radial stepdown seed, mm: `main` #7470's own row value,
/// kept unchanged. #6888 moves the seeds onto one law and changes none, so
/// this is a seed to preserve, not a figure to re-derive; it is not the 3D
/// Finish waterline drop above, which is a different level drop on a
/// different kind. Decision: `docs/decisions/6888-ui-auto-seeds.md`.
pub const ROTARY_RADIAL_STEPDOWN_MM: f64 = 1.0;

/// The reference ball a Pencil's corner cleaning rides, diameter in mm.
pub const PENCIL_REFERENCE_MM: f64 = 24.0;

/// The opening a finish fill starts by covering, mm.
pub const FILL_OPENING_MM: f64 = 5.0;

/// The widest holder lean a stated 3D Finish holder tilt starts from,
/// degrees: the number the page seeded before it moved onto this law.
pub const HOLDER_TILT_DEG: f64 = 30.0;

/// The band a trochoidal loop's centres start on, mm.
pub const LOOP_WIDTH_MM: f64 = 2.0;

/// The share of the slot width a trochoidal slot's loop width starts
/// from, and the floor under it, mm.
pub const SLOT_LOOP_SHARE: f64 = 0.5;
pub const SLOT_LOOP_FLOOR_MM: f64 = 0.1;

/// The plasma table's stated numbers: cut feed in mm/min, pierce height
/// and cut height in mm, pierce delay in s. The controller's material
/// table owns the Auto figure; these are the numbers a user starts from.
pub const PLASMA_CUT_FEED: f64 = 2500.0;
pub const PLASMA_PIERCE_HEIGHT: f64 = 3.8;
pub const PLASMA_CUT_HEIGHT: f64 = 1.5;
pub const PLASMA_PIERCE_DELAY: f64 = 0.5;

/// The feed a vertical lift leaves a rapid at, mm/min.
pub const RETRACT_FEED: f64 = 2540.0;

/// The feed of the move to a deep hole's deepened start, mm/min: the
/// number `main` #4095's own row held, kept unchanged.
pub const PREPOSITION_FEED: f64 = 200.0;

/// The sinker's stated numbers: the layer step in mm, and the measured
/// wear (mm lost) with the depth it was measured over, in mm.
pub const SINKER_LAYER_MM: f64 = 1.0;
pub const SINKER_WEAR_MM: f64 = 0.05;
pub const SINKER_WEAR_OVER_MM: f64 = 5.0;

/// The kerf a stated cut width starts from, mm, per sheet process: the
/// numbers the pages seeded before #6888. A stated seed, not the mounted
/// head's diameter: a changed seed changes a part dimension.
pub const PLASMA_KERF_MM: f64 = 1.5;
pub const LASER_KERF_MM: f64 = 0.2;
pub const WATERJET_KERF_MM: f64 = 0.8;

/// A field whose Auto toggle seeds a stated number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoField {
    /// The finishing spacing across the passes.
    Stepover,
    /// The 3D Finish steep-shallow border's own spacing.
    SteepStepover,
    /// The shortest cut segment a 3D march keeps.
    MinStep,
    /// A stated 3D Finish Waterline level drop.
    Stepdown,
    /// The rotary ball kinds' radial stepdown (#7470, #7471, #7472): the
    /// roughing level drop.
    RotaryRadialStepdown,
    /// The chord error a fitted line or arc may leave.
    ChordTolerance,
    /// The ball a Pencil cleans the corners with.
    ReferenceBall,
    /// The opening a finish fill covers.
    FillOpenings,
    /// The widest lean a 3D Finish holder tilt allows.
    HolderTilt,
    /// The band a trochoidal loop's centres sweep along.
    LoopWidth,
    /// The trochoidal slot's own loop width.
    SlotLoopWidth,
    /// The feed a trochoidal loop returns at.
    ReturnFeed,
    /// The feed of a 3D Finish boundary pass: the operation's own.
    BoundaryFeed,
    /// How far a through hole runs past the part's bottom.
    BreakThrough,
    /// The cut width of a sheet head: the stated kerf of its process.
    Kerf,
    /// The plasma table's cut feed.
    CutFeed,
    /// The torch's pierce height.
    PierceHeight,
    /// The torch's cut height.
    CutHeight,
    /// The torch's pierce delay.
    PierceDelay,
    /// The feed a vertical lift leaves the rapid at.
    RetractFeed,
    /// The feed to a deep hole's deepened start (#4095).
    PrepositionFeed,
    /// The sinker's layer step down the burn.
    SinkerLayer,
    /// The electrode's measured wear: length lost.
    SinkerWear,
    /// The depth the measured wear was taken over.
    SinkerWearOver,
    /// One contour override's lead-in length: the operation's own.
    LeadIn,
    /// One contour override's lead-out length: the operation's own.
    LeadOut,
}

impl AutoField {
    /// The kinds whose page draws this field's Auto row.
    #[must_use]
    pub fn kinds(self) -> &'static [OpType] {
        use OpType::{
            Adaptive2D, AdvancedSwarf, Bore, Contour5D, Drill, Finish3D, Flow5D, LaserProfile, Parallel5D, PlasmaProfile, Pocket,
            RotaryContour, RotaryFlow, RotaryGuided, RotaryParallel, SinkerBurn, SinkerSideBurn, Swarf, Thread,
            TrochoidalSlot, WaterjetProfile,
        };
        match self {
            Self::Stepover => &[
                Finish3D,
                Parallel5D,
                Flow5D,
                Swarf,
                AdvancedSwarf,
                RotaryParallel,
                RotaryFlow,
                RotaryGuided,
            ],
            Self::SteepStepover | Self::MinStep | Self::Stepdown | Self::ReferenceBall | Self::FillOpenings | Self::HolderTilt => {
                &[Finish3D]
            }
            // #7470, #7471, #7472: the radial stepdown of Rotary Flow, Rotary
            // Guided and Rotary Parallel, their own row and their own number - not the 3D Finish
            // waterline drop above.
            Self::RotaryRadialStepdown => &[RotaryFlow, RotaryGuided, RotaryParallel],
            Self::ChordTolerance => &[
                Finish3D,
                Parallel5D,
                Contour5D,
                Flow5D,
                Swarf,
                AdvancedSwarf,
                RotaryContour,
                RotaryParallel,
            ],
            Self::LoopWidth | Self::ReturnFeed => &[Adaptive2D],
            Self::BoundaryFeed => &[Finish3D],
            Self::SlotLoopWidth => &[TrochoidalSlot],
            Self::BreakThrough => &[Drill, Bore, Thread],
            Self::Kerf | Self::LeadIn | Self::LeadOut => &[PlasmaProfile, LaserProfile, WaterjetProfile],
            Self::CutFeed | Self::PierceHeight | Self::CutHeight | Self::PierceDelay => &[PlasmaProfile],
            Self::RetractFeed => &[Pocket],
            Self::PrepositionFeed => &[Drill],
            Self::SinkerLayer | Self::SinkerWear | Self::SinkerWearOver => &[SinkerBurn, SinkerSideBurn],
        }
    }

    /// Does `kind` draw an Auto row for this field?
    #[must_use]
    pub fn on(self, kind: OpType) -> bool {
        self.kinds().contains(&kind)
    }

    /// The JSON field name an operation's params carry the value under, for
    /// the readers that publish the seed beside a catalog row.
    #[must_use]
    pub fn row(self) -> &'static str {
        match self {
            Self::Stepover => "stepover",
            Self::SteepStepover => "steep_stepover",
            Self::MinStep => "min_step",
            Self::Stepdown => "stepdown",
            Self::RotaryRadialStepdown => "stepdown",
            Self::ChordTolerance => "chord_tolerance",
            Self::ReferenceBall => "pencil_reference",
            Self::FillOpenings => "fill_openings",
            Self::HolderTilt => "holder_tilt",
            Self::LoopWidth => "loop_width",
            Self::SlotLoopWidth => "loop_width",
            Self::ReturnFeed => "return_feed",
            Self::BoundaryFeed => "boundary_feed",
            Self::BreakThrough => "break_through",
            Self::Kerf => "kerf",
            Self::CutFeed => "feed",
            Self::PierceHeight => "pierce_height",
            Self::CutHeight => "cut_height",
            Self::PierceDelay => "pierce_delay",
            Self::RetractFeed => "retract_feed",
            Self::PrepositionFeed => "preposition_feed",
            Self::SinkerLayer => "layer",
            Self::SinkerWear => "wear_lost",
            Self::SinkerWearOver => "wear_over",
            Self::LeadIn => "lead_in",
            Self::LeadOut => "lead_out",
        }
    }
}

