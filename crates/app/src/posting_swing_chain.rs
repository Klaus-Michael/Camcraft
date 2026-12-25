//! What the work sweeps as its rotaries turn - about one line through
//! the WCS origin (#804, #1107, moved here from `posting_index_swing`) -
//! and on stacked rotaries (#1973): a table-table
//! trunnion's A cradle carrying its C platter (`fixture_chain`). The
//! work turns on C about the C line, and the whole platter on A about
//! the A line, which stands where the machine file's C `offset` puts it
//! from the WCS origin (the platter's centre) - not through the origin.
//! Over every A and every C the work stays within a radius of the A
//! line, and within a span along it: the tool at the safe Z, the face
//! the trunnion stands on and the standing steel are judged against that
//! cylinder exactly as a single rotary's are (`posting_index_swing`,
//! `posting_swing_standing`).
//!
//! The sweep, exactly. A point `p` turned on C runs a circle about the C
//! line: centre `c` on it, radius `rho`. Its distance from the A line
//! (point `a`, unit `u`) is `|P(c - a) + rho w|`, `P` the projection off
//! `u`, `w` a unit vector of the circle's plane. With the A and C lines
//! square to each other (every AC and BC trunnion) the plane holds `u`
//! and `e = C x A`, so `P w = cos t e` and the farthest point is
//! `sqrt(|P(c - a)|^2 + 2 rho |P(c - a) . e| + rho^2)` - with the lines
//! meeting (offset zero) exactly the distance from the origin, the
//! stacked law's old sphere. Lines not square are bounded by
//! `|P(c - a)| + rho` (an over-report, never a hide). Along the A line
//! the circle spans `(c - a) . u` plus or minus `rho` times the sine of
//! the angle between the lines.
//!
//! What it cannot read by a radius - steel reaching across the A line -
//! the op's own track still judges (`verify::chain_work_hits`): a strike
//! there refuses by name; no strike leaves it named not judged, since a
//! turn between ops at the safe Z is not on any op's track.
//!
//! Provenance: rigid motion about fixed lines (Craig, "Introduction to
//! Robotics"); circle-to-line distance by projection; our own design.

use flecs_ecs::prelude::{Entity, World};

use super::index_swing::{Nose, MARGIN_MM};
use crate::fixture::FixtureBox;
use crate::fixture_chain::ChainMachine;
use crate::machine::AxisLimits;
use crate::{fixture, model, setup, setup_align};

/// The distance of `p - origin` from the line through `origin` along
/// unit `line`, `|(p - o) x u|`; with `line` None, from `origin` itself.
fn distance(p: [f64; 3], origin: [f64; 3], line: Option<[f64; 3]>) -> f64 {
    let v = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
    match line {
        None => v[0].hypot(v[1]).hypot(v[2]),
        Some(u) => {
            let c = [v[1] * u[2] - v[2] * u[1], v[2] * u[0] - v[0] * u[2], v[0] * u[1] - v[1] * u[0]];
            c[0].hypot(c[1]).hypot(c[2])
        }
    }
}

/// What the setup's turning bodies sweep (#1107: their span along the
/// line too, so standing steel beside the work is told from steel under
/// it).
#[derive(Clone, Copy, Debug)]
pub(super) struct Swept {
    /// The farthest point from `line` (or, None, from `origin`), mm (0
    /// with nothing stated, infinite for a vertex nobody can place).
    pub r: f64,
    /// The bodies' span along `line` from `origin`, `(p - o) . u` (None
    /// with nothing stated or no line).
    pub span: Option<(f64, f64)>,
}

/// The highest point of the setup's turning bodies above `origin`, in
/// that setup's frame: the work as the table holds it in the setup's pose
/// (0 with nothing stated, infinite for a vertex nobody can place).
pub(super) fn highest(world: &World, declared: Option<&str>, origin: [f64; 3]) -> f64 {
    let mut top: f64 = 0.0;
    for e in turning_bodies(world, declared) {
        for t in setup_align::facets_in(world, &e, declared).unwrap_or_default() {
            for p in [t.a, t.b, t.c] {
                let h = p.z - origin[2];
                top = if h.is_finite() { top.max(h) } else { f64::INFINITY };
            }
        }
    }
    top
}

/// The farthest point of the setup's turning bodies from `line` (or,
/// None, from `origin`), and their span along it.
pub(super) fn swept(world: &World, declared: Option<&str>, origin: [f64; 3], line: Option<[f64; 3]>) -> Swept {
    let bodies = turning_bodies(world, declared);
    let mut out = Swept { r: 0.0, span: None };
    for e in bodies {
        for t in setup_align::facets_in(world, &e, declared).unwrap_or_default() {
            for p in [t.a, t.b, t.c] {
                // A vertex nobody can place sweeps without bound: refused.
                let d = distance([p.x, p.y, p.z], origin, line);
                out.r = if d.is_finite() { out.r.max(d) } else { f64::INFINITY };
                if let Some(u) = line {
                    let a = (p.x - origin[0]) * u[0] + (p.y - origin[1]) * u[1] + (p.z - origin[2]) * u[2];
                    // A non-finite one already made `r` infinite: every check strikes.
                    if a.is_finite() {
                        out.span = Some(out.span.map_or((a, a), |(lo, hi): (f64, f64)| (lo.min(a), hi.max(a))));
                    }
                }
            }
        }
    }
    out
}

/// The work's sweep about the A line, and a point of that line (world).
pub(super) struct ChainSweep {
    pub swept: Swept,
    pub origin: [f64; 3],
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// The bodies that turn with the work: the setup's stock, its parts and
/// the tagged fixtures not declared fixed (the one-line clause's list).
pub(super) fn turning_bodies(world: &World, declared: Option<&str>) -> Vec<Entity> {
    let mut bodies: Vec<Entity> = Vec::new();
    bodies.extend(setup::stock_entity(world, declared));
    bodies.extend(model::model_entities(world).into_iter().filter(|(_, e)| setup_align::is_part(world, e)).map(|(_, e)| e));
    bodies.extend(
        fixture::tagged(world, declared)
            .into_iter()
            .filter(|(_, e)| !fixture::def_of(world, e).is_some_and(|d| d.fixed))
            .map(|(_, e)| e),
    );
    bodies
}

/// The farthest point `p` reaches from the A line over every C turn,
/// and its span along the A line.
fn reach(cm: &ChainMachine, a: [f64; 3], o_c: [f64; 3], p: [f64; 3]) -> (f64, (f64, f64)) {
    let (u, k) = (cm.root_dir, cm.child_dir);
    let w = sub(p, o_c);
    let h = dot(w, k);
    let c = [o_c[0] + h * k[0], o_c[1] + h * k[1], o_c[2] + h * k[2]];
    let rho = norm(sub(w, [h * k[0], h * k[1], h * k[2]]));
    let ca = sub(c, a);
    let t = dot(ca, u);
    let pc = sub(ca, [t * u[0], t * u[1], t * u[2]]);
    let cos = dot(u, k);
    let r = if cos.abs() <= 1e-9 {
        let e = cross(k, u);
        let e = [e[0] / norm(e), e[1] / norm(e), e[2] / norm(e)];
        (dot(pc, pc) + 2.0 * rho * dot(pc, e).abs() + rho * rho).sqrt()
    } else {
        norm(pc) + rho
    };
    let spread = rho * (1.0 - cos * cos).max(0.0).sqrt();
    (r, (t - spread, t + spread))
}

/// The setup's turning bodies swept on the chain about the A line of a
/// setup whose WCS origin is `wcs`.
pub(super) fn swept_chain(world: &World, declared: Option<&str>, wcs: [f64; 3], cm: &ChainMachine) -> ChainSweep {
    let [root, _] = cm.lines(wcs);
    let a = [root.origin.x, root.origin.y, root.origin.z];
    let mut out = Swept { r: 0.0, span: None };
    for e in turning_bodies(world, declared) {
        for t in setup_align::facets_in(world, &e, declared).unwrap_or_default() {
            for v in [t.a, t.b, t.c] {
                let (r, (lo, hi)) = reach(cm, a, wcs, [v.x, v.y, v.z]);
                // A vertex nobody can place sweeps without bound: refused.
                out.r = if r.is_finite() { out.r.max(r) } else { f64::INFINITY };
                if lo.is_finite() && hi.is_finite() {
                    out.span = Some(out.span.map_or((lo, hi), |(l, h): (f64, f64)| (l.min(lo), h.max(hi))));
                }
            }
        }
    }
    ChainSweep { swept: out, origin: a }
}

/// The root rotary's `nose_to_axis` (#804), as the one-line clause reads it.
fn nose_of(a: &AxisLimits) -> Result<f64, Nose> {
    match a.nose_to_axis {
        Some(d) if d.is_finite() => Ok(d),
        Some(_) => Err(Nose::NotFinite(a.name.clone())),
        None => Err(Nose::Unstated(a.name.clone())),
    }
}

/// The root's `nose_to_axis` where the setup's trunnion mount (#5007)
/// stands the A line. The file's figure is read with the line at the
/// file's own `pivot`; a setup pivot higher by `dz` (machine Z, toward
/// the spindle nose) brings the line `dz` closer to the nose. A lower one
/// never loosens the machine's own figure (#821's rule for a stated
/// figure). Err (why): the mount does not resolve, or the setup states a
/// pivot where the file states none, so the line the figure is read from
/// is unknown.
pub(super) fn mounted_nose(world: &World, declared: Option<&str>, a: &AxisLimits) -> Result<Result<f64, Nose>, String> {
    let nose = nose_of(a);
    crate::setup_trunnion::effective(world, declared)?;
    let (Some(pivot), _) = crate::setup_trunnion::stated(world, declared) else { return Ok(nose) };
    let Some(file) = a.pivot else {
        return Err(format!(
            "the setup states the trunnion {0} pivot, but the machine file states no {0}.pivot, so the line its nose_to_axis is read from is unknown",
            a.name
        ));
    };
    let dz = (pivot[2] - file[2]).max(0.0);
    Ok(nose.map(|n| n - dz))
}

/// Fixed steel the radius cannot read (it reaches across the A line),
/// judged along the op's own track: the first strike, as a problem line,
/// or None (no strike, or no track: the caller names it not judged).
pub(super) fn across_strike(
    world: &World,
    (name, op_entity): (&str, &Entity),
    declared: Option<&str>,
    wcs: [f64; 3],
    cm: &ChainMachine,
    (fname, steel): (&str, &Entity),
) -> Option<String> {
    let path = model::toolpath_of(world, op_entity)?.path;
    let chain = crate::fixture::chain_turning_of(world, op_entity, &path, cm, wcs);
    if chain.track.is_empty() {
        return None;
    }
    let work: Vec<FixtureBox> = turning_bodies(world, declared)
        .iter()
        .filter_map(|e| model::entity_world_aabb(world, e))
        .map(|b| FixtureBox { min: b.min, max: b.max })
        .collect();
    let b = model::entity_world_aabb(world, steel)?;
    let fixed = [FixtureBox { min: b.min, max: b.max }];
    let hit = crate::verify::chain_work_hits(&work, &fixed, &chain, MARGIN_MM).into_iter().next()?;
    let deg = |i: usize| hit.joints.get(i).map_or(f64::NAN, |t| t.to_degrees());
    Some(format!(
        "{name}: at move {} the turn to {} {:.3} {} {:.3} deg (physical) swings the work within {MARGIN_MM:.1} mm of \
         standing fixture {fname}",
        hit.at,
        cm.root.name,
        deg(0),
        cm.child.name,
        deg(1)
    ))
}
