//! Stage specification rows for [`super::CATALOGUE`] and [`super::for_stage`].

use super::{Port, PortType, StageSpec};
use crate::verdict::Stage;

const fn req(name: &'static str, port_type: PortType) -> Port {
    Port::required(name, port_type)
}

const fn opt(name: &'static str, port_type: PortType) -> Port {
    Port::optional(name, port_type)
}

/// The complete stage catalogue in pipeline flow order. Every [`Stage`]
/// variant has exactly one row here.
pub const CATALOGUE: &[StageSpec] = &[
    StageSpec {
        stage: Stage::Recipe,
        name: "Recipe",
        inputs: &[],
        outputs: &[req("recipe", PortType::Recipe)],
        parameters: &[
            req("plane", PortType::WorkPlane),
            req("axis", PortType::AxisControl),
            req("guide", PortType::GuideChoice),
            req("load", PortType::LoadControl),
            req("order", PortType::OrderChoice),
            req("link", PortType::LinkPolicy),
            req("entry", PortType::EntryChoice),
        ],
    },
    StageSpec {
        stage: Stage::Region,
        name: "Region",
        inputs: &[req("selection", PortType::Selection), req("bounds", PortType::Bounds)],
        outputs: &[req("region", PortType::KernelRegion)],
        parameters: &[
            req("material", PortType::MaterialSide),
            req("plane", PortType::WorkPlane),
            req("tool", PortType::ToolShape),
            req("leave", PortType::Length),
        ],
    },
    StageSpec {
        stage: Stage::Boundary,
        name: "Boundary",
        inputs: &[req("region", PortType::KernelRegion), req("seed", PortType::Seed)],
        outputs: &[req("boundary_field", PortType::BoundaryField)],
        parameters: &[req("field_input", PortType::FieldInput)],
    },
    StageSpec {
        stage: Stage::Distance,
        name: "Distance",
        inputs: &[req("region", PortType::KernelRegion), req("seed", PortType::Seed)],
        outputs: &[req("distance_field", PortType::DistanceField)],
        parameters: &[req("dist_input", PortType::DistInput)],
    },
    StageSpec {
        stage: Stage::Guide,
        name: "Guide",
        inputs: &[req("region", PortType::KernelRegion), opt("boundary_field", PortType::BoundaryField)],
        outputs: &[req("guides", PortType::GuideSet)],
        parameters: &[req("choice", PortType::GuideChoice), req("tolerance", PortType::Length)],
    },
    StageSpec {
        stage: Stage::Order,
        name: "Order",
        inputs: &[
            opt("guides", PortType::GuideSet),
            opt("region", PortType::KernelRegion),
            opt("stock", PortType::Region),
            opt("distance_field", PortType::DistanceField),
        ],
        outputs: &[
            opt("ordered", PortType::OrderedSet),
            opt("branch_order", PortType::BranchOrder),
        ],
        parameters: &[opt("choice", PortType::OrderChoice)],
    },
    StageSpec {
        stage: Stage::Load,
        name: "Load",
        inputs: &[
            req("ordered", PortType::OrderedSet),
            req("region", PortType::KernelRegion),
            req("stock", PortType::StockRead),
        ],
        outputs: &[req("controlled", PortType::Controlled)],
        parameters: &[req("control", PortType::LoadControl), req("tool_radius", PortType::Length)],
    },
    StageSpec {
        stage: Stage::Hairpin,
        name: "Hairpin",
        inputs: &[
            req("region", PortType::KernelRegion),
            req("distance_field", PortType::DistanceField),
            req("branch_order", PortType::BranchOrder),
        ],
        outputs: &[req("strokes", PortType::HairpinPlan)],
        parameters: &[req("hairpin_input", PortType::HairpinInput)],
    },
    StageSpec {
        stage: Stage::Link,
        name: "Link",
        inputs: &[
            req("from", PortType::Cut),
            req("to", PortType::Cut),
            req("region", PortType::KernelRegion),
            req("level", PortType::Level),
        ],
        outputs: &[req("hop", PortType::Hop), req("tally", PortType::LinkTally)],
        parameters: &[req("policy", PortType::LinkPolicy)],
    },
    StageSpec {
        stage: Stage::Entry,
        name: "Entry",
        // `first_cut` and `cleared` are optional so `entry::seed` can run
        // before `Boundary` using only `region` and `choice` without a cycle.
        inputs: &[
            opt("first_cut", PortType::Cut),
            req("region", PortType::KernelRegion),
            opt("cleared", PortType::Region),
        ],
        outputs: &[req("entry", PortType::Entry), opt("seed", PortType::Seed)],
        parameters: &[req("choice", PortType::EntryChoice)],
    },
    StageSpec {
        stage: Stage::Exit,
        name: "Exit",
        inputs: &[
            req("last_cut", PortType::Cut),
            req("region", PortType::KernelRegion),
            req("cleared", PortType::Region),
        ],
        outputs: &[req("exit", PortType::Exit)],
        parameters: &[],
    },
    StageSpec {
        stage: Stage::Finish,
        name: "Finish",
        inputs: &[
            req("lap", PortType::KernelRegion),
            req("swept", PortType::Region),
            req("cuts", PortType::Polylines),
            opt("places", PortType::CornerPlaces),
        ],
        outputs: &[req("finish", PortType::Finish)],
        parameters: &[req("finish_input", PortType::FinishInput)],
    },
    StageSpec {
        stage: Stage::Fit,
        name: "Fit",
        inputs: &[req("pts", PortType::DepthPoints)],
        outputs: &[req("arcs", PortType::FitArcs)],
        parameters: &[],
    },
];

/// Returns the catalogue specification for `stage`.
///
/// The exhaustive match guarantees that adding a new [`Stage`] variant
/// fails to compile until its catalogue row is added to [`CATALOGUE`].
#[must_use]
pub const fn for_stage(stage: Stage) -> &'static StageSpec {
    let idx = match stage {
        Stage::Recipe => 0,
        Stage::Region => 1,
        Stage::Boundary => 2,
        Stage::Distance => 3,
        Stage::Guide => 4,
        Stage::Order => 5,
        Stage::Load => 6,
        Stage::Hairpin => 7,
        Stage::Link => 8,
        Stage::Entry => 9,
        Stage::Exit => 10,
        Stage::Finish => 11,
        Stage::Fit => 12,
    };
    &CATALOGUE[idx]
}
