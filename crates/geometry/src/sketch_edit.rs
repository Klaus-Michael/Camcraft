//! Sketch edits: move chains of a drawing to another layer, and split a drawing that holds
//! several parts into one drawing for each part.
//!
//! Provenance: our own design for issue 4581 over this crate's sketch data (issue 1862) and
//! sketch chaining (issue 1861). The behaviour (an operator moves contours to a layer, and
//! breaks up a drawing that was nested by hand) is the one the public SheetCam TNG user manual
//! describes; no vendor code or output was consulted.
//!
//! Contract. An edit never changes a coordinate and never drops or adds a primitive: it gives a
//! new [`SketchData`] built through `SketchData::from_parts`, so the chains of the result are
//! always the chains of its primitives. An edit that would change which primitives form which
//! chain is refused by name. This module has no file I/O and no application state.

use crate::drawing::{ImportSummary, LayeredEntity as LayeredPrimitive};
use crate::sketch_chains::{ChainError, ChainId, ClosedChain, SketchChainRef, SketchChains};
use crate::sketch_data::{SketchData, SketchError};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The longest layer name, in characters (the limit of a DXF symbol name).
pub const MAX_LAYER_NAME: usize = 255;

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum SketchEditError {
    #[error(
        "the layer name is not usable: a layer name has 1 to 255 characters, is not blank and has no control character"
    )]
    LayerName,
    #[error("chain {chain} is not in the drawing")]
    UnknownChain { chain: ChainId },
    #[error("nothing to move: each named chain is already on layer '{layer}'")]
    NoChange { layer: String },
    #[error(
        "chain {chain} cannot move to layer '{layer}': it would join or repeat geometry on that layer, and the chains of the drawing would change"
    )]
    ChangesChains { chain: ChainId, layer: String },
    #[error(
        "the drawing has primitives that form no chain ({error}): a split needs each primitive in a closed loop"
    )]
    Unchained { error: ChainError },
    #[error(
        "chain {chain} on layer '{layer}' is open: a part is a closed outer loop with its holes, so a split needs closed loops only"
    )]
    OpenChain { chain: ChainId, layer: String },
    #[error("the parts cannot be told apart: {error}")]
    Ambiguous { error: ChainError },
    #[error("the drawing has one top-level loop: there is no second part to split off")]
    OnePart,
    #[error("the split would change the chains of the drawing")]
    Inconsistent,
    #[error(transparent)]
    Sketch(#[from] SketchError),
}

/// The result of [`move_chains`].
#[derive(Clone, Debug, PartialEq)]
pub struct LayerMove {
    pub data: SketchData,
    /// Each chain that moved: its identity before and after. An identity names the layer, so a
    /// moved chain always gets a new one.
    pub moved: Vec<(ChainId, ChainId)>,
}

/// The sorted input indices of a chain's primitives.
fn indices(chain: SketchChainRef<'_>) -> Vec<usize> {
    let segments = match chain {
        SketchChainRef::Closed(c) => &c.segments,
        SketchChainRef::Open(c) => &c.segments,
    };
    let mut out: Vec<usize> = segments.iter().map(|s| s.primitive).collect();
    out.sort_unstable();
    out
}

/// Which primitives form which chain, without the layers: (closed, indices) of each chain.
fn shape(chains: &SketchChains) -> BTreeSet<(bool, Vec<usize>)> {
    chains
        .all()
        .map(|c| (matches!(c, SketchChainRef::Closed(_)), indices(c)))
        .collect()
}

/// Move `chains` to `layer`, which is made when the drawing does not have it. With no chain
/// named, only the new layer is made. A chain that is already on `layer` stays as it is.
///
/// # Errors
/// A layer name that is not usable, a chain that is not in the drawing, a call that changes
/// nothing, and a move that would join the chain to geometry on the target layer or repeat it.
pub fn move_chains(
    data: &SketchData,
    chains: &[ChainId],
    layer: &str,
) -> Result<LayerMove, SketchEditError> {
    let usable = !layer.trim().is_empty()
        && layer.chars().count() <= MAX_LAYER_NAME
        && !layer.chars().any(char::is_control);
    if !usable {
        return Err(SketchEditError::LayerName);
    }
    let mut picked: Vec<(ChainId, Vec<usize>)> = Vec::new();
    for &id in chains {
        let chain = data
            .chains()
            .find(id)
            .ok_or(SketchEditError::UnknownChain { chain: id })?;
        if chain.layer() != layer && picked.iter().all(|(seen, _)| *seen != id) {
            picked.push((id, indices(chain)));
        }
    }
    if picked.is_empty() && data.layers().iter().any(|l| l == layer) {
        return Err(SketchEditError::NoChange {
            layer: layer.to_owned(),
        });
    }
    let mut primitives = data.primitives().to_vec();
    for index in picked.iter().flat_map(|(_, indices)| indices) {
        if let Some(item) = primitives.get_mut(*index) {
            item.layer = layer.to_owned();
        }
    }
    let mut layers = data.layers().to_vec();
    layers.push(layer.to_owned());
    let next = SketchData::from_parts(
        primitives,
        layers,
        data.units(),
        Some(data.join_tolerance()),
        data.summary().clone(),
    )?;
    // The same primitives must form the same chains: a chain that met another one on the
    // target layer, or repeated one there, is a different drawing.
    let now: HashMap<Vec<usize>, ChainId> = next
        .chains()
        .all()
        .map(|c| (indices(c), c.id()))
        .collect();
    let same = shape(next.chains()) == shape(data.chains())
        && next.chains().rejected.len() == data.chains().rejected.len();
    let mut moved = Vec::with_capacity(picked.len());
    for (id, indices) in &picked {
        match now.get(indices) {
            Some(new) if same => moved.push((*id, *new)),
            _ => {
                return Err(SketchEditError::ChangesChains {
                    chain: *id,
                    layer: layer.to_owned(),
                });
            }
        }
    }
    Ok(LayerMove { data: next, moved })
}

/// The top-level loop that `chain` lies in: `chain` itself at depth 0.
fn root_of<'a>(
    chain: &'a ClosedChain,
    by_id: &HashMap<ChainId, &'a ClosedChain>,
) -> Result<&'a ClosedChain, SketchEditError> {
    let mut at = chain;
    // A parent chain is one level up, so the walk ends within the number of chains.
    for _ in 0..=by_id.len() {
        let nesting = at
            .nesting
            .as_ref()
            .map_err(|error| SketchEditError::Ambiguous {
                error: error.clone(),
            })?;
        match nesting.parent {
            None => return Ok(at),
            Some(parent) => at = by_id.get(&parent).ok_or(SketchEditError::Inconsistent)?,
        }
    }
    Err(SketchEditError::Inconsistent)
}

/// Split a drawing of several parts: one drawing for each top-level closed loop, with every
/// loop that lies in it (its holes, the islands in them, on any layer). The parts keep their
/// coordinates, layers, units and join tolerance, and are ordered by where their top-level
/// loop starts (x, then y). The import summary is the first drawing's, so a part has none.
///
/// # Errors
/// A drawing with primitives that form no chain, with an open chain, with loops that cross or
/// touch, or with only one top-level loop. Nothing is dropped to make a split possible.
pub fn split_parts(data: &SketchData) -> Result<Vec<SketchData>, SketchEditError> {
    let chains = data.chains();
    if let Some(rejected) = chains.rejected.first() {
        return Err(SketchEditError::Unchained {
            error: rejected.error.clone(),
        });
    }
    if let Some(open) = chains.open.first() {
        return Err(SketchEditError::OpenChain {
            chain: open.id,
            layer: open.layer.clone(),
        });
    }
    let by_id: HashMap<ChainId, &ClosedChain> = chains.closed.iter().map(|c| (c.id, c)).collect();
    let mut groups: BTreeMap<ChainId, Vec<usize>> = BTreeMap::new();
    for chain in &chains.closed {
        let root = root_of(chain, &by_id)?;
        groups
            .entry(root.id)
            .or_default()
            .extend(indices(SketchChainRef::Closed(chain)));
    }
    if groups.len() < 2 {
        return Err(SketchEditError::OnePart);
    }
    let start = |id: &ChainId| {
        by_id
            .get(id)
            .and_then(|c| c.segments.first())
            .map_or((0.0, 0.0), |s| (s.start.x, s.start.y))
    };
    let mut order: Vec<(ChainId, Vec<usize>)> = groups.into_iter().collect();
    order.sort_by(|(a, _), (b, _)| {
        let ((ax, ay), (bx, by)) = (start(a), start(b));
        ax.total_cmp(&bx).then(ay.total_cmp(&by)).then(a.cmp(b))
    });
    let mut parts = Vec::with_capacity(order.len());
    for (_, mut indices) in order {
        indices.sort_unstable();
        let primitives: Vec<LayeredPrimitive> = indices
            .iter()
            .filter_map(|i| data.primitives().get(*i).cloned())
            .collect();
        let part = SketchData::from_parts(
            primitives,
            Vec::new(),
            data.units(),
            Some(data.join_tolerance()),
            ImportSummary::default(),
        )?;
        parts.push(part);
    }
    // Every primitive is in exactly one part, and the parts hold the drawing's chains.
    let primitives: usize = parts.iter().map(|p| p.primitives().len()).sum();
    let mut ids: Vec<ChainId> = parts
        .iter()
        .flat_map(|p| p.chains().all().map(SketchChainRef::id))
        .collect();
    let mut before: Vec<ChainId> = chains.closed.iter().map(|c| c.id).collect();
    ids.sort_unstable();
    before.sort_unstable();
    let clean = parts
        .iter()
        .all(|p| p.chains().open.is_empty() && p.chains().rejected.is_empty());
    if primitives != data.primitives().len() || ids != before || !clean {
        return Err(SketchEditError::Inconsistent);
    }
    Ok(parts)
}
