//! The component census of the document copy (#7054): every component
//! type of this crate, with its class for a copy made through the project
//! file. Collected: the file saves it and opening restores it. Re-derived:
//! a memo rebuilt on demand from collected values. Session-only: neither,
//! so a copy starts without it. A component in use on the world that has
//! no row, or a session value that the post reads and the copy cannot
//! carry, routes the post back to the window.
//!
//! Provenance: our own design over flecs_ecs's component entities; no
//! outside source.

use std::collections::{BTreeMap, BTreeSet};

use flecs_ecs::prelude::*;

use super::NotCopyable;
use crate::model;
use crate::modeled_threads::ModeledThreads;
use crate::operation::planner_choice::PlannerChoice;
use crate::operation::ProbeResults;
use crate::post_source::{PostRef, PostSource};
use crate::fixture_clearance::FixtureClearanceThreshold;
use crate::schema::*;

/// How a copy made through the project file holds a component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Saved by `collect` and restored by the open.
    Collected,
    /// A memo rebuilt on demand from collected values.
    Rederived,
    /// Not saved and not rebuilt: a copy starts without it.
    SessionOnly,
}

/// A value that the file does not save: the whole component of a
/// session-only row, or one field of a collected row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionPart {
    pub field: &'static str,
    /// The post path reads it.
    pub post_reads: bool,
    /// [`super::Staged`] carries it to the copy and reads it back.
    pub carried: bool,
}

/// Live document against its copy: one line per difference.
pub type Compare = fn(&World, &World) -> Vec<String>;

/// One component type of the census.
#[derive(Clone, Copy)]
pub struct Row {
    /// The type's name in the source.
    pub name: &'static str,
    /// The type's full path, as flecs names the component.
    pub path: &'static str,
    pub class: Class,
    pub session: Option<SessionPart>,
    /// Compares the live value with the copy's: by entity name, and for a
    /// singleton on the world (a missing singleton reads as its default).
    pub compare: Option<Compare>,
}

impl Row {
    /// A copy cannot hold this component's value as the post reads it.
    #[must_use]
    pub fn blocks(&self) -> bool {
        self.session.is_some_and(|s| s.post_reads && !s.carried)
    }
}

const ACKNOWLEDGEMENT: SessionPart = SessionPart { field: "incoming_stock_print", post_reads: true, carried: true };
const MODEL_BASE: SessionPart = SessionPart { field: "base", post_reads: false, carried: false };
const SESSION: SessionPart = SessionPart { field: "*", post_reads: false, carried: false };
/// #7382: the Settings choice of the path planner. The project file never holds it, and the post
/// reads it: the stock simulation and the re-judge of a kept path collect the job again. A world
/// that holds it (the person turned the setting on) posts in the window.
const PLANNER: SessionPart = SessionPart { field: "v2", post_reads: true, carried: false };

macro_rules! row {
    ($t:ident, $class:ident, $session:expr, $compare:expr) => {
        Row {
            name: stringify!($t),
            path: std::any::type_name::<$t>(),
            class: Class::$class,
            session: $session,
            compare: $compare,
        }
    };
    ($t:ident, entity) => {
        row!($t, Collected, None, Some(|l: &World, c: &World| by_entity(stringify!($t), l, c, |w, e| {
            e.entity_view(w).try_get::<&$t>(|v| format!("{v:?}"))
        })))
    };
    ($t:ident, singleton) => {
        row!($t, Collected, None, Some(|l: &World, c: &World| by_singleton(stringify!($t), l, c, |w| {
            w.try_get::<&$t>(|v| format!("{v:?}")).unwrap_or_else(|| format!("{:?}", <$t>::default()))
        })))
    };
    ($t:ident, both) => {
        row!($t, Collected, None, Some(|l: &World, c: &World| {
            let mut d = by_entity(stringify!($t), l, c, |w, e| e.entity_view(w).try_get::<&$t>(|v| format!("{v:?}")));
            d.extend(by_singleton(stringify!($t), l, c, |w| {
                w.try_get::<&$t>(|v| format!("{v:?}")).unwrap_or_else(|| format!("{:?}", <$t>::default()))
            }));
            d
        }))
    };
    ($t:ident, tag) => {
        row!($t, Collected, None, Some(|l: &World, c: &World| by_entity(stringify!($t), l, c, |w, e| {
            e.entity_view(w).has($t).then(String::new)
        })))
    };
    ($t:ident, derived) => {
        row!($t, Rederived, None, None)
    };
    ($t:ident, session) => {
        row!($t, SessionOnly, Some(SESSION), None)
    };
}

/// The census: one row for each component type of this crate.
#[must_use]
pub fn rows() -> Vec<Row> {
    vec![
        row!(Name, entity),
        row!(Location, entity),
        row!(Facets, entity),
        row!(Revision, entity),
        row!(GeoSig, derived),
        row!(FeatureNamesMemo, derived),
        row!(ReducedFidelity, entity),
        row!(FidelityVouched, entity),
        row!(StepBudget, entity),
        row!(StepSource, entity),
        row!(ModelSource, Collected, Some(MODEL_BASE), Some(|l: &World, c: &World| by_entity("ModelSource", l, c, |w, e| {
            e.entity_view(w).try_get::<&ModelSource>(|m| format!("{} {}", m.path, m.sha256))
        }))),
        row!(MeshOpen, entity),
        row!(SolidRanges, entity),
        row!(SourceFaces, entity),
        row!(BrepFaces, entity),
        row!(StockDef, entity),
        row!(CopiedStock, tag),
        row!(StockSourceOnly, Collected, Some(ACKNOWLEDGEMENT), Some(|l: &World, c: &World| by_entity("StockSourceOnly", l, c, |w, e| {
            e.entity_view(w).try_get::<&StockSourceOnly>(|v| format!("{v:?}"))
        }))),
        row!(StockMaterial, entity),
        row!(GeomPrintMemo, derived),
        row!(Wcs, tag),
        row!(Sketch, entity),
        row!(WcsFlip, entity),
        row!(ToolDef, entity),
        row!(ToolPickerRevisions, session),
        row!(FirstTraverseCache, derived),
        row!(ToolBody, entity),
        row!(ToolCutter, entity),
        row!(DocumentComponents, singleton),
        row!(ToolAssembly, entity),
        row!(Operation, entity),
        row!(OperationMeta, entity),
        row!(ProgramEntry, entity),
        row!(PatternDef, entity),
        row!(ModelGroupDef, entity),
        row!(GeometryDef, entity),
        row!(Toolpath, entity),
        row!(ProbeResults, entity),
        row!(GenFailure, entity),
        row!(Units, singleton),
        row!(MachineDef, singleton),
        row!(PostRef, both),
        row!(PostSource, both),
        row!(PostOptions, singleton),
        row!(PostScriptOptions, singleton),
        row!(ProgramInfo, singleton),
        row!(DocumentWorkOffset, singleton),
        row!(WorkMaterialDef, singleton),
        row!(RibbonPins, singleton),
        row!(SetupDef, entity),
        row!(ActiveSetup, singleton),
        row!(FixtureDef, entity),
        row!(FixtureClearanceThreshold, singleton),
        row!(ModeledThreads, entity),
        row!(PlannerChoice, SessionOnly, Some(PLANNER), None),
    ]
}

/// Refuse a world that holds, on any entity or as a singleton, a
/// component of ours that the census does not class, or one whose value
/// a copy cannot hold. Components of flecs itself are not ours.
pub fn guard(world: &World) -> Result<(), NotCopyable> {
    let rows = rows();
    let mut unclassified = Vec::new();
    let mut blocked = Vec::new();
    world.each_entity::<&flecs::Component>(|e, _| {
        if world.count(e.id()) <= 0 {
            return;
        }
        // A component without a name cannot be matched to a row: it is
        // unclassified (fail closed).
        let Some(path) = e.path_w_sep("::", "") else {
            unclassified.push(format!("without a name (id {:?})", e.id()));
            return;
        };
        if path.starts_with("flecs::") {
            return;
        }
        match rows.iter().find(|r| r.path == path) {
            None => unclassified.push(path),
            Some(r) if r.blocks() => blocked.push(r.name.to_owned()),
            Some(_) => {}
        }
    });
    if let Some(first) = unclassified.first() {
        return Err(NotCopyable::new(format!("unclassified component {first}")));
    }
    if let Some(first) = blocked.first() {
        return Err(NotCopyable::new(format!("the copy cannot hold the session value of {first}")));
    }
    Ok(())
}

/// Each named entity's value as `read` shows it, by name. An unnamed entity
/// is not compared here; a difference in its collected values still shows in
/// the fixed-point text compare of `Staged::into_world`.
fn values(world: &World, read: &impl Fn(&World, Entity) -> Option<String>) -> BTreeMap<String, String> {
    model::named_entities(world).into_iter().filter_map(|(name, e)| read(world, e).map(|v| (name, v))).collect()
}

fn by_entity(name: &str, live: &World, copy: &World, read: impl Fn(&World, Entity) -> Option<String>) -> Vec<String> {
    let (a, b) = (values(live, &read), values(copy, &read));
    let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    names
        .into_iter()
        .filter(|n| a.get(*n) != b.get(*n))
        .map(|n| format!("{name} on {n}: live {:?}, copy {:?}", a.get(n), b.get(n)))
        .collect()
}

fn by_singleton(name: &str, live: &World, copy: &World, read: impl Fn(&World) -> String) -> Vec<String> {
    let (a, b) = (read(live), read(copy));
    if a == b {
        Vec::new()
    } else {
        vec![format!("{name} singleton: live {a}, copy {b}")]
    }
}

#[cfg(test)]
#[path = "census_tests.rs"]
mod tests;
