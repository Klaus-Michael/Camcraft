//! A copied stock that its source outgrew (#8078).
//!
//! `CreateSetup` from a datum copies the stock of the source setup one
//! time. When the user makes the source stock larger later, the copy stays
//! as it was. A setup that starts from its own stock is then planned and
//! judged against less material than the source setup hands on, and a rapid
//! can go into material that no check sees. The document holds the two
//! blocks and the turn between them, so the post gate compares them.
//!
//! ## The laws here
//!
//! - **Only an unedited copy is judged** (`schema::CopiedStock`). A stock
//!   that the user stated for the setup is the user's word: a different
//!   piece, or material removed outside the program (#320).
//! - **A copy of a copy is compared with the first stock** that is not an
//!   unedited copy itself. A setup between needs no operation for that.
//! - **Only missing material holds the post.** A copy that is larger than
//!   the source stock is the safe side.
//! - **The blocks are compared, not what the cuts leave.** Material that
//!   the source setup removes does not reduce its block here. The way out is
//!   to state the stock of the setup, or to take what the earlier one leaves.
//!
//! Provenance: our own design; the point-in-box and point-in-cylinder
//! tests are standard geometry. No vendor implementation inspected.

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::model;
use crate::schema::Location;
use crate::setup;
use crate::setup_align;
use crate::setup_stock::{self, StockSource};
use crate::stock::StockShape;

/// The least missing length that holds the post, mm: under the output
/// resolution of a post, over the snap of a turned block (1e-6 mm).
const TOL: f64 = 1e-3;

/// The problem of each setup of the program that starts from an unedited
/// copy of a stock that is larger now.
#[must_use]
pub fn program_problems(world: &World) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (_, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e).filter(|op| !op.suppressed) else {
            continue;
        };
        let Some(name) = setup::effective(world, op.setup.as_deref()) else {
            continue;
        };
        if seen.contains(&name) {
            continue;
        }
        out.extend(problem(world, &name));
        seen.push(name);
    }
    out
}

/// Why the own stock of `name` is a copy that is too small now, if it is.
fn problem(world: &World, name: &str) -> Option<String> {
    if setup_stock::effective(world, name) != Some(StockSource::Own) || setup_stock::has_declared_stock(world, Some(name)) {
        return None;
    }
    let from = source_setup(world, name)?;
    let own = setup::stock_entity(world, Some(name))?;
    let shape = model::stock_def_of(world, &own)?;
    let at = model::transform_of(world, &own).unwrap_or_default();
    let source = model::world_facets(world, &setup::stock_entity(world, Some(&from))?)?;
    let missing = crate::setup_relative::transform_between(world, &from, name).and_then(|t| {
        let points: Vec<Point3> =
            source.iter().flat_map(|f| [f.a, f.b, f.c]).map(|p| transform_point(p, t.pos, t.rot)).collect();
        let copy = setup_align::bounds(model::world_facets(world, &own).unwrap_or_default().iter().flat_map(|f| [f.a, f.b, f.c]));
        missing(&points, &shape, at, copy.map(|b| (b.min, b.max)))
    });
    let what = match missing {
        Ok(m) if m.is_empty() => return None,
        Ok(m) => format!("the stock of '{from}' is larger now and stands past it by {}, seen in '{name}'",m.join(", ")),
        Err(why) => format!("the two stocks cannot be compared ({why})"),
    };
    Some(format!(
        "setup '{name}' starts from its own stock, a copy of the stock of setup '{from}', but {what} - \
         a rapid in '{name}' can go into material that no check sees: set the stock of '{name}' again, \
         or let it take what the setup before it leaves behind"
    ))
}

/// The setup whose stock the copy of `name` goes back to: the first one that
/// is not an unedited copy itself. A setup between that takes what the one
/// before it leaves stands on the stock that it carries.
fn source_setup(world: &World, name: &str) -> Option<String> {
    let datum = |s: &str| setup::def_of(world, s).map(|d| d.datum_from).filter(|d| !d.is_empty() && setup::exists(world, d));
    let mut from = datum(name)?;
    // Each step goes to an earlier copy, so the count of setups ends a ring.
    for _ in 0..setup::names(world).len() {
        from = setup_stock::effective_stock_setup(world, Some(&from)).unwrap_or(from);
        if setup_stock::has_declared_stock(world, Some(&from)) {
            break;
        }
        let Some(before) = datum(&from) else { break };
        from = before;
    }
    (from != name).then_some(from)
}

/// Where `points` stand outside the copy, each as a length and a side.
/// A box and a bar are read in their own frame; a copy of a model is read
/// by its bounds (`copy`).
fn missing(points: &[Point3], shape: &StockShape, at: Location, copy: Option<(Point3, Point3)>) -> Result<Vec<String>, String> {
    let undo = setup_align::inverse(at);
    let (lo, hi, rot, round) = match shape {
        StockShape::Box { dx, dy, dz } => {
            (Point3::new(-dx * 0.5, -dy * 0.5, 0.0), Point3::new(dx * 0.5, dy * 0.5, *dz), Some(at.rot), None)
        }
        StockShape::Cylinder { diameter, height } => {
            (Point3::ZERO, Point3::new(0.0, 0.0, *height), Some(at.rot), Some(diameter * 0.5))
        }
        StockShape::FromModel { .. } => {
            let (lo, hi) = copy.ok_or("the copy has no geometry")?;
            (lo, hi, None, None)
        }
    };
    let mut past = [0.0_f64; 6];
    let mut out_of_round = 0.0_f64;
    for p in points {
        let q = if rot.is_some() { transform_point(*p, undo.pos, undo.rot) } else { *p };
        if !q.is_finite() {
            return Err("a point of a stock is not a finite number".into());
        }
        let sides = [lo.x - q.x, q.x - hi.x, lo.y - q.y, q.y - hi.y, lo.z - q.z, q.z - hi.z];
        for (i, v) in sides.into_iter().enumerate() {
            // The side of a bar is its radius, not a flat face.
            if round.is_none() || i >= 4 {
                past[i] = past[i].max(v);
            }
        }
        if let Some(r) = round {
            out_of_round = out_of_round.max(q.x.hypot(q.y) - r);
        }
    }
    let mut out: Vec<String> = past
        .into_iter()
        .enumerate()
        .filter(|(_, v)| *v > TOL)
        .map(|(i, v)| format!("{} {}", length(v), side(i, rot)))
        .collect();
    if out_of_round > TOL {
        out.push(format!("{} out from its round side", length(out_of_round)));
    }
    Ok(out)
}

fn length(v: f64) -> String {
    let v = (v * 1e3).round() / 1e3;
    format!("{v} mm")
}

/// The words for side `i` (-X, +X, -Y, +Y, -Z, +Z of the block) in the
/// setup frame; a side that is not square to the frame says so.
fn side(i: usize, rot: Option<[f64; 4]>) -> String {
    const NAMES: [&str; 6] = ["-X", "+X", "-Y", "+Y", "-Z", "+Z"];
    let sign = if i.is_multiple_of(2) { -1.0 } else { 1.0 };
    let mut n = [0.0; 3];
    n[i / 2] = sign;
    let n = Point3::new(n[0], n[1], n[2]);
    let n = rot.map_or(n, |r| quat_rotate_point(r, n));
    let square = [-n.x, n.x, -n.y, n.y, -n.z, n.z].into_iter().position(|v| v > 1.0 - 1e-9);
    match square {
        Some(k) => format!("in {}", NAMES[k]),
        None => format!("in {} of the tilted block", NAMES[i]),
    }
}
