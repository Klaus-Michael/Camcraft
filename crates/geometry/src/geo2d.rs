//! 2D regions: closed loops with even-odd semantics, booleans and buffering.
//!
//! Provenance: the region model (closed boundaries, even-odd containment) is
//! the standard polygon-clipping formulation from the published literature;
//! the boolean/offset engine behind the bridge below is `clipper2-rust`, a
//! pure-Rust port (BSL-1.0) of the published Clipper2 library - used as a
//! dependency, not adapted code, and zero vendor CAM provenance either way.
//! The millimeter bridge, validation gates and measurements are ours.
//!
//! Units: the public surface is millimeters in `f64`. Clipper's domain is
//! integers, so every crossing quantizes to the fixed [`SCALE`] (1 unit =
//! 1 um, far finer than any CAM tolerance). Inputs must be finite and far
//! inside the i64 horizon; anything else becomes a `GeoError`, never a
//! garbage number or a panic (Prime Directive).

use thiserror::Error;
mod arc;
mod clip_line;
mod crossing; // #6366: `Loop::crosses_itself`, a typed answer.
// #2440: a triangle against the inside of a ring.
pub mod overlap;
mod segments;
mod slivers;
mod sweep;
// #4176: the medial axis and the one-sided offset of an open polyline.
mod delaunay;
mod medial;
mod side_offset;
// #4732: the convex loop of one contribution to `Region::union_all`.
mod hull;
mod union_all;
// #2771: the loop type, and the display triangulation (hole bridge, ear clipper).
mod ear_clip;
mod ring;
#[cfg(test)]
mod ring_tests;

pub use arc::{MAX_ARC_CHORDS, arc_points};
pub use clip_line::RingClip;
pub use medial::{MEDIAL_MAX_SAMPLES, MEDIAL_REF, MedialAxis, MedialCurve};
pub use ring::Loop;
pub use segments::{point_segment_distance, segment_gap, segments_cross};
pub use side_offset::{SidePiece, offset_side};

use clipper2_rust::{
    EndType, FillRule, JoinType, Paths64, inflate_paths_64, intersect_64,
    difference_64, union_64, union_subjects_64,
};

/// Millimeters to Clipper units and back: 1e6, so a unit is a micron.
pub const SCALE: f64 = 1e6;

/// Coordinate magnitude guard: |mm| must stay far below i64::MAX / SCALE
/// (about 9.2e12) so quantization can never wrap. Half that horizon is still
/// a thousand times any machine travel.
pub(crate) const COORD_LIMIT: f64 = 1e12;

/// Round-join arc flattening: maximum radial error in units. 5e3 = 5 um -
/// finer than CAM gouge tolerances, coarse enough that a full circle at
/// tool radius stays in the dozens of segments.
pub(crate) const ARC_TOL_UNITS: f64 = 5e3;

/// Round-join arc flattening tolerance in millimetres (`ARC_TOL_UNITS / SCALE`, 5 um).
pub const ARC_TOL: f64 = ARC_TOL_UNITS / SCALE;

/// Miter limit of [`Region::offset_sharp`] (Clipper's default): a corner
/// sharper than ~60 degrees is squared off at twice the offset instead of
/// running a spike out to infinity.
pub(crate) const MITER_LIMIT: f64 = 2.0;

#[derive(Clone, Error, Debug, PartialEq)]
pub enum GeoError {
    #[error("invalid geometry: {0}")]
    Invalid(String),
    #[error("coordinates outside the machinable range")]
    OutOfRange,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

impl Point2 {
    pub fn new(x: f64, y: f64) -> Self {
        Point2 { x, y }
    }

    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// An even-odd region: a set of closed loops whose combined interior is the
/// material. After construction the loops are disjoint, so containment is
/// plain parity and the area is a signed sum by nesting depth.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Region {
    loops: Vec<Loop>,
}

impl Region {
    /// Accept any loop set - overlapping outer loops from several solids,
    /// holes in either orientation - and normalize. This is the only entry
    /// from sketched/raw geometry; never build Region by assignment (see
    /// also `from_slices`, which relaxes the self-crossing refusal for
    /// slicer output). The semantics: loops are shells, so non-nesting
    /// loops carry material jointly (two overlapping boxes union, their
    /// overlap is not a void), while a loop nested in another at odd depth
    /// is a hole. Implementation: orient by nesting parity, then fuse with
    /// a non-zero union (see the Clipper2 fill-rule docs).
    pub fn new(loops: Vec<Loop>) -> Result<Region, GeoError> {
        Self::normalize(loops, false, true)
    }

    /// Region from sliced-shell output, where a self-crossing cycle is a
    /// real boundary (two lobes touching along a line: the shell encloses
    /// both) rather than ambiguous user input, so the even-odd decomposition
    /// is kept instead of refused. Everything else is `new`'s contract.
    pub fn from_slices(loops: Vec<Loop>) -> Result<Region, GeoError> {
        Self::normalize(loops, true, true)
    }

    /// Region from loops that are already wound with the material on their
    /// left (#8062, `slice_by_edge`): the non-zero union of them as they
    /// are. Nesting is not read: it cannot place a loop that lies on
    /// another within the grid.
    pub(crate) fn from_wound(loops: &[Loop]) -> Result<Region, GeoError> {
        Ok(Self::from_paths(union_subjects_64(&to_paths(loops)?, FillRule::NonZero)))
    }

    /// The area (mm^2) where such loops wind inside out, below zero.
    pub(crate) fn inside_out_area(loops: &[Loop]) -> Result<f64, GeoError> {
        Ok(Self::from_paths(union_subjects_64(&to_paths(loops)?, FillRule::Negative)).area().abs())
    }

    /// Region from loops that are all material - a pure union, with no
    /// nesting-parity hole reading. This is the entry for forbidden-center
    /// scans (`finishing3d`'s waterline): the contributions of the facets
    /// of ONE solid legitimately nest (a box's bottom-facet footprint sits
    /// inside its walls' offset square), and a nested shell there is area
    /// already covered, never a hole - the law `new`'s shell parity exists
    /// to read is the law of sketch geometry, not of overlapping
    /// contributions. Same self-crossing refusal as `new`. Input
    /// orientation must be CCW (material); `Loop::convex_hull` guarantees
    /// it, and duplicate loops double-wind without cancelling.
    pub fn union_all(loops: Vec<Loop>) -> Result<Region, GeoError> {
        Self::normalize(loops, false, false)
    }

    fn normalize(
        loops: Vec<Loop>,
        decompose_crossings: bool,
        parity: bool,
    ) -> Result<Region, GeoError> {
        // 1. A loop that crosses itself is not a boundary of anything a
        //    sketch could mean; its "area" is convention dependent. For
        //    sketch input (`new`) refuse rather than half-compute (Prime
        //    Directive); for slicer output (`from_slices`) the even-odd
        //    decomposition IS the canonical reading, so keep the pieces.
        //    A simple loop yields exactly one path either way. A strictly
        //    convex single-turn quantized polygon cannot cross itself, so
        //    skip the per-loop Clipper pass for it.
        let mut simple: Vec<Loop> = if parity { Vec::with_capacity(loops.len()) } else { Vec::new() };
        let mut units: Vec<Paths64> = if parity { Vec::new() } else { Vec::with_capacity(loops.len()) };
        for l in &loops {
            let path = l.to_path64()?;
            if !decompose_crossings && union_all::is_simple_convex_ccw(&path) {
                if parity {
                    simple.push(Loop::from_path64(&path));
                } else {
                    units.push(vec![path]);
                }
                continue;
            }
            let dec = union_subjects_64(&vec![path], FillRule::EvenOdd);
            if dec.len() > 1 && !decompose_crossings {
                return Err(GeoError::Invalid("loop crosses itself".into()));
            }
            let filtered: Paths64 = dec.into_iter().filter(|o| o.len() >= 3).collect();
            if parity {
                for o in filtered {
                    simple.push(Loop::from_path64(&o));
                }
            } else if !filtered.is_empty() {
                units.push(filtered);
            }
        }
        // 2. Orient by nesting depth: even depth CCW (material), odd CW
        //    (hole). Nesting is all-vertices-inside, not one anchor point
        //    inside - a partial overlap must read as two outers (a non-zero
        //    union fuses them), not as a hole punched in the first.
        //    `union_all` skips this step entirely: its loops are all
        //    material by contract, so nesting is coverage, never a hole.
        if parity {
            let oriented: Vec<Loop> = simple
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let depth = simple
                        .iter()
                        .enumerate()
                        .filter(|(j, o)| {
                            *j != i && o.holds_all(l.points())
                        })
                        .count();
                    if (depth % 2 == 0) == l.is_ccw() {
                        l.clone()
                    } else {
                        Loop {
                            pts: l.pts.iter().rev().copied().collect(),
                        }
                    }
                })
                .collect();
            return Ok(Self::from_paths(union_subjects_64(
                &to_paths(&oriented)?,
                FillRule::NonZero,
            )));
        }
        Ok(Self::from_paths(union_all::fuse_units(units)))
    }

    pub fn empty() -> Region {
        Region::default()
    }

    pub fn is_empty(&self) -> bool {
        self.loops.is_empty()
    }

    pub fn loops(&self) -> &[Loop] {
        &self.loops
    }

    /// Axis-aligned XY box of all vertices, (min, max); None when empty.
    /// Generators band their passes with this; it bounds the boundary
    /// points, which for the polygonized regions here is exact enough -
    /// round-join arcs bulge past their chord by at most ARC_TOL_UNITS.
    pub fn bounds(&self) -> Option<(Point2, Point2)> {
        let mut it = self.loops.iter().flat_map(|l| l.points().iter());
        let first = it.next()?;
        let mut box_ = (Point2::new(first.x, first.y), Point2::new(first.x, first.y));
        for p in it {
            box_.0.x = box_.0.x.min(p.x);
            box_.0.y = box_.0.y.min(p.y);
            box_.1.x = box_.1.x.max(p.x);
            box_.1.y = box_.1.y.max(p.y);
        }
        Some(box_)
    }

    fn from_paths(paths: Paths64) -> Region {
        Region {
            loops: paths
                .iter()
                .map(Loop::from_path64)
                .filter(|l| l.pts.len() >= 3)
                .collect(),
        }
    }

    fn to_paths(&self) -> Result<Paths64, GeoError> {
        to_paths(&self.loops)
    }

    /// Containment: parity of the total ray crossings over all loops.
    /// (On the normalized, disjoint loop set this equals winding, which is
    /// what the overlap-union contract in `new` guarantees.) On an exact
    /// edge the half-open ray rule decides; gouge checks stay a tolerance
    /// away from boundaries anyway.
    pub fn contains(&self, p: Point2) -> bool {
        let mut inside = false;
        for l in &self.loops {
            inside ^= l.contains_xy(p);
        }
        inside
    }

    /// Region area in mm^2: the signed loop-area sum. On a normalized
    /// region the winding number equals the material indicator (outer
    /// CCW = +1, hole CW brings its interior back to 0, an island inside
    /// a hole to +1, ...), so the integral is the sum of signed shoelace
    /// areas - exact, O(n), and unlike a per-loop containment test it
    /// cannot be fooled by loops that touch at a shared vertex.
    pub fn area(&self) -> f64 {
        self.loops.iter().map(Loop::area).sum()
    }

    pub fn union(&self, other: &Region) -> Result<Region, GeoError> {
        Ok(Self::from_paths(union_64(
            &self.to_paths()?,
            &other.to_paths()?,
            FillRule::NonZero,
        )))
    }

    pub fn intersect(&self, other: &Region) -> Result<Region, GeoError> {
        Ok(Self::from_paths(intersect_64(
            &self.to_paths()?,
            &other.to_paths()?,
            FillRule::NonZero,
        )))
    }

    pub fn difference(&self, other: &Region) -> Result<Region, GeoError> {
        Ok(Self::from_paths(difference_64(
            &self.to_paths()?,
            &other.to_paths()?,
            FillRule::NonZero,
        )))
    }

    /// Buffer the region by `d` mm: positive grows, negative shrinks
    /// (a shrink past the medial axis collapses to empty - a clean empty
    /// region, not an error: the generator decides what that means).
    /// Round joins keep corners circular within [`ARC_TOL_UNITS`].
    pub fn offset(&self, d: f64) -> Result<Region, GeoError> {
        if !d.is_finite() {
            return Err(GeoError::Invalid("non-finite offset distance".into()));
        }
        if d.abs() >= COORD_LIMIT {
            return Err(GeoError::OutOfRange);
        }
        Ok(Self::from_paths(inflate_paths_64(
            &self.to_paths()?,
            d * SCALE,
            JoinType::Round,
            EndType::Polygon,
            MITER_LIMIT,
            ARC_TOL_UNITS,
        )))
    }

    /// [`offset`](Self::offset) with mitred joins: a grown rectangle stays a
    /// rectangle (M11.5's sharp corner style). Same refusals, same lattice.
    pub fn offset_sharp(&self, d: f64) -> Result<Region, GeoError> {
        self.offset_mitre(d, MITER_LIMIT)
    }

    /// [`offset_sharp`](Self::offset_sharp) with the mitre limit `limit`
    /// (a ratio of the offset; a corner whose mitre reaches past it is
    /// squared off). #7434: control compensation's undersize wall.
    pub fn offset_mitre(&self, d: f64, limit: f64) -> Result<Region, GeoError> {
        if !limit.is_finite() {
            return Err(GeoError::Invalid("non-finite mitre limit".into()));
        }
        if !d.is_finite() {
            return Err(GeoError::Invalid("non-finite offset distance".into()));
        }
        if d.abs() >= COORD_LIMIT {
            return Err(GeoError::OutOfRange);
        }
        Ok(Self::from_paths(inflate_paths_64(
            &self.to_paths()?,
            d * SCALE,
            JoinType::Miter,
            EndType::Polygon,
            limit,
            ARC_TOL_UNITS,
        )))
    }

    pub fn square(side: f64) -> Result<Region, GeoError> {
        Region::new(vec![Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(side, 0.0),
            Point2::new(side, side),
            Point2::new(0.0, side),
        ])?])
    }
}

fn to_paths(loops: &[Loop]) -> Result<Paths64, GeoError> {
    let mut paths = Vec::with_capacity(loops.len());
    for l in loops {
        paths.push(l.to_path64()?);
    }
    Ok(paths)
}

pub(crate) fn quantize(mm: f64) -> Result<i64, GeoError> {
    if !mm.is_finite() {
        return Err(GeoError::Invalid("non-finite coordinate".into()));
    }
    if mm.abs() >= COORD_LIMIT {
        return Err(GeoError::OutOfRange);
    }
    Ok((mm * SCALE).round() as i64)
}
