//! Bounded edge-budget cache for per-plane `IndexedSlice` entries (#7515).
//!
//! Keeps the live edges of the sections that only this cache holds under
//! `max_edges`, with FIFO eviction. An evicted plane is sliced again from the
//! same facets when a law asks for it, so eviction costs time and never moves
//! a finding. Two kinds of entry are never evicted: a failed slice (`None`),
//! which must fail closed on every later read (#7677), and a section that a
//! prismatic slab shares, which `slab_cache` holds anyway (#3831).
//! Provenance: our own bounded cache over `Rest`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use super::IndexedSlice;
use crate::geo2d::Region;

/// The edge budget of the sections that only this cache holds. The process
/// takes about 26 bytes for each edge (#7515, a 90 mm relief), so this is about
/// 10 GB. It is large on purpose: law (d) reads the planes again, so a budget
/// below the edges of a job slices the model again and again (#7515: 12
/// times the verify time on a 50 mm relief with a budget of 2 million).
/// The bound is for the job that would else use all the memory of the host.
pub(super) const DEFAULT_MAX_EDGES: usize = 400_000_000;

/// Total number of polygon edges in `region`.
pub(super) fn region_edges(region: &Region) -> usize {
    region.loops().iter().map(|l| l.points().len()).sum()
}

pub(super) struct IslandCache {
    map: RefCell<HashMap<u64, Option<Rc<IndexedSlice>>>>,
    order: RefCell<VecDeque<(u64, usize)>>,
    edges: Cell<usize>,
    max_edges: usize,
    #[cfg(test)]
    evictions: Cell<usize>,
}

impl IslandCache {
    pub(super) fn new() -> Self {
        Self::with_budget(DEFAULT_MAX_EDGES)
    }

    pub(super) fn with_budget(max_edges: usize) -> Self {
        Self {
            map: RefCell::new(HashMap::new()),
            order: RefCell::new(VecDeque::new()),
            edges: Cell::new(0),
            max_edges,
            #[cfg(test)]
            evictions: Cell::new(0),
        }
    }

    pub(super) fn get(&self, key: u64) -> Option<Option<Rc<IndexedSlice>>> {
        self.map.borrow().get(&key).cloned()
    }

    /// Keep `value` for plane `key`. `shared` says that `slab_cache` holds
    /// the same section: it then costs nothing here, and to evict it would
    /// free nothing.
    pub(super) fn insert(&self, key: u64, value: Option<Rc<IndexedSlice>>, shared: bool) {
        let mut map = self.map.borrow_mut();
        if map.contains_key(&key) {
            return;
        }
        if let Some(slice) = value.as_ref().filter(|_| !shared) {
            let cost = region_edges(slice.region());
            let mut order = self.order.borrow_mut();
            let mut total = self.edges.get();
            while total.saturating_add(cost) > self.max_edges
                && let Some((old_key, old_cost)) = order.pop_front()
            {
                map.remove(&old_key);
                total = total.saturating_sub(old_cost);
                #[cfg(test)]
                self.evictions.set(self.evictions.get().saturating_add(1));
            }
            order.push_back((key, cost));
            self.edges.set(total.saturating_add(cost));
        }
        map.insert(key, value);
    }
}

#[cfg(test)]
impl super::Rest<'_, '_> {
    /// This rest with an island cache of `max_edges`, for the tests that
    /// compare the findings with and without evictions.
    pub(in crate::verify) fn with_island_budget(self, max_edges: usize) -> Self {
        Self { island_cache: IslandCache::with_budget(max_edges), ..self }
    }

    /// How many sections the island cache evicted.
    pub(in crate::verify) fn island_evictions(&self) -> usize {
        self.island_cache.evictions.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::{Loop, Point2};

    fn square(s: f64) -> Rc<IndexedSlice> {
        let l = Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(s, 0.0),
            Point2::new(s, s),
            Point2::new(0.0, s),
        ])
        .expect("square");
        Rc::new(IndexedSlice::new(Region::new(vec![l]).expect("region")))
    }

    #[test]
    fn fifo_eviction_keeps_edges_within_budget_and_keeps_failed_tombstones() {
        let cache = IslandCache::with_budget(8); // fits 2 squares (4 edges each)
        cache.insert(99, None, false); // tombstone
        cache.insert(1, Some(square(10.0)), false);
        cache.insert(2, Some(square(20.0)), false);
        assert_eq!((cache.edges.get(), cache.evictions.get()), (8, 0));
        cache.insert(3, Some(square(30.0)), false);
        assert_eq!((cache.edges.get(), cache.evictions.get()), (8, 1));
        assert!(cache.get(1).is_none(), "oldest live slice evicted");
        assert!(cache.get(2).is_some() && cache.get(3).is_some());
        assert!(matches!(cache.get(99), Some(None)), "failed tombstone kept forever");
    }

    /// Many planes of a ramp hold the one section of their slab. They fill
    /// no budget, so they push out no plane that has its own section.
    #[test]
    fn a_section_that_a_slab_shares_costs_nothing_and_stays() {
        let cache = IslandCache::with_budget(8);
        cache.insert(1, Some(square(10.0)), false);
        let slab = square(20.0);
        for key in 100..200 {
            cache.insert(key, Some(slab.clone()), true);
        }
        assert_eq!((cache.edges.get(), cache.evictions.get()), (4, 0));
        assert!(cache.get(1).is_some(), "the flat plane's own section stays");
        cache.insert(2, Some(square(30.0)), false);
        cache.insert(3, Some(square(40.0)), false);
        assert_eq!((cache.edges.get(), cache.evictions.get()), (8, 1));
        assert!(cache.get(1).is_none(), "only an own section is evicted");
        assert!((100..200).all(|key| cache.get(key).is_some()), "no shared section is evicted");
    }
}
