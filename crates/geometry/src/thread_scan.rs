//! The modeled internal threads that a STEP import found (#6374, slice S3):
//! plain data for the app, in the model's millimetres. A find is what the
//! detector measured; it never changes the facets. The scan says whether it
//! ran to its end: a scan that did not is "threads not checked", never "no
//! threads".
//!
//! Provenance: our own record type over the detector of
//! `camcraft_kernel::thread_detect` (ISO 68-1 basic profile); no HSMWorks
//! material consulted.

use std::ops::Range;

/// Whether the scan ran to its end.
#[derive(Debug, Clone, PartialEq)]
pub enum ScanState {
    /// Every solid was scanned; the list of finds can be empty.
    Complete,
    /// Some part of the file was not scanned, with the reason. The finds of
    /// the parts that were scanned are kept.
    NotChecked(String),
}

/// The measured hand of a thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanHand {
    Right,
    Left,
}

/// One modeled thread, as measured.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundThread {
    /// The solid of the file that holds it (record order).
    pub solid: usize,
    /// The axis in the model frame (a point and a unit direction).
    pub axis_origin: [f64; 3],
    pub axis_dir: [f64; 3],
    /// 2 x the root radius and 2 x the crest radius, from the B-rep.
    pub major_mm: f64,
    pub minor_mm: f64,
    /// The extent along the axis, from `axis_origin`.
    pub bottom: f64,
    pub top: f64,
    /// Both ends open, and no floor under the thread.
    pub through: bool,
    /// The ends at `bottom` and at `top`, by name.
    pub ends: [String; 2],
    /// The helix: none when no chain could be fitted.
    pub pitch_mm: Option<f64>,
    pub starts: u32,
    pub hand: Option<ScanHand>,
    pub flank_deg: Option<f64>,
    pub turns: Option<f64>,
    /// The axial widths of the root flat and of the crest flat, from the
    /// helix fit; none in a record of a build before the replace slices.
    pub root_width_mm: Option<f64>,
    pub crest_width_mm: Option<f64>,
    /// What the detector saw that keeps the find from a clean straight thread.
    pub causes: Vec<String>,
    /// Class B2 (plan 6.5): why no bore can be built, or `None`.
    pub not_replaceable: Option<String>,
    /// Class B1: what cannot be checked while a bore can be built.
    pub unverified: Vec<String>,
    /// The facets (indices into the imported facets, offset of the solid
    /// included) of the thread faces and of the faces next to it. They are
    /// true for the facets of the import that made them only.
    pub thread_facets: Vec<Range<usize>>,
    pub end_facets: Vec<Range<usize>>,
}

/// The finds of one STEP file.
#[derive(Debug, Clone, PartialEq)]
pub struct ThreadScan {
    pub state: ScanState,
    /// Millimetres per unit that the caller stated for a file with no length
    /// unit; a later read of the text needs it.
    pub assumed_mm: Option<f64>,
    pub finds: Vec<FoundThread>,
}

/// The sorted facet indices as ranges. Equal neighbours collapse; the
/// input need not be sorted.
#[must_use]
pub fn ranges_of(indices: &[usize]) -> Vec<Range<usize>> {
    let mut sorted = indices.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out: Vec<Range<usize>> = Vec::new();
    for i in sorted {
        match out.last_mut() {
            Some(last) if last.end == i => last.end = i.saturating_add(1),
            _ => out.push(i..i.saturating_add(1)),
        }
    }
    out
}

/// Whether the ranges are non-empty, ordered, disjoint, and inside `len` facets.
#[must_use]
pub fn ranges_fit(ranges: &[Range<usize>], len: usize) -> bool {
    ranges.iter().all(|r| r.start < r.end && r.end <= len)
        && ranges.windows(2).all(|pair| pair[0].end <= pair[1].start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_collapse_sorted_unique_indices() {
        assert_eq!(ranges_of(&[5, 1, 2, 3, 3, 9]), vec![1..4, 5..6, 9..10]);
        assert!(ranges_of(&[]).is_empty());
    }

    #[test]
    fn ranges_fit_refuses_empty_reversed_and_long_ranges() {
        assert!(ranges_fit(&[0..2, 3..4], 4));
        let long: Vec<_> = std::iter::once(0..5).collect();
        assert!(!ranges_fit(&long, 4));
        let empty: Vec<_> = std::iter::once(2..2).collect();
        assert!(!ranges_fit(&empty, 4));
        let reversed: Vec<_> = std::iter::once(std::ops::Range { start: 3, end: 1 }).collect();
        assert!(!ranges_fit(&reversed, 4));
    }

    #[test]
    fn ranges_fit_accepts_adjacent_ranges_and_refuses_overlap_or_disorder() {
        assert!(ranges_fit(&[0..2, 2..4], 4));
        assert!(!ranges_fit(&[0..2, 1..4], 4));
        assert!(!ranges_fit(&[2..4, 0..2], 4));
    }
}
