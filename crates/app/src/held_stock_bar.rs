//! A bar (#8305): the simulation's lattice knows the round sides of one that lies
//! to a grid cell only, so an uncut bar is read as a closed prism on its circle.
//! Provenance: the sagitta of a chord, `r (1 - cos(pi / n))`, plain geometry.

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, Triangle, transform_point};
use crate::stock::StockShape;
use crate::stock_sim::{self, Body, Dexel};
use crate::{model, setup, stock_follow};

/// The most that a flat of the prism stands inside the circle, mm: a tenth of
/// what counts as contact.
const SAG: f64 = 0.1 * super::TOL;

/// The stock of `setup`, when it is a bar that lies, on a grid for `tool_r`, and
/// the prism that it was read as.
///
/// # Errors
/// The stock is oblique, or its grid cannot be built.
pub(super) fn lying(world: &World, setup: &str, tool_r: f64) -> Result<Option<(Body, Vec<Triangle>)>, String> {
    let Some((prism, axis)) = bar(world, setup)? else { return Ok(None) };
    if axis.z.abs() >= 0.5 {
        return Ok(None);
    }
    let cell = stock_sim::stock_grid(world, Some(setup), tool_r)?.cell;
    let dex = Dexel::from_facets(&prism, cell).map_err(|e| e.to_string())?;
    Ok(Some((Body::on_mesh(dex, &prism), prism)))
}

/// The stock of `setup` as a fine prism, when it is a bar, standing or lying.
///
/// # Errors
/// The stock is oblique.
pub(super) fn prism_of(world: &World, setup: &str) -> Result<Option<Vec<Triangle>>, String> {
    Ok(bar(world, setup)?.map(|(prism, _)| prism))
}

/// The prism of a bar, and the way that its axis points.
fn bar(world: &World, setup: &str) -> Result<Option<(Vec<Triangle>, Point3)>, String> {
    let Some(e) = setup::stock_entity(world, Some(setup)) else { return Ok(None) };
    let Some(shape) = model::stock_def_of(world, &e) else { return Ok(None) };
    let (shape, loc) = stock_follow::sim_frame(&shape, model::transform_of(world, &e).unwrap_or_default())?;
    let StockShape::Cylinder { diameter, height } = shape else { return Ok(None) };
    let axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, loc.rot);
    let place = |p: Point3| transform_point(p, loc.pos, loc.rot);
    let prism = prism(0.5 * diameter, height).iter().map(|t| Triangle::new(place(t.a), place(t.b), place(t.c))).collect();
    Ok(Some((prism, axis)))
}

/// A closed prism with its corners on a circle of radius `r`, from Z 0 to
/// `height`. A corner is at each quarter, so it is as wide as the bar.
fn prism(r: f64, height: f64) -> Vec<Triangle> {
    let half = (1.0 - (SAG / r).min(0.5)).acos();
    let n = 4 * ((0.25 * std::f64::consts::PI / half).ceil().clamp(4.0, 1024.0) as usize);
    let at = |k: usize, z: f64| {
        let (s, c) = (std::f64::consts::TAU * (k % n) as f64 / n as f64).sin_cos();
        Point3::new(r * c, r * s, z)
    };
    let (low, high) = (Point3::ZERO, Point3::new(0.0, 0.0, height));
    (0..n)
        .flat_map(|k| {
            let (a, b, c, d) = (at(k, 0.0), at(k + 1, 0.0), at(k + 1, height), at(k, height));
            [Triangle::new(a, b, c), Triangle::new(a, c, d), Triangle::new(low, b, a), Triangle::new(high, d, c)]
        })
        .collect()
}
