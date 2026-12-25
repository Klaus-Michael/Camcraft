//! Whole-model 2D contour (#2658): where the ring of a new outline starts
//! when the stock is known. #2597 starts such a ring at Top Z, as the
//! contour knew no stock: the material outside the part was taken to stand
//! up to Top Z, and over a narrow stock the added passes cut air. Given the
//! setup's stock solid, the ring starts at the first of its upper levels
//! where stock stands, outside the sweeps already cut, in the area its pass
//! can touch (its sweep, leads and entry). Over the level above that one no
//! stock stands there, so the first bite is at most one stepdown: #2597's
//! law, read with the stock. A level whose stock cannot be read keeps the
//! levels from it down, as before. Provenance: the 2.5D Z-level rule of
//! published machining practice (no pass deeper than the stepdown into
//! uncut material) and the projection identity of a closed solid
//! (`slice::material_overhead`); no vendor material consulted.

use std::sync::Arc;

use crate::entry::Entry3D;
use crate::geo2d::{GeoError, Loop, Region};
use crate::geometry::Triangle;
use crate::geometry::slice::material_overhead;

use super::contour_params::{ContourParams, Lead};

/// The pad (mm) over the stock's proven mesh error: the grid rounding of
/// the projection and the offset, as `stock_cover::footprint` pads it.
const PAD: f64 = 0.01;

/// The setup's stock as a closed solid in the generator's frame (#2658),
/// with the proven distance from its mesh to the stock it stands for.
#[derive(Clone)]
pub struct StockSolid {
    facets: Arc<[Triangle]>,
    pad: f64,
}

impl StockSolid {
    /// The stock `facets`, at most `mesh_error` (mm) from the true stock.
    /// `None` for no facet, a mesh error that is not finite or is negative,
    /// or a vertex that is not finite: such a stock proves nothing.
    #[must_use]
    pub fn new(facets: Vec<Triangle>, mesh_error: f64) -> Option<Self> {
        let finite = facets.iter().flat_map(|t| [t.a, t.b, t.c]).all(|q| q.x.is_finite() && q.y.is_finite() && q.z.is_finite());
        let pad = mesh_error + PAD;
        (!facets.is_empty() && finite && mesh_error.is_finite() && mesh_error >= 0.0)
            .then(|| StockSolid { facets: facets.into(), pad })
    }

    /// The XY area of the stock that stands above `z`, grown by the pad.
    /// `None` when the solid cannot be sectioned there.
    pub(super) fn above(&self, z: f64) -> Option<Region> {
        let r = material_overhead(&self.facets, z).ok()?;
        if r.is_empty() {
            return Some(r);
        }
        r.offset(self.pad).ok()
    }
}

impl PartialEq for StockSolid {
    fn eq(&self, other: &Self) -> bool {
        self.pad.to_bits() == other.pad.to_bits() && (Arc::ptr_eq(&self.facets, &other.facets) || self.facets == other.facets)
    }
}

impl std::fmt::Debug for StockSolid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StockSolid").field("facets", &self.facets.len()).field("pad", &self.pad).finish()
    }
}

/// How far (mm) past its ring line a ring's pass can carry the tool's
/// centre on a level: the lead-in and the lead-out, their straight
/// extensions and the entry, summed, and one tool diameter more for the
/// chords of a ramp. A bound, generous on purpose: a larger reach only
/// keeps more levels.
fn pass_reach(p: &ContourParams) -> f64 {
    let lead = |l: Lead| match l {
        Lead::None => 0.0,
        Lead::Linear { length } | Lead::Perpendicular { length } => length,
        Lead::Arc { radius } | Lead::Tangential { radius } => 2.0 * radius,
    };
    let a = &p.links.approach;
    let entry = match p.entry {
        Entry3D::Helix => 2.0 * p.helix_radius,
        Entry3D::Arc => 2.0 * a.arc_radius.max(p.tool_diameter),
        Entry3D::Plunge | Entry3D::Ramp => 0.0,
    };
    lead(p.lead).max(0.0) + lead(p.lead_out_shape()).max(0.0) + a.ext_in.max(0.0) + a.ext_out.max(0.0) + entry.max(0.0) + p.tool_diameter
}

/// The stock read at each level once per band ([`StockSolid::above`]).
pub(super) struct StockLevels<'a> {
    solid: &'a StockSolid,
    seen: Vec<(f64, Option<Region>)>,
}

impl<'a> StockLevels<'a> {
    pub(super) fn new(solid: &'a StockSolid) -> Self {
        StockLevels { solid, seen: Vec::new() }
    }

    fn above(&mut self, z: f64) -> Option<Region> {
        if let Some((_, r)) = self.seen.iter().find(|(w, _)| w.to_bits() == z.to_bits()) {
            return r.clone();
        }
        let r = self.solid.above(z);
        self.seen.push((z, r.clone()));
        r
    }

    /// The `upper` levels (descending) the ring along `l` of a band with
    /// center region `center` keeps: from the first where the stock stands
    /// in the area its pass can touch, less `cover` (the sweeps cut so far)
    /// and less the part (`center` shrunk by the tool radius, which the
    /// tool never enters). Empty when no stock stands there over any of
    /// them: the ring then starts at its own first level. A level whose
    /// stock cannot be read, or an area that cannot be drawn, keeps the
    /// levels from there down.
    pub(super) fn start(
        &mut self,
        l: &Loop,
        center: &Region,
        cover: &Region,
        upper: Vec<f64>,
        p: &ContourParams,
    ) -> Vec<f64> {
        let r = p.tool_diameter * 0.5;
        let reach = r + pass_reach(p);
        if !reach.is_finite() {
            return upper;
        }
        // A plane geometry failure reads as stock everywhere: #2597's law.
        let area = || -> Result<Region, GeoError> {
            let disk = Region::new(vec![l.clone()])?;
            disk.offset(reach)?.difference(&disk.offset(-reach)?)?.difference(&center.offset(-r)?)?.difference(cover)
        };
        let Ok(touch) = area() else { return upper };
        for (k, &z) in upper.iter().enumerate() {
            let meets = self.above(z).map(|stock| touch.intersect(&stock).map(|m| !m.is_empty()));
            if !matches!(meets, Some(Ok(false))) {
                return upper[k..].to_vec();
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Point3, cube};

    fn block() -> Vec<Triangle> {
        cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 5.0)).facets.to_vec()
    }

    #[test]
    fn a_stock_that_proves_nothing_gives_no_solid() {
        assert!(StockSolid::new(block(), 0.0).is_some());
        assert!(StockSolid::new(Vec::new(), 0.0).is_none(), "no facet");
        assert!(StockSolid::new(block(), -0.1).is_none(), "negative mesh error");
        assert!(StockSolid::new(block(), f64::NAN).is_none(), "unknown mesh error");
        let mut bad = block();
        bad[0].a.x = f64::INFINITY;
        assert!(StockSolid::new(bad, 0.0).is_none(), "a vertex not finite");
    }

    #[test]
    fn the_stock_above_a_level_is_padded_by_its_mesh_error() {
        let s = StockSolid::new(block(), 0.5).expect("solid");
        let r = s.above(2.0).expect("read");
        assert!(r.contains(crate::geo2d::Point2::new(-0.4, 5.0)), "grown by 0.5 + {PAD}");
        assert!(!r.contains(crate::geo2d::Point2::new(-0.6, 5.0)));
        assert!(s.above(5.0).expect("read").is_empty(), "nothing over the top");
    }
}
