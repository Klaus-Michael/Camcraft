//! Memoize the pure tiles(len) check for an immutable source record.
//! Provenance: CamCraft mounted facet and source partition invariants.

use std::cell::RefCell;
use std::sync::{Arc, Weak};

pub(crate) type Cache<T> = RefCell<Vec<(Weak<T>, usize, bool)>>;

/// Keep neither a model nor a table alive. The caller still checks the
/// entity revision and mounted facet count on every read.
pub(crate) fn valid<T>(cache: &Cache<T>, record: &Arc<T>, len: usize, validate: impl FnOnce(&T, usize) -> bool) -> bool {
    let key = Arc::downgrade(record);
    let mut entries = cache.borrow_mut();
    entries.retain(|(old, _, _)| old.strong_count() > 0);
    if let Some((_, _, result)) = entries.iter().find(|(old, n, _)| old.ptr_eq(&key) && *n == len) {
        return *result;
    }
    let result = validate(record, len);
    entries.push((key, len, result));
    result
}

#[cfg(test)]
#[path = "tiling_tests.rs"]
mod tests;
