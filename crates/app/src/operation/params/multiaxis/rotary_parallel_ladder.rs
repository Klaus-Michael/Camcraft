//! Rotary Parallel's stepdown bytes in the inputs digest (#7472), split
//! out of `multiaxis.rs` (the 400-line law) when Rotary Guided's own
//! (#7471) landed beside them.
//!
//! Provenance: our own digest law; no vendor material consulted.

use std::hash::Hasher;

use super::w;

/// The radial stepdown and its cap: a stated value regenerates; unset
/// adds no bytes, so every op without one keeps its hash.
pub(super) fn write(h: &mut std::hash::DefaultHasher, stepdown: Option<f64>, max_passes: Option<u32>) {
    if let Some(v) = stepdown {
        h.write(b"rotary-parallel-stepdown");
        w(h, v);
    }
    if let Some(m) = max_passes {
        h.write(b"rotary-parallel-max-passes");
        h.write_u32(m);
    }
}
