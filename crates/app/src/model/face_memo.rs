//! The face ids of a feature set, collected once (#7693): a pick asks
//! "does this entity still hold that face", and the answer used to be a
//! linear scan of every face, once per pick - the quadratic half of the
//! Select-all freeze. Memoized by the feature set's allocation, exactly
//! as `chain_memo` does: the held `Weak` keeps the address from being
//! reused, and a `Features` behind an `Arc` never changes, so a hit is
//! the set a fresh scan gives. Pure fuel: correctness is independent of
//! hits.
//!
//! Provenance: our own memo over our own feature set; no vendor
//! material consulted.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::{Arc, Weak};

use crate::geometry::feature::{FaceId, Features};

/// How many live feature sets the memo remembers.
const CAP: usize = 32;

type Entry = (Weak<Features>, Arc<HashSet<FaceId>>);

thread_local! {
    static MEMO: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// Every face id of `features`, collected at most once per feature set.
#[must_use]
pub fn face_ids(features: &Arc<Features>) -> Arc<HashSet<FaceId>> {
    let key = Arc::downgrade(features);
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        memo.retain(|(w, _)| w.strong_count() > 0);
        if let Some((_, ids)) = memo.iter().find(|(w, _)| w.ptr_eq(&key)) {
            return Arc::clone(ids);
        }
        let ids = Arc::new(features.faces.iter().map(|f| f.id).collect::<HashSet<FaceId>>());
        if memo.len() >= CAP {
            memo.remove(0);
        }
        memo.push((key, Arc::clone(&ids)));
        ids
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::face_ids;
    use crate::geometry::feature::features_of_facets;
    use crate::geometry::{Point3, cube};

    #[test]
    fn a_hit_answers_what_a_fresh_scan_answers() {
        let tris = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 5.0)).facets;
        let f = Arc::new(features_of_facets(&tris));
        let fresh: Vec<_> = f.faces.iter().map(|face| face.id).collect();
        assert!(!fresh.is_empty(), "a box has faces");
        for id in &fresh {
            assert!(face_ids(&f).contains(id), "a memo hit names the same faces");
        }
        assert_eq!(face_ids(&f).len(), fresh.len());
        assert!(!face_ids(&f).contains(&12345), "an unknown id is not a face");
        // Another allocation is another key: it answers for its own faces.
        let small = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(4.0, 4.0, 4.0)).facets;
        let g = Arc::new(features_of_facets(&small));
        assert_eq!(face_ids(&g).len(), g.faces.len());
    }
}
