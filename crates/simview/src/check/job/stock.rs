//! The stock of a sim job in the program's frame (#2588): an analytic box or upright
//! cylinder. A mesh stock is not judged: the stock check reads each column from below on the
//! rule that material is removed from above only, and an overhang of a mesh breaks it.
//! Provenance: our own mapping over `camcraft_sim::sim_bundle`; the circumscribed polygon
//! of a circle is elementary geometry.

use camcraft_sim::geometry::{cylinder, Point3, Triangle};
use camcraft_sim::sim_bundle::{AnalyticStock, AnalyticStockShape, LoadedStock};
use camcraft_sim::stock_sim::{SdfField, Stock, FIELD_BAND};

/// The sides of the polygon that stands for a round stock.
const SIDES: u32 = 180;
/// Two numbers of one stock that differ by more than this (mm) do not agree.
const AGREE: f64 = 1e-6;

/// The stock box in the program's frame (or why it is not judged), and whether it is round.
pub(super) fn place(stock: &LoadedStock, origin: [f64; 3]) -> (Result<[f64; 6], String>, bool) {
    match stock {
        LoadedStock::Mesh(m) => (
            Err(format!(
                "the job states its stock as a mesh ({}): an overhang can hide material from the stock check, so a mesh stock is not judged",
                m.file
            )),
            false,
        ),
        LoadedStock::Analytic(a) => (analytic(a, origin), a.shape == AnalyticStockShape::Cylindrical),
    }
}

fn analytic(a: &AnalyticStock, origin: [f64; 3]) -> Result<[f64; 6], String> {
    let e = a.extents_mm.ok_or("the job's analytic_stock states no extents_mm, so its place is not known")?;
    let size = [0, 1, 2].map(|k| e.max[k] - e.min[k]);
    if !size.iter().all(|s| s.is_finite() && *s > 0.0) {
        return Err("the job's stock extents_mm are not a box".into());
    }
    let agree = |x: f64, y: f64| (x - y).abs() <= AGREE;
    let round = a.shape == AnalyticStockShape::Cylindrical;
    let upright = a
        .cyl_axis
        .as_ref()
        .and_then(|v| v.as_array())
        .is_some_and(|v| matches!(v.iter().map(|c| c.as_f64()).collect::<Vec<_>>()[..], [Some(x), Some(y), Some(z)] if x == 0.0 && y == 0.0 && z.abs() == 1.0));
    if round && !upright {
        return Err("the job's cylinder stock does not state an upright cyl_axis".into());
    }
    let mut stated = vec![(a.size_mm[0], size[0]), (a.size_mm[1], size[1])];
    // A cylinder may leave size_mm.z out: the loader reads it as 0.
    if !round || a.size_mm[2] != 0.0 {
        stated.push((a.size_mm[2], size[2]));
    }
    if let Some(top) = a.top_z_mm {
        stated.push((top, e.max[2]));
    }
    if round {
        stated.push((size[0], size[1]));
    }
    if !stated.iter().all(|(x, y)| agree(*x, *y)) {
        return Err("the job's stock size_mm, top_z_mm and extents_mm do not agree".into());
    }
    Ok([0, 1, 2, 3, 4, 5].map(|k| if k < 3 { e.min[k] - origin[k] } else { e.max[k - 3] - origin[k - 3] }))
}

/// The field of the upright cylinder in `stock_box`: a polygon around its circle, so that no
/// material of the round stock is missing.
pub fn round_stock(stock_box: [f64; 6], cell: f64) -> Result<Stock, camcraft_sim::stock_sim::StockError> {
    let [x0, y0, z0, x1, y1, z1] = stock_box;
    let (cx, cy) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
    let around = (x1 - x0) / (std::f64::consts::PI / f64::from(SIDES)).cos();
    let at = |p: Point3| Point3::new(p.x + cx, p.y + cy, if p.z == 0.0 { z0 } else { z1 });
    let facets: Vec<Triangle> = cylinder(around, z1 - z0, SIDES)
        .facets
        .iter()
        .map(|t| Triangle::new(at(t.a), at(t.b), at(t.c)))
        .collect();
    SdfField::from_prism(&facets, cell, FIELD_BAND).map(Stock::Field)
}
