//! Whether the own block of a setup is an old copy of the stock that the setup
//! takes (#8755), or a block that the user set. [`super::route`] asks.
//! Provenance: our own design; the comparison is standard geometry.

use flecs_ecs::prelude::{Entity, World};

use crate::geometry::{Point3, transform_inverse_point, transform_point};
use crate::schema::Location;
use crate::setup_stock;
use crate::stock::StockShape;

/// Two blocks are the same within this, mm: as the check of #8078.
const SAME: f64 = 1e-3;

/// The points that state a stock, and its diameter (0 for a block or a model):
/// the corners of a box, the two centres of a bar, the points of a model.
fn key_points(world: &World, stock: &Entity) -> Option<(Vec<Point3>, f64)> {
    let at = crate::model::transform_of(world, stock).unwrap_or_default();
    let place = |x, y, z| transform_point(Point3::new(x, y, z), at.pos, at.rot);
    Some(match crate::model::stock_def_of(world, stock)? {
        StockShape::Box { dx, dy, dz } => {
            let side = |i: usize, d: f64| if i == 0 { -d * 0.5 } else { d * 0.5 };
            let corner = |i: usize| place(side(i & 1, dx), side((i >> 1) & 1, dy), if i >> 2 == 0 { 0.0 } else { dz });
            ((0..8).map(corner).collect(), 0.0)
        }
        StockShape::Cylinder { diameter, height } => (vec![place(0.0, 0.0, 0.0), place(0.0, 0.0, height)], diameter),
        StockShape::FromModel { .. } => (crate::model::world_facets(world, stock)?.iter().flat_map(|f| [f.a, f.b, f.c]).collect(), 0.0),
    })
}

/// Whether both stocks are the same mesh in the same place, read from the
/// cached digest: a status query asks each frame, and copies no mesh here.
fn same_model(world: &World, setup: Option<&str>, from: &str, turn: Location) -> bool {
    let read = |s: Option<&str>| {
        let e = crate::setup::stock_entity(world, s)?;
        let mesh = matches!(crate::model::stock_def_of(world, &e)?, StockShape::FromModel { .. });
        Some((crate::model::geometry_signature(world, &e).filter(|_| mesh)?, crate::model::transform_of(world, &e).unwrap_or_default()))
    };
    let (Some((own, at)), Some((real, stands))) = (read(setup), read(Some(from))) else { return false };
    // Four points, each a metre apart, fix a placement.
    let probes = [(0.0, 0.0, 0.0), (1e3, 0.0, 0.0), (0.0, 1e3, 0.0), (0.0, 0.0, 1e3)].map(|(x, y, z)| Point3::new(x, y, z));
    own == real
        && probes.into_iter().all(|p| {
            let there = transform_point(transform_point(p, stands.pos, stands.rot), turn.pos, turn.rot);
            near(&transform_point(p, at.pos, at.rot), &there)
        })
}

fn near(a: &Point3, b: &Point3) -> bool {
    (a.x - b.x).hypot(a.y - b.y).hypot(a.z - b.z) <= SAME
}

/// Whether `setup` takes its stock from the setup before it, and its own block
/// is not that stock now (#8755). A copy that is still right changes no chain,
/// so no stamp and no path of such a document changes.
pub(super) fn is_old(world: &World, setup: Option<&str>) -> bool {
    if !setup_stock::uses_carried_stock(world, setup) {
        return false;
    }
    // A refused carry gives no stock here, and has its own refusal.
    let Some((from, _, turn)) = setup_stock::carried_origin_stock(world, setup) else { return false };
    !same_block(world, setup, &from, turn)
}

/// Whether the user gave `setup` a block of its own that is not the block that
/// the program holds in `from`. A copy that `CreateSetup` made is no word of
/// the user.
pub(super) fn own_other_block(world: &World, from: &str, setup: &str) -> bool {
    if !setup_stock::has_declared_stock(world, Some(setup)) {
        return false;
    }
    let origin = setup_stock::effective_stock_setup(world, Some(from)).unwrap_or_else(|| from.to_owned());
    differs(world, &origin, setup)
}

/// Whether the own block of `setup` is another one than the own block of
/// `from`, whoever set it. Two holds with no turn between them read `true`.
pub(super) fn differs(world: &World, from: &str, setup: &str) -> bool {
    crate::setup_relative::transform_between(world, from, setup).map_or(true, |turn| !same_block(world, Some(setup), from, turn))
}

/// Whether the own stock of `setup` is a model that is all inside the box or the
/// bar of `from`. A clip to it leaves the model, so its height is known (#8911).
/// A box and a bar are convex: when each point of the mesh is inside, each
/// facet is.
pub(super) fn model_inside(world: &World, from: &str, setup: &str) -> bool {
    let stock = |setup: &str| {
        let e = crate::setup::stock_entity(world, Some(setup))?;
        let at = crate::model::transform_of(world, &e).unwrap_or_default();
        Some((crate::model::stock_def_of(world, &e)?, at, e))
    };
    let Some((StockShape::FromModel { .. }, at, own)) = stock(setup) else { return false };
    let Some((block, stands, _)) = stock(from) else { return false };
    let Ok(turn) = crate::setup_relative::transform_between(world, from, setup) else { return false };
    let Some(facets) = crate::model::facets_of(world, &own).filter(|f| !f.is_empty()) else { return false };
    let within = |v: f64, low: f64, high: f64| v >= low - SAME && v <= high + SAME;
    let inside = |p: Point3| {
        let there = transform_inverse_point(transform_point(p, at.pos, at.rot), turn.pos, turn.rot);
        let q = transform_inverse_point(there, stands.pos, stands.rot);
        match block {
            StockShape::Box { dx, dy, dz } => within(q.x, -dx * 0.5, dx * 0.5) && within(q.y, -dy * 0.5, dy * 0.5) && within(q.z, 0.0, dz),
            StockShape::Cylinder { diameter, height } => q.x.hypot(q.y) <= diameter * 0.5 + SAME && within(q.z, 0.0, height),
            StockShape::FromModel { .. } => false,
        }
    };
    facets.iter().all(|f| inside(f.a) && inside(f.b) && inside(f.c))
}

/// Whether the own block of `setup` is the one of `from`, turned by `turn`.
/// `true` too when `from` has none: there is nothing to compare.
fn same_block(world: &World, setup: Option<&str>, from: &str, turn: Location) -> bool {
    if same_model(world, setup, from, turn) {
        return true;
    }
    let block = |setup: Option<&str>| crate::setup::stock_entity(world, setup).and_then(|e| key_points(world, &e));
    let Some((mut real, round)) = block(Some(from)) else { return true };
    real.iter_mut().for_each(|p| *p = transform_point(*p, turn.pos, turn.rot));
    let Some((own, own_round)) = block(setup) else { return false };
    let ordered = own.len() == real.len() && own.iter().zip(&real).all(|(a, b)| near(a, b));
    // A turned block has its corners in another order. A model keeps its order.
    let all_in = |a: &[Point3], b: &[Point3]| a.len() <= 8 && a.iter().all(|p| b.iter().any(|q| near(p, q)));
    (round - own_round).abs() <= SAME && (ordered || all_in(&own, &real) && all_in(&real, &own))
}

#[cfg(test)]
#[path = "stock_sim_old_copy_tests.rs"]
mod tests;
