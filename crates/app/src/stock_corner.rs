//! #8438: the box a stock corner is read from.
//!
//! A setup's own stock is its stock entity's box
//! ([`crate::model::stock_world_aabb_for`]). A setup that takes what an
//! earlier setup leaves (`StockSource::FromPrevious`) NEVER reads its
//! own block: it reads [`crate::held_stock::rough`] and
//! [`crate::held_stock::Held::whole`], uncut and cut alike, in that
//! setup's frame (the frame the work zero is stored in). A film thinner
//! than [`crate::held_stock::TOL`] is not material, and a corner of
//! that film is not a stock corner. When the sim cannot say what is
//! left, the refusal is named and the raw block is not used.
//!
//! `held` itself is the jaw fit: it refuses a body whose side faces are
//! known only to one grid cell. A stock corner is that body's box, so
//! this reader uses `rough`, which keeps the cell and still names a walk
//! the sim will not do.
//!
//! Provenance: our own reading of the carried body (#317), the stock
//! point (#771) and the held stock (#8305). No vendor material.

use flecs_ecs::prelude::World;

use crate::geometry::{Aabb, Point3};
use crate::held_stock::{Held, TOL};
use crate::setup_stock::StockSource;

/// A stored zero this close to the material is on it.
const ON_MM: f64 = 1e-3;

/// What a stock-corner read found.
#[derive(Clone, Debug)]
pub enum Read {
    /// The box to measure a corner from.
    Box(Aabb),
    /// The setup has no stock entity.
    NoStock,
    /// The sim cannot say what material is left. The text is the reason.
    Unknown(String),
}

/// The box a stock corner of `setup` is read from (`None` setup: the active one).
#[must_use]
pub fn read(world: &World, setup: Option<&str>) -> Read {
    let Some(name) = crate::setup::effective(world, setup) else {
        return raw_read(world, setup);
    };
    if crate::setup_stock::effective(world, &name) != Some(StockSource::FromPrevious) {
        return raw_read(world, Some(&name));
    }
    let held = match crate::held_stock::rough(world, Some(&name)) {
        Ok(Some(h)) => h,
        Ok(None) => return Read::Unknown(no_earlier(world, &name)),
        Err(why) => return Read::Unknown(why),
    };
    match held.whole() {
        Ok(b) => Read::Box(b),
        Err(why) => Read::Unknown(why),
    }
}

fn no_earlier(world: &World, name: &str) -> String {
    crate::setup_stock::carry_refusal(world, name)
        .unwrap_or_else(|| format!("'{name}' takes stock over, and no setup before it has a stock"))
}

fn raw_read(world: &World, setup: Option<&str>) -> Read {
    match crate::model::stock_world_aabb_for(world, setup) {
        Some(b) => Read::Box(b),
        None => Read::NoStock,
    }
}

/// The box, or `no_stock` when the setup has none. An unknown carry is
/// the sim's own words.
pub fn measure(world: &World, setup: Option<&str>, no_stock: &str) -> Result<Aabb, String> {
    match read(world, setup) {
        Read::Box(b) => Ok(b),
        Read::NoStock => Err(no_stock.to_string()),
        Read::Unknown(why) => Err(why),
    }
}

/// Distance from `p` to the nearest point of `b` (0 when `p` is inside or on it).
fn gap(p: Point3, b: &Aabb) -> f64 {
    let dx = (b.min.x - p.x).max(p.x - b.max.x).max(0.0);
    let dy = (b.min.y - p.y).max(p.y - b.max.y).max(0.0);
    let dz = (b.min.z - p.z).max(p.z - b.max.z).max(0.0);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn nudge(v: f64, lo: f64, hi: f64) -> f64 {
    if hi - lo > 2.0 * ON_MM {
        v.clamp(lo + ON_MM, hi - ON_MM)
    } else {
        0.5 * (lo + hi)
    }
}

fn point_in_piece(held: &Held, qx: f64, qy: f64, qz: f64) -> bool {
    let d = &held.body().dex;
    let z_tol = held.tol.max(ON_MM);
    let on_z = |spans: &[(f64, f64)]| {
        spans.iter().any(|&(lo, hi)| hi - lo > TOL && qz >= lo - z_tol && qz <= hi + z_tol)
    };
    let ix = ((qx - d.x0) / d.cell).floor() as isize;
    let iy = ((qy - d.y0) / d.cell).floor() as isize;
    let cols = held.columns();
    let near = (-2..=2).any(|dy| {
        let ny = iy + dy;
        (0..d.ny as isize).contains(&ny)
            && (-2..=2).any(|dx| {
                let nx = ix + dx;
                (0..d.nx as isize).contains(&nx)
                    && cols.get(ny as usize * d.nx + nx as usize).is_some_and(|s| on_z(s))
            })
    });
    if !near {
        return false;
    }
    held.body().continuous_spans_at(qx, qy).map_or(true, |s| on_z(&s))
}

fn material_at(held: &Held, b: &Aabb, pos: Point3) -> bool {
    point_in_piece(held, nudge(pos.x, b.min.x, b.max.x), nudge(pos.y, b.min.y, b.max.y), pos.z)
}

fn distance_from(held: &Held, pos: Point3) -> Option<f64> {
    let body = held.body();
    let d = &body.dex;
    let mut best: Option<(f64, Point3)> = None;
    for (k, spans) in held.columns().iter().enumerate().filter(|(_, s)| !s.is_empty()) {
        let c = d.center(k % d.nx, k / d.nx);
        let (dx, dy) = (c.x - pos.x, c.y - pos.y);
        for &(lo, hi) in spans {
            let cz = pos.z.clamp(lo, hi);
            let d2 = dx * dx + dy * dy + (cz - pos.z).powi(2);
            if best.is_none_or(|(b, _)| d2 < b) {
                best = Some((d2, Point3::new(c.x, c.y, cz)));
            }
        }
    }
    let (d2, target) = best?;
    let mut dist = d2.sqrt();
    if dist > 0.0 && body.has_continuous_history() {
        let (mut air, mut solid) = (0.0_f64, 1.0_f64);
        for _ in 0..16 {
            let mid = 0.5 * (air + solid);
            let qx = pos.x + mid * (target.x - pos.x);
            let qy = pos.y + mid * (target.y - pos.y);
            let qz = pos.z + mid * (target.z - pos.z);
            if point_in_piece(held, qx, qy, qz) {
                solid = mid;
            } else {
                air = mid;
            }
        }
        dist *= solid;
    }
    Some(dist)
}

/// Whether `pos` on the bounding box `b` of `setup` sits on actual carried
/// material (`true` for own stock or when the carry cannot be sampled).
#[must_use]
pub(crate) fn has_material(world: &World, setup: Option<&str>, b: &Aabb, pos: Point3) -> bool {
    let Some(name) = crate::setup::effective(world, setup) else {
        return true;
    };
    if crate::setup_stock::effective(world, &name) != Some(StockSource::FromPrevious) {
        return true;
    }
    match crate::held_stock::rough(world, Some(&name)) {
        Ok(Some(held)) => material_at(&held, b, pos),
        _ => true,
    }
}

/// The Issues sentence when `name`'s stored work zero sits off the material
/// an earlier setup left, or at a point of its box where a cut removed the
/// material. `found` is that setup's [`read`], so a caller that already
/// measured does not run the sim again. `None` for own stock, a zero on
/// the material, or a carry the sim will not measure.
#[must_use]
pub fn off_line(world: &World, name: &str, found: &Read) -> Option<String> {
    if crate::setup_stock::effective(world, name) != Some(StockSource::FromPrevious) {
        return None;
    }
    let Read::Box(b) = found else { return None };
    let pos = crate::setup::wcs_entity(world, Some(name))
        .and_then(|e| crate::model::transform_of(world, &e))
        .map(|l| l.pos)?;
    if ![pos.x, pos.y, pos.z].iter().all(|v| v.is_finite()) {
        return None;
    }
    let d = gap(pos, b);
    if !d.is_finite() {
        return None;
    }
    if d > ON_MM {
        return Some(format!(
            "{name}: the work zero is {d:.2} mm off the material that is left"
        ));
    }
    if let Ok(Some(held)) = crate::held_stock::rough(world, Some(name))
        && !material_at(&held, b, pos)
    {
        return Some(match distance_from(&held, pos) {
            Some(dm) if dm > ON_MM => format!(
                "{name}: the work zero is {dm:.2} mm off the material that is left (no material at that point)"
            ),
            _ => format!(
                "{name}: no material is left at the work zero (a cut or hole removed that point)"
            ),
        });
    }
    None
}

/// The one-line box the Setups page shows for `found`.
#[must_use]
pub fn words_of(found: &Read, setup: Option<&str>) -> String {
    match found {
        Read::Box(b) => format_box(b),
        Read::NoStock => {
            let name = setup.unwrap_or("the setup");
            format!("setup '{name}' has no stock placed - place one on the Stock page")
        }
        Read::Unknown(why) => why.clone(),
    }
}

/// `min .. max` on X, Y and Z, one decimal, millimetres.
#[must_use]
pub fn format_box(b: &Aabb) -> String {
    format!(
        "box {:.1} .. {:.1} x {:.1} .. {:.1} x {:.1} .. {:.1}",
        b.min.x, b.max.x, b.min.y, b.max.y, b.min.z, b.max.z
    )
}
