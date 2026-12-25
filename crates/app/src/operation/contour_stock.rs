//! Resolve declared stock and its mesh error for the world-free generation job.
//! Provenance: this project's stock definitions and recorded mesh-fidelity contract;
//! the rounding bound follows the standard floating-point error model (Higham,
//! "Accuracy and Stability of Numerical Algorithms", ch. 2-3).

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, Triangle, cube, transform_point};

/// No declared stock, or no proven mesh error, gives no clearance proof.
pub(super) fn allowance(world: &World, setup: Option<&str>) -> Option<f64> {
    let entity = crate::setup::stock_entity(world, setup)?;
    let shape = crate::model::stock_def_of(world, &entity)?;
    if let Some(chord) = camcraft_geometry::geometry::stock_cover::mesh_chord_error(&shape) {
        return Some(chord);
    }
    if !matches!(shape, crate::stock::StockShape::FromModel { .. })
        || !crate::model_fidelity::stock_fidelity_known(world, setup)
    {
        return None;
    }
    let name = crate::setup::stock_entity_name(world, setup);
    let chord = crate::model_fidelity::chord_behind(world, &name)
        .unwrap_or(crate::geometry::import::step::CHORD_CAP);
    (chord.is_finite() && chord >= 0.0 && !crate::model_fidelity::is_unknown(chord))
        .then_some(chord)
}

/// #2658: the stock solid a whole-model contour reads, so a new outline's
/// ring starts where the stock stands in its reach. Only a stock whose
/// mesh error is proven (`allowance`), and not a setup entered with
/// carried stock (its block is the carry's); under a tilt, in the
/// plane's frame. Any other case gives `None`, which keeps #2597's law.
pub(super) fn whole_model_solid(
    facets: Option<&[Triangle]>,
    allowance: Option<f64>,
    carried: bool,
    frame: Option<&crate::cl::TiltedFrame>,
) -> Option<crate::machining2d::StockSolid> {
    let (s, e) = facets.zip(allowance).filter(|_| !carried)?;
    let local = frame.map_or_else(|| s.to_vec(), |f| f.local_facets(s));
    crate::machining2d::StockSolid::new(local, e)
}

/// The dive cover of a setup entered with carried stock (#5438, third
/// review of #5461): the facets the cover hulls and its mesh allowance.
///
/// The facets are the stock the job judges (`judged`: the box that
/// replaces the declared stock, else the declared stock's own mesh), the
/// uncut incoming block as the carry simulation places it, and the same
/// block placed by the stored setup placements ([`placed_incoming`]). The
/// allowance is the larger mesh error of the declared stock (`declared`)
/// and of the origin setup's stock, because each of the two is known by
/// its mesh only. The cover then holds the true incoming stock on every
/// carried path, also where the declared box holds the incoming MESH and
/// nothing is substituted.
///
/// `None` facets (no declared mesh to read), a `None` allowance (an
/// unknown mesh error on either side) or no placed incoming block give no
/// cover: the dive is refused.
pub(super) fn carried_cover(
    world: &World,
    setup: Option<&str>,
    incoming: &super::carried_stock::Incoming,
    judged: Option<&[Triangle]>,
    declared: Option<f64>,
) -> (Option<Vec<Triangle>>, Option<f64>) {
    let Some((placed_lo, placed_hi)) = placed_incoming(world, setup, incoming.origin.as_deref())
    else {
        return (None, None);
    };
    let origin = allowance(world, incoming.origin.as_deref());
    let allowance = declared.zip(origin).map(|(declared, origin)| declared.max(origin));
    let base = judged.map(<[Triangle]>::to_vec).or_else(|| {
        if crate::setup_stock::has_declared_stock(world, setup) {
            crate::model::find_by_name(world, &crate::setup::stock_entity_name(world, setup))
                .and_then(|e| crate::model::world_facets(world, &e))
        } else {
            crate::setup_stock::effective_stock_facets(world, setup)
        }
    });
    let (lo, hi) = incoming.block;
    let facets = base.map(|mut facets| {
        facets.extend_from_slice(&cube(lo, hi).facets);
        facets.extend_from_slice(&cube(placed_lo, placed_hi).facets);
        facets
    });
    match (facets, allowance) {
        (Some(facets), Some(allowance)) => (Some(facets), Some(allowance)),
        _ => (None, None),
    }
}

/// The coordinate limit of the cover: `geometry::geo2d`'s private
/// `COORD_LIMIT`, also documented by `geometry::stock_cover::footprint`.
const COVER_COORD_LIMIT: f64 = 1e12;

/// The relative rounding bound of the placement below, on the summed
/// magnitudes it reads. `transform_between` and `transform_point` take
/// fewer than 100 rounded steps on values below 4x that sum:
/// 100 * 4 * 2^-53 < 5e-14, so `1e-12` keeps a margin above 20.
const ROUNDING: f64 = 1e-12;

/// The origin setup's stock box carried into `setup` by the two STORED
/// setup placements (#5438, fourth review of #5461), grown by a proven
/// bound of its numeric error.
///
/// The carry simulation snaps a near-lattice turn to its lattice turn
/// (`LatticeTurn::from_matrix`). Far from the origin, that snap moves a
/// face by more than the cover's margin, so the simulated block is no
/// clearance proof. This box applies the raw placement instead and adds:
/// - for each quaternion `q` read (both placements and their composition),
///   `|q|^2 - 1` times 4x the summed magnitudes: a quaternion of norm^2
///   `n` turns `p` to `R p + (n - 1)(R p - p)`, at most `2|n - 1||p|` from
///   its unit turn `R p`;
/// - [`ROUNDING`] times the summed magnitudes.
///
/// `None` (no cover, so the dive is refused) for a missing setup or stock,
/// a placement `transform_between` refuses, or a value that is not finite
/// or reaches [`COVER_COORD_LIMIT`].
fn placed_incoming(world: &World, setup: Option<&str>, origin: Option<&str>) -> Option<(Point3, Point3)> {
    let origin = crate::setup::effective(world, origin)?;
    let setup = crate::setup::effective(world, setup)?;
    let placement =
        |name: &str| crate::setup::def_of(world, name).map(|d| d.part_alignment.unwrap_or_default());
    let (from, to) = (placement(&origin)?, placement(&setup)?);
    let t = crate::setup_relative::transform_between(world, &origin, &setup).ok()?;
    let stock = crate::model::stock_world_aabb_for(world, Some(&origin))?;
    let corners = (0..8).map(|i: usize| {
        Point3::new(
            [stock.min.x, stock.max.x][(i >> 2) & 1],
            [stock.min.y, stock.max.y][(i >> 1) & 1],
            [stock.min.z, stock.max.z][i & 1],
        )
    });
    let reach = |p: Point3| p.x.abs() + p.y.abs() + p.z.abs();
    let size = reach(stock.min).max(reach(stock.max)) + reach(from.pos) + reach(to.pos) + reach(t.pos);
    let defect = |q: [f64; 4]| (q.iter().map(|v| v * v).sum::<f64>() - 1.0).abs();
    let pad = (4.0 * (defect(from.rot) + defect(to.rot) + defect(t.rot)) + ROUNDING) * size;
    if !(size.is_finite() && size < COVER_COORD_LIMIT && pad.is_finite()) {
        return None;
    }
    let mut lo = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut hi = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in corners.map(|p| transform_point(p, t.pos, t.rot)) {
        lo = Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
        hi = Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
    }
    let lo = Point3::new(lo.x - pad, lo.y - pad, lo.z - pad);
    let hi = Point3::new(hi.x + pad, hi.y + pad, hi.z + pad);
    let bounded = |p: Point3| p.is_finite() && [p.x, p.y, p.z].iter().all(|v| v.abs() < COVER_COORD_LIMIT);
    (bounded(lo) && bounded(hi)).then_some((lo, hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #2658: the whole-model contour reads the stock only where its mesh
    /// error is proven and no carried stock enters the setup.
    #[test]
    fn the_whole_model_solid_needs_a_proven_mesh_error_and_no_carried_stock() {
        let block = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 5.0)).facets;
        assert!(whole_model_solid(Some(&block), Some(0.0), false, None).is_some());
        assert!(whole_model_solid(Some(&block), None, false, None).is_none(), "unproven mesh error");
        assert!(whole_model_solid(Some(&block), Some(0.0), true, None).is_none(), "carried stock");
        assert!(whole_model_solid(None, Some(0.0), false, None).is_none(), "no stock");
    }
}
