//! Off-stock overhang checks for placed DXF profiles (#3292): exact
//! distance by which a placed `SketchData` leaves the top face of its
//! setup's stock, and the warning text that names the profile and distance.
//!
//! Provenance: our own design using 2D Euclidean distance to box/disk
//! footprints over `SketchData` primitives and `sketch::stock_face`.
//! No vendor material consulted.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use camcraft_geometry::drawing::Entity2D as Primitive;
use camcraft_geometry::geo2d::Point2;
use flecs_ecs::prelude::World;

use crate::geometry::{Point3, transform_inverse_point, transform_point};
use crate::model;
use crate::schema::Location;
use crate::sketch;
use crate::sketch_data::SketchData;
use crate::stock::StockShape;

/// Numerical floor (mm) below which a boundary touch is not reported as off stock.
const OFF_STOCK_TOL_MM: f64 = 1e-6;

#[derive(Clone, Copy)]
enum StockFootprint {
    Box { min: [f64; 2], max: [f64; 2] },
    Circle { radius: f64 },
}

impl StockFootprint {
    fn point_dist(self, p: Point2) -> f64 {
        match self {
            StockFootprint::Box { min, max } => {
                let dx = (min[0] - p.x).max(0.0).max(p.x - max[0]);
                let dy = (min[1] - p.y).max(0.0).max(p.y - max[1]);
                dx.hypot(dy)
            }
            StockFootprint::Circle { radius } => (p.x.hypot(p.y) - radius).max(0.0),
        }
    }
}

fn stock_footprint(world: &World, declared: Option<&str>) -> Option<StockFootprint> {
    let stock = crate::setup::stock_entity(world, declared)?;
    let shape = model::stock_def_of(world, &stock)?;
    let at = model::transform_of(world, &stock).unwrap_or_default();
    let face = sketch::stock_face(world, declared).ok().flatten()?;
    if matches!(shape, StockShape::FromModel { .. }) {
        let tris = model::facets_of(world, &stock)?;
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        let mut any = false;
        for tri in tris.iter() {
            for v in [tri.a, tri.b, tri.c] {
                let p_world = transform_point(v, at.pos, at.rot);
                let p_face = transform_inverse_point(p_world, face.pos, face.rot);
                if p_face.x.is_finite() && p_face.y.is_finite() {
                    min[0] = min[0].min(p_face.x);
                    min[1] = min[1].min(p_face.y);
                    max[0] = max[0].max(p_face.x);
                    max[1] = max[1].max(p_face.y);
                    any = true;
                }
            }
        }
        return any.then_some(StockFootprint::Box { min, max });
    }
    let up = crate::geometry::quat_rotate_point(at.rot, Point3::new(0.0, 0.0, 1.0));
    let (shape, _) = if up.z >= 1.0 - 1e-9 {
        (shape, at)
    } else {
        crate::stock_follow::sim_frame(&shape, at).ok()?
    };
    match shape {
        StockShape::Box { dx, dy, .. } if dx.is_finite() && dy.is_finite() => Some(StockFootprint::Box {
            min: [-dx * 0.5, -dy * 0.5],
            max: [dx * 0.5, dy * 0.5],
        }),
        StockShape::Cylinder { diameter, .. } if diameter.is_finite() => {
            Some(StockFootprint::Circle { radius: diameter * 0.5 })
        }
        _ => None,
    }
}

fn angle_on_arc(angle: f64, start: f64, sweep: f64) -> bool {
    let travel = if sweep >= 0.0 {
        (angle - start).rem_euclid(TAU)
    } else {
        (start - angle).rem_euclid(TAU)
    };
    travel <= sweep.abs() + 1e-12
}

fn box_corner_outward(c: Point2, min: [f64; 2], max: [f64; 2]) -> (f64, f64) {
    let dx = if c.x < min[0] {
        c.x - min[0]
    } else if c.x > max[0] {
        c.x - max[0]
    } else {
        0.0
    };
    let dy = if c.y < min[1] {
        c.y - min[1]
    } else if c.y > max[1] {
        c.y - max[1]
    } else {
        0.0
    };
    (dx, dy)
}

fn max_off_footprint_mm(data: &SketchData, at: Location, footprint: StockFootprint) -> f64 {
    let Some((tx, ty, angle_deg)) = sketch::face_placement(at) else {
        return 0.0;
    };
    let rad = angle_deg.to_radians();
    let (sin, cos) = rad.sin_cos();
    let xform = |p: Point2| Point2::new(tx + p.x * cos - p.y * sin, ty + p.x * sin + p.y * cos);
    let mut worst = 0.0_f64;
    for item in data.primitives() {
        let d = match item.primitive {
            Primitive::Line { start, end } => {
                footprint.point_dist(xform(start)).max(footprint.point_dist(xform(end)))
            }
            Primitive::Circle { center, radius } => {
                let c = xform(center);
                match footprint {
                    StockFootprint::Circle { radius: sr } => (c.x.hypot(c.y) + radius - sr).max(0.0),
                    StockFootprint::Box { min, max } => {
                        let mut m = [
                            Point2::new(c.x + radius, c.y),
                            Point2::new(c.x - radius, c.y),
                            Point2::new(c.x, c.y + radius),
                            Point2::new(c.x, c.y - radius),
                        ]
                        .into_iter()
                        .map(|p| footprint.point_dist(p))
                        .fold(0.0_f64, f64::max);
                        let (dx, dy) = box_corner_outward(c, min, max);
                        if dx != 0.0 && dy != 0.0 {
                            m = m.max(dx.hypot(dy) + radius);
                        }
                        m
                    }
                }
            }
            Primitive::Arc { center, radius, start_angle, sweep_angle } => {
                let c = xform(center);
                let start = start_angle + rad;
                let on = |a: f64| Point2::new(c.x + radius * a.cos(), c.y + radius * a.sin());
                let mut m = footprint.point_dist(on(start)).max(footprint.point_dist(on(start + sweep_angle)));
                match footprint {
                    StockFootprint::Circle { radius: sr } => {
                        if (c.x != 0.0 || c.y != 0.0) && angle_on_arc(c.y.atan2(c.x), start, sweep_angle) {
                            m = m.max((c.x.hypot(c.y) + radius - sr).max(0.0));
                        }
                    }
                    StockFootprint::Box { min, max } => {
                        for a in [0.0, FRAC_PI_2, PI, 3.0 * FRAC_PI_2] {
                            if angle_on_arc(a, start, sweep_angle) {
                                m = m.max(footprint.point_dist(on(a)));
                            }
                        }
                        let (dx, dy) = box_corner_outward(c, min, max);
                        if dx != 0.0 && dy != 0.0 && angle_on_arc(dy.atan2(dx), start, sweep_angle) {
                            m = m.max(dx.hypot(dy) + radius);
                        }
                    }
                }
                m
            }
        };
        if d.is_finite() {
            worst = worst.max(d);
        }
    }
    if worst > OFF_STOCK_TOL_MM { worst } else { 0.0 }
}

/// Distance in mm by which `data` placed at `at` extends off its setup's
/// stock top face; `None` when inside the stock top or without a stock.
#[must_use]
pub fn off_stock_mm(world: &World, declared: Option<&str>, data: &SketchData, at: Location) -> Option<f64> {
    let footprint = stock_footprint(world, declared)?;
    let mm = max_off_footprint_mm(data, at, footprint);
    (mm > OFF_STOCK_TOL_MM).then_some(mm)
}

/// Distance in mm by which the placed profile `name` extends off its
/// setup's stock top face; `None` when inside or missing.
#[must_use]
pub fn profile_off_stock_mm(world: &World, name: &str) -> Option<f64> {
    let (entity, sketch) = sketch::find(world, name)?;
    let at = model::transform_of(world, &entity).unwrap_or_default();
    off_stock_mm(world, sketch.setup.as_deref(), &sketch.data, at)
}

/// Format a non-negative distance without trailing zeros, keeping precision
/// for sub-0.01 mm values so small overshoots never print as `0`: a positive
/// value below the shown 0.0001 prints as `<0.0001`.
#[must_use]
pub fn format_mm(mm: f64) -> String {
    let raw = if mm < 0.01 { format!("{mm:.4}") } else { format!("{mm:.2}") };
    let trimmed = raw.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "0" || trimmed == "-0" {
        if mm > 0.0 { "<0.0001".to_owned() } else { "0".to_owned() }
    } else {
        trimmed.to_owned()
    }
}

/// Warning text naming `name` and its distance in mm off the stock top.
#[must_use]
pub fn off_stock_warning_text(name: &str, mm: f64) -> String {
    format!("profile '{name}' extends {} mm off the stock top", format_mm(mm))
}

/// Off-stock warning for placed profile `name`, if it extends off the
/// stock top face.
#[must_use]
pub fn off_stock_warning(world: &World, name: &str) -> Option<String> {
    profile_off_stock_mm(world, name).map(|mm| off_stock_warning_text(name, mm))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #5948 quick pass: an overshoot above the 1e-6 mm floor never prints as `0`.
    #[test]
    fn tiny_positive_overshoot_never_formats_as_zero() {
        assert_eq!(format_mm(0.0), "0");
        assert_eq!(format_mm(2e-6), "<0.0001");
        assert_eq!(format_mm(4.9e-5), "<0.0001");
        assert_eq!(format_mm(0.001 / 25.4), "<0.0001");
        assert_eq!(format_mm(0.0005), "0.0005");
        assert_eq!(format_mm(0.005), "0.005");
        assert_eq!(format_mm(57.69), "57.69");
        assert_eq!(format_mm(9.5), "9.5");
        assert_eq!(format_mm(10.0), "10");
        assert_eq!(format_mm(OFF_STOCK_TOL_MM * 2.0), "<0.0001");
    }
}
