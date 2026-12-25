//! The file mirror of the 3D Finish pattern and its two conversions
//! (moved out of `params.rs` by the 400-line law; a pure move).
//!
//! Provenance: our own file format; no vendor material consulted.

use serde::{Deserialize, Serialize};

/// The file mirror of `finishing3d::FinishPattern`; `default` is
/// Waterline, the only pattern a v15 file can have run.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FinishPatternDto {
    #[default]
    Waterline,
    Parallel,
    ParallelMulti,
    /// M2.2c: a new word in an existing grammar - v16 files never
    /// carried it and still read unchanged, so no version step-up.
    Scallop,
    /// M2.2d, same law: chords through the footprint center.
    Radial,
    /// M2.2d, same law: one Archimedean curve in from the rim.
    Spiral,
    /// M2.2e, same law: concentric shadows of the terrain, lifted.
    Contour,
    /// M2.2e, same law: the silhouette lifted onto the surface.
    Project,
    /// M2.5 A, same law: the auto-split as a border, each side of
    /// the 45° line with its own spacing number.
    SteepShallow,
    /// M2.5 A, same law: the floors only, one pass per shrink.
    Flat,
    /// M2.5 B, same law: the corner loci a reference ball leaves.
    Pencil,
    /// M2.5 B, same law: the two-face tangent pass, own ball.
    Corner,
    /// M2.5 C, same law: parallel with the sloped entries always on.
    Ramp,
    /// M2.5 C, same law: the spiral with the terrain's own spacing.
    MorphSpiral,
    /// M2.5 C, same law: rings of equal geodesic distance from the
    /// model's open boundary.
    Geodesic,
    /// M2.5 D, same law: both families ride the 30-45° transition,
    /// so the border's staircase is cut from both directions.
    Blend,
    /// M2.5 D, same law: the ladder's levels joined by ruled lofts.
    Morph,
    /// M2.5 E, same law: flowlines along the surface's grain, the
    /// 5-axis field without the axes.
    Flow,
}

impl From<FinishPatternDto> for crate::finishing3d::FinishPattern {
    fn from(v: FinishPatternDto) -> Self {
        match v {
            FinishPatternDto::Waterline => crate::finishing3d::FinishPattern::Waterline,
            FinishPatternDto::Parallel => crate::finishing3d::FinishPattern::Parallel,
            FinishPatternDto::ParallelMulti => crate::finishing3d::FinishPattern::ParallelMulti,
            FinishPatternDto::Scallop => crate::finishing3d::FinishPattern::Scallop,
            FinishPatternDto::Radial => crate::finishing3d::FinishPattern::Radial,
            FinishPatternDto::Spiral => crate::finishing3d::FinishPattern::Spiral,
            FinishPatternDto::Contour => crate::finishing3d::FinishPattern::Contour,
            FinishPatternDto::Project => crate::finishing3d::FinishPattern::Project,
            FinishPatternDto::SteepShallow => crate::finishing3d::FinishPattern::SteepShallow,
            FinishPatternDto::Flat => crate::finishing3d::FinishPattern::Flat,
            FinishPatternDto::Pencil => crate::finishing3d::FinishPattern::Pencil,
            FinishPatternDto::Corner => crate::finishing3d::FinishPattern::Corner,
            FinishPatternDto::Ramp => crate::finishing3d::FinishPattern::Ramp,
            FinishPatternDto::MorphSpiral => crate::finishing3d::FinishPattern::MorphSpiral,
            FinishPatternDto::Geodesic => crate::finishing3d::FinishPattern::Geodesic,
            FinishPatternDto::Blend => crate::finishing3d::FinishPattern::Blend,
            FinishPatternDto::Morph => crate::finishing3d::FinishPattern::Morph,
            FinishPatternDto::Flow => crate::finishing3d::FinishPattern::Flow,
        }
    }
}

impl From<crate::finishing3d::FinishPattern> for FinishPatternDto {
    fn from(v: crate::finishing3d::FinishPattern) -> Self {
        match v {
            crate::finishing3d::FinishPattern::Waterline => FinishPatternDto::Waterline,
            crate::finishing3d::FinishPattern::Parallel => FinishPatternDto::Parallel,
            crate::finishing3d::FinishPattern::ParallelMulti => FinishPatternDto::ParallelMulti,
            crate::finishing3d::FinishPattern::Scallop => FinishPatternDto::Scallop,
            crate::finishing3d::FinishPattern::Radial => FinishPatternDto::Radial,
            crate::finishing3d::FinishPattern::Spiral => FinishPatternDto::Spiral,
            crate::finishing3d::FinishPattern::Contour => FinishPatternDto::Contour,
            crate::finishing3d::FinishPattern::Project => FinishPatternDto::Project,
            crate::finishing3d::FinishPattern::SteepShallow => FinishPatternDto::SteepShallow,
            crate::finishing3d::FinishPattern::Flat => FinishPatternDto::Flat,
            crate::finishing3d::FinishPattern::Pencil => FinishPatternDto::Pencil,
            crate::finishing3d::FinishPattern::Corner => FinishPatternDto::Corner,
            crate::finishing3d::FinishPattern::Ramp => FinishPatternDto::Ramp,
            crate::finishing3d::FinishPattern::MorphSpiral => FinishPatternDto::MorphSpiral,
            crate::finishing3d::FinishPattern::Geodesic => FinishPatternDto::Geodesic,
            crate::finishing3d::FinishPattern::Blend => FinishPatternDto::Blend,
            crate::finishing3d::FinishPattern::Morph => FinishPatternDto::Morph,
            crate::finishing3d::FinishPattern::Flow => FinishPatternDto::Flow,
        }
    }
}
