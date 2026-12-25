//! The scoped salt of #6168: a Rotary Offset that cut only above the
//! model, while stock stands outside the part, refuses now. Only those
//! caches read Stale once. Provenance: our own staleness design
//! (`stamp`, the #3704 law); no vendor material.

use std::hash::Hasher;

use super::*;

/// Write the #6168 salt into `h` for a Rotary Offset.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::RotaryOffset { .. }) && !skip_salt() {
        h.write(b"rotary-uncut-6168");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#6168): digest as a document saved before the salt did.
    static SKIP_ROTARY_UNCUT_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_ROTARY_UNCUT_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_6168_tests.rs"]
mod rotary_uncut_tests;
