//! The proofs of the V2 Circular (#4888) on the FINAL moves: they read the
//! emitted moves, the circle and the tool, never the verdict of a stage and
//! never the plan of the path. A claim that does not hold is a refusal.
//! Provenance: our own design record `docs/decisions/4888-v2-circular.md`;
//! the crossing of a ray and a circle, and the sweep of a disc on a ray, are
//! elementary plane geometry.

use std::f64::consts::{PI, TAU};

use crate::approach::DEFAULT_PLUNGE_HEIGHT;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::machining2d::Band;
use super::path::{RISE, wall_margin};

/// The rounding (mm) that the moves may have against the exact circle.
const EXACT: f64 = 2e-6;
const SAME_Z: f64 = 1e-6;
/// The rays of the floor proof.
const RAYS: usize = 720;

/// What the proofs know: the circle of the tool centre on the wall, the tool, the heights and the rates.
pub(super) struct Facts<'a> {
    pub at: Point2,
    pub rc: f64,
    pub r: f64,
    /// Each level with the top of the material that it cuts.
    pub levels: &'a [(f64, f64)],
    /// The top of the stock anywhere, and the highest that the stock over the hole can stand at the start.
    pub raw_top: f64,
    pub hole_top: f64,
    pub clearance: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    pub climb: bool,
    /// The tool may go straight down into material.
    pub plunge: bool,
    /// The angle (deg) of a helix.
    pub angle: f64,
    /// Each band of the tool, the flute first, with the top of the stock that it can reach.
    pub bands: &'a [(&'a Band, f64)],
}

/// The first band that would touch the wall of the hole when the tip goes down to `z` with its centre `off` from the
/// centre of the hole: below the top of the stock that it can reach each band must stay inside the circle of radius
/// `rc + r` that the levels above opened.
pub(super) fn column_clear<'a>(bands: &[(&'a Band, f64)], off: f64, z: f64, wall: f64) -> Option<&'a Band> {
    bands.iter().find(|(b, top)| z + b.lo < top - SAME_Z && off + b.r > wall + EXACT).map(|(b, _)| *b)
}

fn from_centre(f: &Facts<'_>, x: f64, y: f64) -> f64 {
    (x - f.at.x).hypot(y - f.at.y)
}

/// The radii about the centre where the flat arc `m` crosses the ray of direction `u`.
fn crossings(m: &Move, f: &Facts<'_>, u: (f64, f64), out: &mut Vec<f64>) {
    let Some(arc) = m.arc else { return };
    let c = (arc.center.x - f.at.x, arc.center.y - f.at.y);
    let rad = (m.from.x - arc.center.x).hypot(m.from.y - arc.center.y);
    let (_, sweep) = arc.radius_sweep(m.from, m.to);
    let along = c.0 * u.0 + c.1 * u.1;
    let disc = rad * rad - (c.0 * u.1 - c.1 * u.0).powi(2);
    if disc < 0.0 {
        return;
    }
    let a0 = (m.from.y - arc.center.y).atan2(m.from.x - arc.center.x);
    for t in [along - disc.sqrt(), along + disc.sqrt()] {
        let a = (t * u.1 - c.1).atan2(t * u.0 - c.0);
        let gone = if arc.ccw { a - a0 } else { a0 - a }.rem_euclid(TAU);
        if t >= 0.0 && gone <= sweep {
            out.push(t);
        }
    }
}

/// The floor of one level on [`RAYS`] rays: the flat of the cutter must sweep each one from the centre to the wall. Only
/// feeds at the depth of the level count, and the disc of a straight descent that ends there.
fn floor(level: &[&Move], f: &Facts<'_>, z: f64) -> Result<(), String> {
    let wall = f.rc + f.r;
    let down = level.iter().filter(|m| m.arc.is_none() && (m.to.z - z).abs() < SAME_Z).map(|m| f.r - from_centre(f, m.to.x, m.to.y)).fold(0.0, f64::max);
    let (mut hits, mut bands) = (Vec::new(), Vec::new());
    for k in 0..RAYS {
        let (s, c) = (k as f64 / RAYS as f64 * TAU + 1e-3).sin_cos();
        hits.clear();
        for m in level.iter().filter(|m| (m.from.z - z).abs() < SAME_Z && (m.to.z - z).abs() < SAME_Z) {
            crossings(m, f, (c, s), &mut hits);
        }
        bands.clear();
        bands.extend(hits.iter().map(|t| (t - f.r, t + f.r)));
        bands.sort_by(|a: &(f64, f64), b| a.0.total_cmp(&b.0));
        let mut reach = down;
        for (lo, hi) in &bands {
            if *lo > reach + EXACT {
                break;
            }
            reach = reach.max(*hi);
        }
        if reach < wall - EXACT {
            return Err(format!("would leave material on the floor at Z{z:.3}, {reach:.3} mm from the centre"));
        }
    }
    Ok(())
}

/// One move that feeds: inside the wall, never under its level, at its own rate, and each way down as it was chosen.
fn feed_move(m: &Move, f: &Facts<'_>, (z, top): (f64, f64)) -> Result<(), String> {
    let place = format!("X{:.3} Y{:.3} Z{:.3}", m.to.x, m.to.y, m.to.z);
    let far = match m.arc {
        Some(a) => from_centre(f, a.center.x, a.center.y) + (m.from.x - a.center.x).hypot(m.from.y - a.center.y).max((m.to.x - a.center.x).hypot(m.to.y - a.center.y)),
        None => from_centre(f, m.from.x, m.from.y).max(from_centre(f, m.to.x, m.to.y)),
    };
    if far > f.rc + EXACT {
        return Err(format!("planned a move over the wall at {place}"));
    }
    if m.to.z < z - SAME_Z {
        return Err(format!("planned a move under the level Z{z:.3} at {place}"));
    }
    let (run, drop) = ((m.to.x - m.from.x).hypot(m.to.y - m.from.y), m.from.z - m.to.z);
    if drop.abs() <= 1e-9 {
        if (m.from.z - z).abs() > SAME_Z || m.arc.is_none() {
            return Err(format!("planned a cut that is no arc of the level Z{z:.3} at {place}"));
        }
        if m.feed != Some(f.feed) {
            return Err(format!("planned a cut at the wrong feed at {place}"));
        }
        return Ok(());
    }
    if drop < 0.0 && m.arc.is_some_and(|a| a.ccw == f.climb) && (m.from.z - z).abs() < SAME_Z && -drop <= RISE + SAME_Z && m.feed == Some(f.feed) {
        // The way off the wall: it starts at the level and rises a little. No cut can follow it: that cut would not start
        // at the level.
        return Ok(());
    }
    if drop < 0.0 || m.feed != Some(f.plunge_feed) {
        return Err(format!("planned a way down at the wrong feed or upwards at {place}"));
    }
    if m.arc.is_none() {
        // Straight down: in the air, or into material only when that is the chosen entry; never on the wall.
        if run > 1e-9 || (m.to.z < top - SAME_Z && !f.plunge) {
            return Err(format!("planned a descent into material that is no helix at {place}"));
        }
        if from_centre(f, m.to.x, m.to.y) > f.rc - wall_margin(f.rc) + EXACT {
            return Err(format!("planned a descent on the wall at {place}"));
        }
        return Ok(());
    }
    let arc_len = m.arc.map(|a| a.radius_sweep(m.from, m.to)).map_or(0.0, |(rad, sweep)| rad * sweep);
    let centred = m.arc.is_some_and(|a| from_centre(f, a.center.x, a.center.y) <= EXACT);
    if !centred || drop.atan2(arc_len).to_degrees() > f.angle + 0.01 {
        return Err(format!("planned a helix that is off the centre or steeper than its angle at {place}"));
    }
    Ok(())
}

/// One rapid: across only at the clearance plane; up anywhere but at the wall; down only in the proved column.
fn rapid_move(m: &Move, f: &Facts<'_>, top: f64) -> Result<(), String> {
    let across = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
    let low = m.from.z.min(m.to.z);
    if across && low < f.clearance - SAME_Z {
        return Err(format!("planned a rapid across at Z{low:.3}, under the clearance plane"));
    }
    let off = from_centre(f, m.to.x, m.to.y);
    if low < f.raw_top.max(top) - SAME_Z && off > f.rc - wall_margin(f.rc) + EXACT {
        return Err("planned a lift on the wall".to_string());
    }
    if m.to.z < m.from.z && low < f.clearance - SAME_Z {
        if low < top + DEFAULT_PLUNGE_HEIGHT - SAME_Z {
            return Err(format!("planned a rapid down to Z{low:.3}, too near the material at Z{top:.3}"));
        }
        if let Some(b) = column_clear(f.bands, off, low, f.rc + f.r) {
            return Err(format!("planned a rapid down to Z{low:.3} where the {} (Ø{:.1}) would touch the wall", b.name, 2.0 * b.r));
        }
    }
    Ok(())
}

/// Each claim of the path on its final moves; the first one that does not hold, as text.
pub(super) fn judge(path: &Toolpath, f: &Facts<'_>) -> Result<(), String> {
    if !path.all_finite() || !path.is_chained() {
        return Err("does not make one path".to_string());
    }
    let ends = |z: Option<f64>| z.is_some_and(|z| (z - f.clearance).abs() < SAME_Z);
    if !ends(path.start().map(|p| p.z)) || !ends(path.end().map(|p| p.z)) {
        return Err("does not start and end at the clearance plane".to_string());
    }
    // The feeds between two times at the clearance plane are one level.
    let mut cuts: Vec<Vec<&Move>> = vec![Vec::new()];
    for m in &path.moves {
        let Some(&(z, top)) = f.levels.get(cuts.len() - 1) else {
            if m.kind == MoveKind::Rapid && m.to.z >= f.clearance - SAME_Z {
                continue;
            }
            return Err("has more levels than it should".to_string());
        };
        if m.kind == MoveKind::Rapid {
            // The first level: the stock over the hole can stand higher than the ladder starts.
            rapid_move(m, f, if cuts.len() == 1 { top.max(f.hole_top) } else { top })?;
            if m.to.z >= f.clearance - SAME_Z && cuts.last().is_some_and(|c| !c.is_empty()) {
                cuts.push(Vec::new());
            }
        } else {
            feed_move(m, f, (z, top))?;
            if let Some(c) = cuts.last_mut() {
                c.push(m);
            }
        }
    }
    if cuts.len() != f.levels.len() + 1 {
        return Err("does not cut each level".to_string());
    }
    for (level, &(z, _)) in cuts.iter().zip(f.levels) {
        let mut turned = 0.0;
        for m in level.iter().filter(|m| (m.from.z - z).abs() < SAME_Z && (m.to.z - z).abs() < SAME_Z) {
            let Some(a) = m.arc else { continue };
            let rad = (m.from.x - a.center.x).hypot(m.from.y - a.center.y);
            if a.ccw != f.climb {
                return Err(format!("turns the wrong way round at Z{z:.3}"));
            }
            if from_centre(f, a.center.x, a.center.y) <= EXACT && (rad - f.rc).abs() <= EXACT {
                turned += a.radius_sweep(m.from, m.to).1;
            }
        }
        if (turned - 2.0 * PI).abs() > 1e-6 {
            return Err(format!("does not cut one full circle on the wall at Z{z:.3} ({:.1} deg)", f64::to_degrees(turned)));
        }
        floor(level, f, z)?;
    }
    Ok(())
}
