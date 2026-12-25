//! The upright reach judge ([`upright_touch`]): the 3D Pocket's check of a
//! plain tool's shank and holder against the part along its path, where
//! the pocket's depth rule cannot prove the reach (#1844, #5628). Split
//! from the holder tilt's law ([`super`]) along the reach seam.
//!
//! Between two stations the judged bands are not checked. The stations
//! are set so close that nothing can reach deeper than `tol` into the
//! band that the move sweeps without also reaching a station's band:
//! a disc of radius `rho` moved `h` misses only a lens `rho - sqrt(rho^2 -
//! (h/2)^2)` deep, and a band end that climbs `v` while it moves sideways
//! misses no more than the lesser of the two (#5634 review).
//!
//! Provenance: the lens depth of two overlapping discs is plane geometry;
//! the rest is this codebase's own design. No vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::Triangle;

use super::{boxes_of, judged, shank_hits_at, stations_by, Shank, CLEAR, TOUCH, UP};

/// The least depth tolerance between stations, mm, when the plan's own
/// tolerance is smaller: the judge then works at this resolution.
const LENS_MIN: f64 = 1e-3;
/// The most facet tests the judge runs (stations times facets times two
/// ends) before it refuses as too large to judge.
const WORK_CAP: f64 = 4.0e9;

/// Where the upright path `path` (tips) puts the tool's shank or holder
/// into the part: the first cutting move and the band (`"shank"` or
/// `"holder"`), or `Ok(None)` when every cutting stretch is clear. The 3D
/// Pocket's reach check where its depth rule cannot prove the cut
/// (#1844): the holder tilt's judged stack, upright, with no flute band
/// (the cutter's own reach is the plan's). `r` is the cutter's radius,
/// `inset` the plan's tolerance. The bands sit [`TOUCH`] below the record,
/// so a band that only meets the material reads as touching it, as the
/// depth rule's zero gap does. A shank wider than the cutter is judged
/// the station tolerance fat, so the stretch between stations hides no
/// touch; one that rides the plan's cut keeps that tolerance as its
/// slack. `Err` names why the path is too large to judge. The part only:
/// the stock is the verifier's.
pub fn upright_touch(
    path: &Toolpath,
    facets: &[Triangle],
    r: f64,
    shank: &Shank,
    inset: f64,
) -> Result<Option<(usize, &'static str)>, String> {
    let inset = if inset.is_finite() { inset.max(0.0) } else { 0.0 };
    let tol = inset.clamp(LENS_MIN, CLEAR);
    let mut low = Shank { flute_len: shank.flute_len - TOUCH, ..judged(shank, r, inset) };
    if shank.shank_r > r + inset + 1e-9 {
        low.shank_r += tol;
    }
    let bare = Shank { holder_len: 0.0, ..low };
    // The narrowest band that is judged sets the spacing.
    let bands = [(low.shank_r, low.shank_len), (low.holder_r, low.holder_len)];
    let mut rho = f64::INFINITY;
    for (br, bl) in bands {
        if bl.is_nan() || br.is_nan() || br.is_infinite() || bl.is_infinite() {
            return Err(format!("the shank and holder cannot be judged: a band of radius {br} and length {bl}"));
        }
        if br > 0.0 && bl > 0.0 {
            rho = rho.min(br);
        }
    }
    if rho == f64::INFINITY {
        return Ok(None); // No band above the flute: nothing for this judge.
    }
    let lens = if tol < rho { 2.0 * (rho * rho - (rho - tol) * (rho - tol)).sqrt() } else { 2.0 * rho };
    let step = |d: [f64; 3]| {
        let (h, v) = (d[0].hypot(d[1]), d[2].abs());
        let len = h.hypot(v);
        if len.is_nan() || len <= 0.0 || h <= 0.0 {
            return lens; // A plunge: bands at a station spacing under their length overlap.
        }
        // The sideways spacing under the lens; where the band end also
        // climbs, its sideways or its climb under the tolerance.
        let side = lens * len / h;
        let end = if v > 0.0 { (tol * len / h).max(2.0 * tol * len / v) } else { f64::INFINITY };
        side.min(end)
    };
    let cap = (WORK_CAP / (2.0 * facets.len().max(1) as f64)).min(usize::MAX as f64) as usize;
    let Some(st) = stations_by(path, r, &step, cap) else {
        return Err(format!(
            "the path is too long to judge the shank and holder against {} facets at a {tol:.3} mm tolerance - \
             use a coarser tolerance or a smaller region",
            facets.len()
        ));
    };
    let boxes = boxes_of(facets);
    let hit = |s: &Shank| {
        st.iter()
            .filter(|q| q.kind != MoveKind::Rapid)
            .find(|q| [q.from, q.to].into_iter().any(|c| shank_hits_at(c, UP, r, s, facets, &boxes)))
            .map(|q| q.mv)
    };
    Ok(hit(&bare).map(|mv| (mv, "shank")).or_else(|| hit(&low).map(|mv| (mv, "holder"))))
}
