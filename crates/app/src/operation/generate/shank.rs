//! The tool above the ball for the axis-law kinds, moved verbatim out of
//! `generate.rs` (the 400-line law).
//!
//! Provenance: our own glue; no vendor material consulted.

/// The tool above the ball, as stage F's dodge reads it: the same
/// stack `verify`'s law (c) measures the posted path against, built
/// here at the seam where the ToolDef's diameters halve to radii.
/// One builder for all three axis-law kinds, so the generator and the
/// post-time verifier can never disagree about what the shank is.
pub(super) fn shank_of(tool: &crate::tools::Tool) -> crate::multiaxis::Shank {
    crate::multiaxis::Shank {
        flute_len: tool.flute_len,
        shank_r: tool.shank_d * 0.5,
        shank_len: tool.shank_len,
        holder_r: tool.holder_d * 0.5,
        holder_len: tool.holder_len,
    }
}
