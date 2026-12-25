//! A plug thread from the import's find record (#6374 S6a): the stored
//! measurements of a [`FoundThread`] become a `PlugThread`. A find that the
//! plug cannot build, or that carries something unproved, is refused by name,
//! never approximated. Provenance: our own design notes (plan 6.5, 6.6).

use super::{PlugCause, PlugError, PlugThread};
use crate::geometry::Point3;
use crate::thread_scan::FoundThread;

/// Build the plug thread `id` of `f` with the bore radius `bore_radius`. The
/// facet indices are those of the record, moved down by `start` (the first
/// facet of the solid that holds the thread).
pub fn from_found(id: u32, f: &FoundThread, bore_radius: f64, start: usize) -> Result<PlugThread, PlugError> {
    let refuse = |cause| Err(PlugError::of(id, cause));
    if f.not_replaceable.is_some() || f.ends.iter().any(|e| e != "open") {
        return refuse(PlugCause::EndNotBuildable);
    }
    if !f.through {
        return refuse(PlugCause::BlindEnd);
    }
    if !f.unverified.is_empty() || !f.causes.is_empty() || f.starts != 1 {
        return refuse(PlugCause::NotVerified("the scan named a cause"));
    }
    let (Some(pitch), Some(root_width), Some(crest_width)) = (f.pitch_mm, f.root_width_mm, f.crest_width_mm) else {
        return refuse(PlugCause::ProfileUnread);
    };
    let facets = |ranges: &[std::ops::Range<usize>]| -> Result<Vec<usize>, PlugError> {
        ranges.iter().cloned().flatten().map(|i| i.checked_sub(start).ok_or(PlugError::of(id, PlugCause::FacetOutOfRange))).collect()
    };
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Ok(PlugThread {
        id,
        axis_origin: p(f.axis_origin),
        axis_dir: p(f.axis_dir),
        bottom: f.bottom,
        top: f.top,
        crest_radius: f.minor_mm / 2.0,
        root_radius: f.major_mm / 2.0,
        pitch,
        root_width,
        crest_width,
        bore_radius,
        thread_facets: facets(&f.thread_facets)?,
        end_facets: facets(&f.end_facets)?,
    })
}
