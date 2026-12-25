//! Chain resolution memoized per feature set (#2235): `feature::
//! resolve_chain` walks the whole model's chains (and its runs and lone
//! edges) on every call, and the operation page, the overlay and the
//! selection account call it per picked chain on every frame. Our own
//! design notes; the `Weak` identity key is the law of
//! `pick::feature_graph_shared`. No vendor material consulted.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, Weak};

use crate::geometry::feature::{self, Chain, ChainId, Features, SourceSides};

/// How many live feature sets the memo remembers.
const CAP: usize = 32;

/// One feature set and its source sides, if any (weak: they never keep a
/// model alive), and the full chain index built in one walk (#8522).
type Entry = (Weak<Features>, Option<Weak<[SourceSides]>>, Arc<HashMap<ChainId, Chain>>);

thread_local! {
    static MEMO: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    /// Real `feature::resolve_chain` walks on this thread - the counter
    /// the #2235 pins read.
    static WALKS: Cell<u64> = const { Cell::new(0) };
}

/// [`feature::resolve_chain`] for a shared feature set, memoized by the
/// set's allocation and the id. The held `Weak` keeps the address from
/// being reused, and `Features` behind an `Arc` never changes, so a hit
/// is the answer a fresh walk gives. Pure fuel: correctness is
/// independent of hits.
#[must_use]
pub fn resolve_chain(features: &Arc<Features>, id: ChainId) -> Option<Chain> {
    resolve_chain_in(features, None, id)
}

/// Every resolvable chain of `features` with `sides`, indexed in at most
/// one walk per `(features, sides)` allocation (#8522).
#[must_use]
pub fn chain_index_in(
    features: &Arc<Features>,
    sides: Option<&Arc<[SourceSides]>>,
) -> Arc<HashMap<ChainId, Chain>> {
    let key = Arc::downgrade(features);
    let skey = sides.map(Arc::downgrade);
    let same = |w: &Weak<Features>, s: &Option<Weak<[SourceSides]>>| {
        w.ptr_eq(&key)
            && match (s, &skey) {
                (None, None) => true,
                (Some(a), Some(b)) => a.ptr_eq(b),
                _ => false,
            }
    };
    let hit = MEMO.with(|m| {
        let mut m = m.borrow_mut();
        m.retain(|(w, s, _)| w.strong_count() > 0 && s.as_ref().is_none_or(|s| s.strong_count() > 0));
        m.iter().find(|(w, s, _)| same(w, s)).map(|(_, _, map)| Arc::clone(map))
    });
    if let Some(index) = hit {
        return index;
    }
    WALKS.with(|n| n.set(n.get().saturating_add(1)));
    let index = Arc::new(feature::chain_index_in(features, sides.map(|s| &**s)));
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if let Some((_, _, map)) = m.iter_mut().find(|(w, s, _)| same(w, s)) {
            *map = Arc::clone(&index);
        } else {
            if m.len() >= CAP {
                m.remove(0);
            }
            m.push((key.clone(), skey.clone(), Arc::clone(&index)));
        }
    });
    index
}

/// [`resolve_chain`] with the source sides of the graph the pick was made
/// on (#6930, `feature::resolve_chain_in`), memoized by both allocations.
/// Callers with a world use `pick::resolve_chain_of`, which finds them.
#[must_use]
pub fn resolve_chain_in(features: &Arc<Features>, sides: Option<&Arc<[SourceSides]>>, id: ChainId) -> Option<Chain> {
    chain_index_in(features, sides).get(&id).cloned()
}

/// How many real chain walks [`resolve_chain`] made on this thread.
#[must_use]
pub fn chain_walks() -> u64 {
    WALKS.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{chain_walks, resolve_chain};
    use crate::geometry::feature::{self, features_of_facets};
    use crate::geometry::{Point3, cube};

    #[test]
    fn a_hit_answers_what_a_fresh_walk_answers_and_walks_once() {
        let tris = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 5.0)).facets;
        let f = Arc::new(features_of_facets(&tris));
        let ids: Vec<_> = feature::chains(&f).into_iter().map(|c| c.id).collect();
        assert!(!ids.is_empty(), "a box has edge chains");
        let before = chain_walks();
        for &id in &ids {
            let fresh = feature::resolve_chain(&f, id).map(|c| c.edges);
            assert_eq!(resolve_chain(&f, id).map(|c| c.edges), fresh);
            assert_eq!(resolve_chain(&f, id).map(|c| c.edges), fresh);
        }
        assert!(resolve_chain(&f, 12345).is_none());
        assert!(resolve_chain(&f, 12345).is_none(), "a miss is answered from the same index");
        assert_eq!(chain_walks() - before, 1, "one walk indexes every chain and miss of the model");
        // A new feature set (a landing) is a new key: it walks again.
        let g = Arc::new(features_of_facets(&tris));
        let before = chain_walks();
        let _ = resolve_chain(&g, ids[0]);
        assert_eq!(chain_walks() - before, 1, "another allocation never reads this one's answers");
    }
}
