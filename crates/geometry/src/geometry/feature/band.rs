//! The smooth-band rule of [`chains`]: a bore rim whose adaptive chords
//! turn harder than [`CHAIN_TANGENT_DEG`] still chains closed.
//!
//! Provenance: our own design notes (moved out of `feature.rs` for #6930,
//! the code is unchanged). No vendor material consulted.

use super::*;

/// The smooth-band rule (see [`chains`]): two edges chain when they both
/// bound one CLOSED ring of a shared face and every facet flanking either
/// edge outside that face sits in one pre-split smooth patch. A rim edge
/// with nothing flanking it is a sheet boundary - no band, no merge; that
/// is the documented coarse-sheet limit, unchanged. Box walls flank in
/// different patches (90° apart beats [`CREASE_DEG`]), so corners stay
/// split. All lookups go through the `facet_*` tables by index - stale or
/// truncated features can only refuse the rule, never misjoin.
pub(super) fn smooth_band(
    features: &Features,
    eloops: &HashMap<(u32, u32), Vec<(u32, u32)>>,
    ea: &TopEdge,
    eb: &TopEdge,
) -> bool {
    let rings = |e: &TopEdge| {
        let key = if e.a <= e.b { (e.a, e.b) } else { (e.b, e.a) };
        eloops.get(&key)
    };
    let (Some(ra), Some(rb)) = (rings(ea), rings(eb)) else {
        return false;
    };
    // Try every shared ring: an edge pair may bound rings of several
    // faces (a prism rim edge sits in both the top ring and its wall
    // strip's), and whichever one carries the band decides.
    for &(fi, _) in ra.iter().filter(|x| rb.contains(x)) {
        let flank_patch = |e: &TopEdge| -> Option<u32> {
            let mut root: Option<u32> = None;
            for &f in e.facets.iter().take((e.n_facets as usize).min(3)) {
                let t = f as usize;
                if features.facet_face.get(t).copied() == Some(fi) {
                    continue; // the shared face's own facet is not a flank
                }
                let r = features.facet_patch.get(t).copied()?;
                if let Some(x) = root
                    && x != r
                {
                    return None; // flanks split into separate patches
                }
                root = Some(r);
            }
            root
        };
        if let (Some(pa), Some(pb)) = (flank_patch(ea), flank_patch(eb))
            && pa == pb
        {
            return true;
        }
    }
    false
}
