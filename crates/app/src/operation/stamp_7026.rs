//! The scoped salt of #7026: a closed 2D Contour ring whose seam lands
//! inside a corner arc now cuts the chords on each side of the seam on
//! that arc, not as chords inside it. Only 2D Contour caches read Stale
//! once.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no
//! vendor material.

use std::hash::Hasher;

use super::*;

/// Write the #7026 salt into `h` for a 2D Contour.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Contour { .. }) && !skip_salt() {
        h.write(b"contour-seam-arc-7026");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#7026): digest as a document saved before the salt did.
    static SKIP_SEAM_ARC_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SEAM_ARC_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_7026_tests.rs"]
mod seam_arc_tests;
