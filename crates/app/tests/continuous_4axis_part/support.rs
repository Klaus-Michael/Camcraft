//! The repository path and the test's own unwrap with its context.
//! Split out of `continuous_4axis_part.rs` (#7472, the 400-line law).
//! Provenance: our own test helpers.

use std::path::{Path, PathBuf};

pub(super) fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

pub(super) fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    r.unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
