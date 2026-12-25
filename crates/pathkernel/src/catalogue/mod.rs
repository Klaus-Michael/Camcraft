//! The stage catalogue of the path kernel (#7710, part of #7691): every
//! [`Stage`] value with its typed input ports, output ports and parameter
//! ports, grounded in the stage traits and the k0 specification tables
//! (`docs/design/custom-ops.md`, `docs/design/path-kernel-k0-rev3.md`).
//!
//! Provenance: our own design notes (`docs/design/custom-ops.md` section 1;
//! `docs/design/path-kernel-k0-rev3.md` sections 2 and 4). No HSMWorks
//! material consulted.

mod specs;

use crate::verdict::Stage;

pub use specs::{CATALOGUE, for_stage};

/// The typed value carried by a stage input port, output port or parameter
/// port. Each variant names a real type of `camcraft-pathkernel` or a
/// dimensioned scalar parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PortType {
    /// Validated stage choices ([`crate::Recipe`]).
    Recipe,
    /// Picked chains in the work plane ([`crate::Selection`]).
    Selection,
    /// Stock footprint, keep-out and Z limits ([`crate::Bounds`]).
    Bounds,
    /// Cutter-centre region or trace chains ([`crate::KernelRegion`]).
    KernelRegion,
    /// Planar 2D area such as stock or cleared area ([`crate::Region`]).
    Region,
    /// Checked entry point S and helix radius ([`crate::entry::Seed`]).
    Seed,
    /// Ray distance field R(phi) and corner places ([`crate::boundary::BoundaryField`]).
    BoundaryField,
    /// Island-aware shortest-path distance field and fronts ([`crate::distance::DistanceField`]).
    DistanceField,
    /// Convex corner places from boundary rounding (`&[crate::boundary::CornerPlace]`).
    CornerPlaces,
    /// Canonical guide curves and marks ([`crate::guide::GuideSet`]).
    GuideSet,
    /// Ordered guide curves and start side ([`crate::order::OrderedSet`]).
    OrderedSet,
    /// Ranked front branches and cut locus ends ([`crate::order::BranchOrder`]).
    BranchOrder,
    /// Read-only in-process stock query ([`crate::load::StockRead`]).
    StockRead,
    /// Load-checked ordered curves and readings ([`crate::load::Controlled`]).
    Controlled,
    /// Hairpin strokes across ordered front branches ([`crate::hairpin::HairpinPlan`]).
    HairpinPlan,
    /// One cut along a curve ([`crate::plan::Cut`]).
    Cut,
    /// Tool-centre polylines at depth (`&[Vec<crate::Point2>]`).
    Polylines,
    /// Context of cuts and stay-down links on a level ([`crate::link::Level`]).
    Level,
    /// One stay-down or lift hop between cuts ([`crate::link::Hop`]).
    Hop,
    /// Count of lifts by reason ([`crate::link::LinkTally`]).
    LinkTally,
    /// Proved entry into a cut ([`crate::entry::Entry`]).
    Entry,
    /// Lead-out and retract from a cut ([`crate::entry::Exit`]).
    Exit,
    /// Finish laps and leave readings ([`crate::finish::Finish`]).
    Finish,
    /// Points with depth along a round curve (`&[(crate::Point2, f64)]`).
    DepthPoints,
    /// Fitted circular arcs ([`Vec<crate::fit::FitArc>`]).
    FitArcs,
    /// Work plane of the operation ([`crate::WorkPlane`]).
    WorkPlane,
    /// Tool axis control mode ([`crate::AxisControl`]).
    AxisControl,
    /// Tool geometry shape ([`crate::ToolShape`]).
    ToolShape,
    /// Inside or outside material side ([`crate::MaterialSide`]).
    MaterialSide,
    /// Cap, corner round, ray count, step and tolerance ([`crate::boundary::FieldInput`]).
    FieldInput,
    /// Step, first front and tolerance ([`crate::distance::DistInput`]).
    DistInput,
    /// Guide strategy choice ([`crate::guide::GuideChoice`]).
    GuideChoice,
    /// Order and start-side choice ([`crate::order::OrderChoice`]).
    OrderChoice,
    /// Load control law choice ([`crate::load::LoadControl`]).
    LoadControl,
    /// Step and tolerance for hairpin turns ([`crate::hairpin::HairpinInput`]).
    HairpinInput,
    /// Stay-down or retract link policy ([`crate::link::LinkPolicy`]).
    LinkPolicy,
    /// Entry kind, approach, holes and material limits ([`crate::entry::EntryChoice`]).
    EntryChoice,
    /// Leave, tolerance, lead-in, lead-out and overlap ([`crate::finish::FinishInput`]).
    FinishInput,
    /// Scalar length in mm (stock to leave, tolerance, or tool radius).
    Length,
}

impl PortType {
    /// The canonical type name shown in diagnostics and graph editors.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Recipe => "Recipe",
            Self::Selection => "Selection",
            Self::Bounds => "Bounds",
            Self::KernelRegion => "KernelRegion",
            Self::Region => "Region",
            Self::Seed => "Seed",
            Self::BoundaryField => "BoundaryField",
            Self::DistanceField => "DistanceField",
            Self::CornerPlaces => "CornerPlaces",
            Self::GuideSet => "GuideSet",
            Self::OrderedSet => "OrderedSet",
            Self::BranchOrder => "BranchOrder",
            Self::StockRead => "StockRead",
            Self::Controlled => "Controlled",
            Self::HairpinPlan => "HairpinPlan",
            Self::Cut => "Cut",
            Self::Polylines => "Polylines",
            Self::Level => "Level",
            Self::Hop => "Hop",
            Self::LinkTally => "LinkTally",
            Self::Entry => "Entry",
            Self::Exit => "Exit",
            Self::Finish => "Finish",
            Self::DepthPoints => "DepthPoints",
            Self::FitArcs => "FitArcs",
            Self::WorkPlane => "WorkPlane",
            Self::AxisControl => "AxisControl",
            Self::ToolShape => "ToolShape",
            Self::MaterialSide => "MaterialSide",
            Self::FieldInput => "FieldInput",
            Self::DistInput => "DistInput",
            Self::GuideChoice => "GuideChoice",
            Self::OrderChoice => "OrderChoice",
            Self::LoadControl => "LoadControl",
            Self::HairpinInput => "HairpinInput",
            Self::LinkPolicy => "LinkPolicy",
            Self::EntryChoice => "EntryChoice",
            Self::FinishInput => "FinishInput",
            Self::Length => "Length",
        }
    }
}

/// True when an output port of type `from` can wire to an input port of type `to`.
#[must_use]
pub const fn can_wire(from: PortType, to: PortType) -> bool {
    from as usize == to as usize
}

/// One typed port of a stage block (input, output or parameter).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Port {
    name: &'static str,
    port_type: PortType,
    required: bool,
}

impl Port {
    pub(super) const fn required(name: &'static str, port_type: PortType) -> Self {
        Self {
            name,
            port_type,
            required: true,
        }
    }

    pub(super) const fn optional(name: &'static str, port_type: PortType) -> Self {
        Self {
            name,
            port_type,
            required: false,
        }
    }

    /// The stable port name within its stage.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The typed value carried by this port.
    #[must_use]
    pub const fn port_type(&self) -> PortType {
        self.port_type
    }

    /// True when the stage requires this port to be connected or supplied.
    #[must_use]
    pub const fn is_required(&self) -> bool {
        self.required
    }
}

/// The catalogue row for one kernel [`Stage`]: its stable display name and
/// its typed input, output and parameter ports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StageSpec {
    pub(super) stage: Stage,
    pub(super) name: &'static str,
    pub(super) inputs: &'static [Port],
    pub(super) outputs: &'static [Port],
    pub(super) parameters: &'static [Port],
}

impl StageSpec {
    /// The kernel stage that this row describes.
    #[must_use]
    pub const fn stage(&self) -> Stage {
        self.stage
    }

    /// The stable display name of this stage block.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The data input ports wired from upstream stages or external inputs.
    #[must_use]
    pub const fn inputs(&self) -> &'static [Port] {
        self.inputs
    }

    /// The data output ports produced by this stage.
    #[must_use]
    pub const fn outputs(&self) -> &'static [Port] {
        self.outputs
    }

    /// The parameter ports configured on this stage block.
    #[must_use]
    pub const fn parameters(&self) -> &'static [Port] {
        self.parameters
    }

    /// Looks up an input port by name.
    #[must_use]
    pub fn input(&self, name: &str) -> Option<&'static Port> {
        self.inputs.iter().find(|p| p.name == name)
    }

    /// Looks up an output port by name.
    #[must_use]
    pub fn output(&self, name: &str) -> Option<&'static Port> {
        self.outputs.iter().find(|p| p.name == name)
    }

    /// Looks up a parameter port by name.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&'static Port> {
        self.parameters.iter().find(|p| p.name == name)
    }
}

/// Looks up a stage specification by its stable display name.
#[must_use]
pub fn by_name(name: &str) -> Option<&'static StageSpec> {
    CATALOGUE.iter().find(|spec| spec.name == name)
}

/// A gap found when checking a catalogue slice against [`Stage::ALL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CatalogueGap {
    /// This stage has no row in the catalogue.
    Missing(Stage),
    /// This stage appears more than once in the catalogue.
    Duplicate(Stage),
}

/// Checks `entries` against [`Stage::ALL`]. Empty when every kernel stage
/// appears exactly once.
#[must_use]
pub fn catalogue_gaps(entries: &[StageSpec]) -> Vec<CatalogueGap> {
    let mut gaps = Vec::new();
    for &stage in Stage::ALL {
        let count = entries.iter().filter(|e| e.stage == stage).count();
        if count == 0 {
            gaps.push(CatalogueGap::Missing(stage));
        } else if count > 1 {
            gaps.push(CatalogueGap::Duplicate(stage));
        }
    }
    gaps
}
