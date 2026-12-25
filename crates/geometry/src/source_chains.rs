//! Chain picks that follow the SolidCraft faces they join (#4215): given
//! two revisions of one model, each with its source face record
//! ([`crate::source_faces`]), find the one new chain that joins the same
//! SolidCraft faces as a chain pick whose geometry-hash id went missing.
//!
//! Provenance: our own design (#4215, `docs/decisions/4215-sc-chain-name-follow.md`).
//! SolidCraft names an edge by the two faces it joins (its fillet face
//! `F3:blend(F2:side:b|F2:side:c)` is one example), read from its
//! published model cache as in [`crate::source_follow`]. The match is
//! plain set equality. No vendor material consulted.
//!
//! ## The law here
//!
//! The law of [`crate::source_follow`], for edges:
//!
//! - The names of a chain are one pair for each of its edges: the
//!   SolidCraft names of the record faces on the two sides of the edge.
//!   Every edge must lie between exactly two facets, of two different
//!   record faces. The chain's signature is its closed flag and the set
//!   of its pairs, so walk direction, start point and chord count do not
//!   matter.
//! - A pick keeps its unit: the tangent chain, the run or the lone edge
//!   that its id names, in the order of `feature::resolve_chain`. It
//!   follows only to a new chain of the same unit.
//! - Only chains a click can land on count, in both revisions: the caller
//!   names the pickable edges.
//! - The old chain is the only pickable chain of its unit with its
//!   signature, and every one of its names is verified. No two of the
//!   faces it joins have one name, else the names do not say which faces
//!   it joined. A new chain like that is never a candidate. Exactly one new
//!   pickable chain of the same unit has the same signature (a record
//!   face's `former` name counts as its name). That chain was not in the
//!   old revision, its names are verified, and it answers to the names of
//!   no other old chain.
//!
//! Anything else is a [`ChainLost`] verdict with its reason: the pick
//! stays as it is and generation refuses it, exactly as before #4215.

use std::cell::OnceCell;
use std::collections::BTreeSet;

use crate::geometry::feature::{self, Chain, ChainId, Features};
use crate::source_faces::{FaceName, SourceFaces};

/// What a chain pick stores, in the order `feature::resolve_chain` tries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// The tangent-continuous chain.
    Chain,
    /// One straight stretch or one arc of a chain.
    Run,
    /// One feature edge on its own (the Alt pick).
    Edge,
}

const UNITS: [Unit; 3] = [Unit::Chain, Unit::Run, Unit::Edge];

/// Why a chain pick did not follow its names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainLost {
    /// The old chain runs along the mesh's own triangles, not a model edge.
    NotPickable,
    /// An edge of the old chain does not lie between two facets that both
    /// have a record face (a sheet rim, a fold of three facets).
    Unnamed,
    /// An edge of the old chain lies inside one SolidCraft face (a crease
    /// of a coarse curved face).
    InsideFace,
    /// SolidCraft did not verify this name of the old chain.
    Unverified(String),
    /// Two of the faces the old chain joins have one name, so the names do
    /// not say which faces it joined.
    NameTwice,
    /// Another chain of the same unit joined the same faces before.
    TwinNames,
    /// No new chain joins these faces.
    NoMatch,
    /// This many new chains of the same unit join these faces.
    Many(usize),
    /// The new chains that join these faces are closed where the pick was
    /// open, or open where it was closed.
    ClosedChanged,
    /// Only a chain of another unit joins these faces now: the edge was
    /// joined to its neighbours, or split from them.
    UnitChanged,
    /// The only new chain that joins these faces was in the old revision
    /// too (in any unit), under other names.
    NotNew,
    /// The only new chain that joins these faces also answers to the names
    /// of another old chain (through a `former` name).
    Shared,
    /// SolidCraft did not verify a name of the only new chain.
    NewUnverified,
}

/// What the follow says about one chain pick whose id went missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainVerdict {
    /// The old chain's pairs of SolidCraft names, each as `a | b`, sorted;
    /// empty when it had none.
    pub names: Vec<String>,
    /// The new id, or why there is none.
    pub to: Result<ChainId, ChainLost>,
}

/// One pair of record faces, the smaller index first.
type Pair = (u32, u32);

/// One chain of a revision: its id, its closed flag, whether a click can
/// land on it, and its record-face pairs (sorted, no repeats) or why it
/// has none.
struct Entry {
    id: ChainId,
    closed: bool,
    pickable: bool,
    pairs: Result<Vec<Pair>, ChainLost>,
}

/// One revision of a model, indexed for the chain follow. The lone-edge
/// unit is listed on first need only: most picks never reach it.
pub struct ChainRevision<'a> {
    features: &'a Features,
    record: &'a SourceFaces,
    pickable: Vec<u32>,
    chains: Vec<Entry>,
    runs: Vec<Entry>,
    edges: OnceCell<Vec<Entry>>,
}

impl<'a> ChainRevision<'a> {
    /// Index `features` with `record`. `pickable` lists the indexes into
    /// `features.edges` that a click can land on. `None` when the record
    /// does not tile the facets the features were built from: a record
    /// that speaks for other facets is never read.
    #[must_use]
    pub fn new(features: &'a Features, record: &'a SourceFaces, pickable: &[u32]) -> Option<Self> {
        if !record.tiles(features.facet_face.len()) {
            return None;
        }
        let mut pickable = pickable.to_vec();
        pickable.sort_unstable();
        pickable.dedup();
        // #6930: the chains of the pick graph, on the same source sides.
        let sides = feature::source_sides(features, &pickable, |t| record.face_of(t));
        let mut rev = ChainRevision {
            features,
            record,
            pickable,
            chains: Vec::new(),
            runs: Vec::new(),
            edges: OnceCell::new(),
        };
        rev.chains = rev.index(feature::chains_in(features, Some(&sides)));
        rev.runs = rev.index(feature::edge_runs_in(features, Some(&sides)));
        Some(rev)
    }

    fn index(&self, list: Vec<Chain>) -> Vec<Entry> {
        list.into_iter()
            .map(|c| Entry {
                id: c.id,
                closed: c.closed,
                pickable: self.is_pickable(&c.edges),
                pairs: self.pairs_of(&c.edges),
            })
            .collect()
    }

    fn is_pickable(&self, edges: &[u32]) -> bool {
        !edges.is_empty() && edges.iter().all(|e| self.pickable.binary_search(e).is_ok())
    }

    /// The record-face pairs of `edges`, sorted, or why there are none.
    fn pairs_of(&self, edges: &[u32]) -> Result<Vec<Pair>, ChainLost> {
        let side = |t: u32| usize::try_from(t).ok().and_then(|t| self.record.face_of(t));
        let mut set: BTreeSet<Pair> = BTreeSet::new();
        for &i in edges {
            let e = usize::try_from(i)
                .ok()
                .and_then(|i| self.features.edges.get(i))
                .ok_or(ChainLost::Unnamed)?;
            if e.n_facets != 2 {
                return Err(ChainLost::Unnamed);
            }
            let [t0, t1, _] = e.facets;
            let (Some(a), Some(b)) = (side(t0), side(t1)) else {
                return Err(ChainLost::Unnamed);
            };
            if a == b {
                return Err(ChainLost::InsideFace);
            }
            set.insert((a.min(b), a.max(b)));
        }
        if set.is_empty() {
            return Err(ChainLost::Unnamed);
        }
        Ok(set.into_iter().collect())
    }

    fn entries(&self, unit: Unit) -> &[Entry] {
        match unit {
            Unit::Chain => &self.chains,
            Unit::Run => &self.runs,
            Unit::Edge => self
                .edges
                .get_or_init(|| self.index(feature::lone_edge_runs(self.features))),
        }
    }

    /// The first unit, in `resolve_chain`'s order, that holds `id`, and
    /// that chain.
    fn find(&self, id: ChainId) -> Option<(Unit, &Entry)> {
        UNITS
            .iter()
            .find_map(|&u| self.entries(u).iter().find(|e| e.id == id).map(|e| (u, e)))
    }

    fn name(&self, r: u32) -> Option<&FaceName> {
        usize::try_from(r)
            .ok()
            .and_then(|i| self.record.names.get(i))
    }

    /// The pairs as SolidCraft names, each pair and the list sorted, no
    /// repeats; `None` when an index passes the name list.
    fn key(&self, pairs: &[Pair]) -> Option<Vec<(&str, &str)>> {
        let mut out: Vec<(&str, &str)> = Vec::with_capacity(pairs.len());
        for &(a, b) in pairs {
            let (a, b) = (self.name(a)?.name.as_str(), self.name(b)?.name.as_str());
            out.push(if a <= b { (a, b) } else { (b, a) });
        }
        out.sort_unstable();
        out.dedup();
        Some(out)
    }

    /// The first name of `pairs` that SolidCraft did not verify.
    fn unverified(&self, pairs: &[Pair]) -> Option<String> {
        pairs
            .iter()
            .flat_map(|&(a, b)| [a, b])
            .find(|&r| !self.name(r).is_some_and(|n| n.verified))
            .map(|r| self.name(r).map(|n| n.name.clone()).unwrap_or_default())
    }

    /// The names `key` and the record-face pairs `pairs` say the same
    /// edges: each pair of names is the names (or former names) of one
    /// pair of faces, and each pair of faces answers to one pair of names.
    fn answers(&self, key: &[(&str, &str)], pairs: &[Pair]) -> bool {
        let alias = |r: u32, n: &str| {
            self.name(r)
                .is_some_and(|f| f.name == n || f.former.as_deref() == Some(n))
        };
        let same = |&(r0, r1): &Pair, &(a, b): &(&str, &str)| {
            (alias(r0, a) && alias(r1, b)) || (alias(r0, b) && alias(r1, a))
        };
        !pairs.is_empty()
            && key.iter().all(|k| pairs.iter().any(|p| same(p, k)))
            && pairs.iter().all(|p| key.iter().any(|k| same(p, k)))
    }

    /// The pickable chains of `unit` that answer to `key`, with the
    /// closed flag `closed` when one is given. A chain that joins two faces
    /// with one name is never a candidate: its names do not say which
    /// faces it joins.
    fn candidates(&self, unit: Unit, key: &[(&str, &str)], closed: Option<bool>) -> Vec<&Entry> {
        self.entries(unit)
            .iter()
            .filter(|e| e.pickable && closed.is_none_or(|c| e.closed == c))
            .filter(|e| {
                e.pairs
                    .as_deref()
                    .is_ok_and(|p| self.names_apart(p) && self.answers(key, p))
            })
            .collect()
    }

    /// Each pair of `pairs` has its own pair of names: no two record faces
    /// with one name blur the chain's names.
    fn names_apart(&self, pairs: &[Pair]) -> bool {
        self.key(pairs).is_some_and(|k| k.len() == pairs.len())
    }
}

/// `a | b` for each pair of names.
fn shown(key: &[(&str, &str)]) -> Vec<String> {
    key.iter().map(|(a, b)| format!("{a} | {b}")).collect()
}

/// Where a chain pick with `id` goes from `old` to `new`. `None` when it
/// has nothing to follow: the id still resolves in `new` (the chain is
/// carried, and the pick is untouched), or it was not in `old` either
/// (the pick was lost before this import).
#[must_use]
pub fn follow(old: &ChainRevision, new: &ChainRevision, id: ChainId) -> Option<ChainVerdict> {
    if new.find(id).is_some() {
        return None;
    }
    let (unit, entry) = old.find(id)?;
    let lost = |names: Vec<String>, why: ChainLost| {
        Some(ChainVerdict {
            names,
            to: Err(why),
        })
    };
    if !entry.pickable {
        return lost(Vec::new(), ChainLost::NotPickable);
    }
    let pairs = match &entry.pairs {
        Ok(p) => p.as_slice(),
        Err(why) => return lost(Vec::new(), why.clone()),
    };
    let Some(key) = old.key(pairs) else {
        return lost(Vec::new(), ChainLost::Unnamed);
    };
    let names = shown(&key);
    if let Some(name) = old.unverified(pairs) {
        return lost(names, ChainLost::Unverified(name));
    }
    if key.len() != pairs.len() {
        return lost(names, ChainLost::NameTwice);
    }
    let twins = old
        .entries(unit)
        .iter()
        .filter(|e| e.pickable && e.closed == entry.closed)
        .filter(|e| {
            e.pairs
                .as_deref()
                .ok()
                .and_then(|p| old.key(p))
                .is_some_and(|k| k == key)
        })
        .count();
    if twins > 1 {
        return lost(names, ChainLost::TwinNames);
    }
    let found = new.candidates(unit, &key, Some(entry.closed));
    let to = match found.as_slice() {
        [] => Err(
            if !new.candidates(unit, &key, Some(!entry.closed)).is_empty() {
                ChainLost::ClosedChanged
            } else if UNITS
                .iter()
                .filter(|&&u| u != unit)
                .any(|&u| !new.candidates(u, &key, None).is_empty())
            {
                ChainLost::UnitChanged
            } else {
                ChainLost::NoMatch
            },
        ),
        [one] if old.find(one.id).is_some() => Err(ChainLost::NotNew),
        [one]
            if !one
                .pairs
                .as_deref()
                .is_ok_and(|p| new.unverified(p).is_none()) =>
        {
            Err(ChainLost::NewUnverified)
        }
        [one] if claimants(old, new, unit, one) > 1 => Err(ChainLost::Shared),
        [one] => Ok(one.id),
        many => Err(ChainLost::Many(many.len())),
    };
    Some(ChainVerdict { names, to })
}

/// How many pickable old chains of `unit`, with `one`'s closed flag,
/// the new chain `one` answers to by name: the pick's own, and any other
/// whose names it carries through a `former` name. More than one, and two
/// picks would meet on one chain.
fn claimants(old: &ChainRevision, new: &ChainRevision, unit: Unit, one: &Entry) -> usize {
    let Ok(pairs) = one.pairs.as_deref() else {
        return 0;
    };
    old.entries(unit)
        .iter()
        .filter(|e| e.pickable && e.closed == one.closed)
        .filter(|e| {
            e.pairs
                .as_deref()
                .ok()
                .and_then(|p| old.key(p))
                .is_some_and(|k| new.answers(&k, pairs))
        })
        .count()
}

mod reason;

#[cfg(test)]
mod tests;
