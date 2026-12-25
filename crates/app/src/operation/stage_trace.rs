//! The stage trace of one operation (#7534): the read-only data that the
//! hidden "DEBUG Operation graph" pane draws. One node for each stage of the
//! path kernel (passes, cut order, tool load, depth cuts, linking, entry
//! and exit) and one for each input (boundary, heights), with the wires of the data
//! flow. A node shows one row for each port (`label: value`, see
//! [`super::stage_ports`]) and one refusal reason.
//!
//! The model only reads. A [`StageProvider`] says what a stage did; this
//! module never runs a stage, never changes a toolpath or a post, and never
//! reorders a result. A stage that no provider can read is
//! [`StageResult::NotAvailable`]; there is no "pass" value that this module
//! can make on its own.
//! Provenance: our own design, specced from issue #7534 (the node, port and
//! one-error-per-node idea is general graph-editor practice).

use flecs_ecs::prelude::*;

use super::OpType;
use super::stage_ports::{BOUNDARY, CUT_ORDER, DEPTH_CUTS, ENTRY_EXIT, HEIGHTS, LINKING, PASSES, Port, TOOL_LOAD, pocket_ports};
use crate::model;

/// What the pane can say about one node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageResult {
    /// No provider read this stage (it did not run, or the pane cannot read
    /// the result). Never shown as a pass.
    NotAvailable,
    /// A provider read the stage, and it ran.
    Ran,
    /// A provider read the stage, and it refused for this reason.
    Refused(String),
}

impl StageResult {
    /// The one line a node shows for its result.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::NotAvailable => "not available".to_owned(),
            Self::Ran => "ran".to_owned(),
            Self::Refused(why) if why.trim().is_empty() => "refused (no reason given)".to_owned(),
            Self::Refused(why) => format!("refused: {}", why.trim()),
        }
    }
}

/// An input node or a stage node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageRole {
    Input,
    Stage,
}

/// What a provider reports for one node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageReading {
    pub input: String,
    pub output: String,
    pub result: StageResult,
}

/// One node of the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageNode {
    pub name: &'static str,
    pub role: StageRole,
    pub input: String,
    pub output: String,
    pub result: StageResult,
    /// The rows of the node, one for each port (`label: value`), In rows
    /// first ([`super::stage_ports`]).
    pub ports: Vec<Port>,
}

/// The graph of one operation: the nodes in flow order and the wires
/// (`from`, `to`) as indices into `nodes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageTrace {
    pub operation: String,
    pub nodes: Vec<StageNode>,
    pub wires: Vec<(usize, usize)>,
}

/// The seam to the real stages. A provider answers for one node of one
/// operation by name; `None` is "not available". It must only read.
pub trait StageProvider {
    fn read(&self, world: &World, operation: &str, node: &str) -> Option<StageReading>;
}

/// The provider that reads nothing: each node is "not available". This is
/// what runs until a follow-up wires the kernel stages.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoStages;

impl StageProvider for NoStages {
    fn read(&self, _world: &World, _operation: &str, _node: &str) -> Option<StageReading> {
        None
    }
}

/// The nodes of the 2D Pocket graph, in flow order.
pub const POCKET_NODES: [(&str, StageRole); 8] = [
    (BOUNDARY, StageRole::Input),
    (HEIGHTS, StageRole::Input),
    (PASSES, StageRole::Stage),
    (CUT_ORDER, StageRole::Stage),
    (TOOL_LOAD, StageRole::Stage),
    (DEPTH_CUTS, StageRole::Stage),
    (LINKING, StageRole::Stage),
    (ENTRY_EXIT, StageRole::Stage),
];

/// The wires of the 2D Pocket graph, as indices into [`POCKET_NODES`].
const POCKET_WIRES: [(usize, usize); 8] = [(0, 2), (2, 3), (3, 4), (4, 5), (1, 5), (5, 6), (6, 7), (1, 7)];

/// The graph of the named operation, or `None` when the name is no
/// operation or its kind has no graph yet (the first version has the 2D
/// Pocket only). Each node that the provider cannot read is "not available".
#[must_use]
pub fn stage_trace(world: &World, name: &str, provider: &dyn StageProvider) -> Option<StageTrace> {
    let entity = model::find_by_name(world, name)?;
    let op = model::operation_of(world, &entity)?;
    if op.params.kind() != OpType::Pocket {
        return None;
    }
    let readings = |node: &str| provider.read(world, name, node);
    let nodes = POCKET_NODES
        .iter()
        .map(|&(node, role)| {
            let ports = pocket_ports(world, &op, node, &readings);
            match readings(node) {
                Some(r) => StageNode { name: node, role, input: r.input, output: r.output, result: r.result, ports },
                None => StageNode {
                    name: node,
                    role,
                    input: String::new(),
                    output: String::new(),
                    result: StageResult::NotAvailable,
                    ports,
                },
            }
        })
        .collect();
    Some(StageTrace { operation: name.to_owned(), nodes, wires: POCKET_WIRES.to_vec() })
}
