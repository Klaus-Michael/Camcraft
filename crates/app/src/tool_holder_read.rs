//! #8036: what holder a document tool has, read once. The exported tool
//! list (#389) says it in its Holder column; the Document tool list of
//! the UI (#7024) can say it with the same reading, so the two cannot
//! disagree. The order of the reading is the tool body's own: a library
//! reference first, then the component stack, then a drawn profile, then
//! any other body; no body falls back to the tool's stand-in holder
//! cylinder, `none` when it states none.
//!
//! Provenance: our own reading of our own tool records; no vendor
//! material consulted.

use flecs_ecs::prelude::{Entity, World};

use crate::schema::ToolBody;
use crate::setup_sheet::mm;
use crate::tool_assembly::ASSEMBLY_SOURCE;
use crate::tool_body;
use crate::tools::Tool;

/// The words for a holder drawn as a profile, and for a component stack.
/// The same words as the Document tool list.
pub const DRAWN: &str = "Drawn";
pub const ASSEMBLY: &str = "Assembly";
/// The cell of a tool that has no holder at all.
pub const NONE: &str = "none";

/// The holder a tool has.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolHolder {
    /// A library holder, by entry name; `gauge` is its gauge length plus
    /// the projection (mm), when that is a number.
    Library { entry: String, gauge: Option<f64> },
    /// A holder drawn as a profile, not linked to the library.
    Drawn,
    /// The holder of the tool's component stack.
    Assembly,
    /// Any other body (an imported mesh), by the name of its source.
    Body { source: String },
    /// No body: the stand-in cylinder of the tool's own numbers (mm).
    Cylinder { d: f64, len: f64 },
    /// No body and no cylinder.
    None,
}

/// The holder that `body` is, or the stand-in cylinder of `tool` without a
/// body.
#[must_use]
pub fn read(tool: &Tool, body: Option<&ToolBody>) -> ToolHolder {
    let Some(b) = body else {
        let real = |v: f64| v.is_finite() && v > 0.0;
        return if real(tool.holder_d) && real(tool.holder_len) {
            ToolHolder::Cylinder { d: tool.holder_d, len: tool.holder_len }
        } else {
            ToolHolder::None
        };
    };
    match &b.library {
        Some(r) => ToolHolder::Library {
            entry: r.entry.clone(),
            gauge: Some(r.gauge_len + r.projection).filter(|g| g.is_finite()),
        },
        None if b.source == ASSEMBLY_SOURCE => ToolHolder::Assembly,
        None if b.spun.is_some() => ToolHolder::Drawn,
        None => ToolHolder::Body { source: b.source.clone() },
    }
}

/// The holder of the document tool `entity`.
#[must_use]
pub fn of(world: &World, entity: &Entity, tool: &Tool) -> ToolHolder {
    read(tool, tool_body::body_of(world, entity).as_ref())
}

impl ToolHolder {
    /// The cell of a file: full names, lengths in mm with three decimals.
    /// A body-less tool reads `D x L` or `none`, as the file always did.
    #[must_use]
    pub fn cell(&self) -> String {
        match self {
            Self::Library { entry, gauge: Some(g) } => format!("{entry} x {}", mm(*g)),
            Self::Library { entry, gauge: None } => entry.clone(),
            Self::Drawn => DRAWN.to_owned(),
            Self::Assembly => ASSEMBLY.to_owned(),
            Self::Body { source } => format!("Body {source}"),
            Self::Cylinder { d, len } => format!("{} x {}", mm(*d), mm(*len)),
            Self::None => NONE.to_owned(),
        }
    }
}
