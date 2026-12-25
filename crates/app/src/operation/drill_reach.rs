//! Drill reach (issue #84): a drill may go no deeper into material than
//! its usable flute, measured from the STOCK surface at the hole - past
//! the flutes the shank (no narrower than the drill on every catalog
//! drill) feeds into uncut stock, a collision - and its holder must
//! stay clear of the stock along every move. Both laws refuse by name,
//! before the path can reach the post.
//!
//! The tool stack read is the catalog's own: `flute_len` from the tip,
//! then `shank_len` of shank, then the holder (`holder_d` wide,
//! `holder_len` long) - so the holder's face stands `flute_len +
//! shank_len` behind the tip. A tool with no holder modelled
//! (`holder_d` or `holder_len` zero, the turret-held kinds) has nothing
//! for the holder law to sweep (a non-finite or negative holder field
//! is refused by name, never read as "no holder"). The rule is the
//! conservative one: a necked tool (shank narrower than the drill)
//! would let the shank in further, but nothing here proves its wall
//! clearance, so it is held to its flute like the rest. Tap, bore and
//! back-bore cycles run in a hole that is already there: they are held
//! not to the flute but to the shank fitting that hole.
//!
//! Issue #842: with a modelled tool body (#368 mesh, #93 drawn profile)
//! the holder laws read the body's band stack - the one the simulation
//! draws and the other stack laws read (`verify::BodyBands`) - each
//! band's face disc (axial) or swept footprint (cross) against the
//! material over that band's own radius, not the one cylinder enclosing
//! the body. No body, or a stack that does not fit the record, reads the
//! holder cylinder exactly as before.
//!
//! Issue #89: the axial laws read the stock as the setup's earlier
//! operations left it (the re-machining prior grid, read under each
//! disk at its highest covered cell; unknown = raw). The cross holes'
//! laws keep the raw stock: the column grid stands along Z and cannot
//! be read along a radial hole line.
//!
//! Provenance: usable flute length versus hole depth, and holder
//! clearance over the work, are the machine-tool handbooks' drilling
//! practice; the swept-rectangle distance is textbook planar geometry
//! (convex hull, point-to-segment). Our own design notes; no vendor
//! material consulted.

use crate::cl::{Cycle, CycleKind, Toolpath};
use crate::drilling::{CrossHole, CycleChoice, Hole, SPOT_DEPTH};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::tools::Tool;
use crate::units::{self, Unit};
use crate::verify::BodyBands;
use camcraft_tools::holder_profile::HolderBand;

#[path = "drill_station.rs"]
mod station;
#[path = "drill_top.rs"]
mod top;
#[path = "drill_hull.rs"]
mod hull;
#[cfg(test)]
use hull::hull_dist;
use hull::{holder_approach, seg_dist};
#[cfg(test)]
use top::{facet_top, meets_disk};
use top::r_plane_clear;
pub(super) use top::top_over;

const TOL: f64 = 1e-6;

fn finite_or_zero(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

/// The tip-to-holder-face distance and the holder's radius, or `None`
/// when no holder is modelled (`holder_d` or `holder_len` zero). A
/// non-finite or negative holder field is refused by name: reading a
/// NaN as "no holder" would wave the holder law through.
fn holder(tool: &Tool, name: &str) -> Result<Option<(f64, f64)>, GenError> {
    let (hd, hl) = (tool.holder_d, tool.holder_len);
    if !(hd.is_finite() && hl.is_finite() && hd >= 0.0 && hl >= 0.0) {
        return Err(GenError::Invalid(format!(
            "tool {name}'s holder (dia. {hd}, length {hl}) is not a usable size - its clearance cannot be \
             proven; set both to real sizes, or both to 0 for a tool with no holder modelled"
        )));
    }
    Ok((hd > 0.0 && hl > 0.0).then(|| (finite_or_zero(tool.flute_len) + finite_or_zero(tool.shank_len), 0.5 * hd)))
}

/// One band of the tool's stack above the shank: its face `above` the
/// tip, its radius, its length.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    above: f64,
    r: f64,
    len: f64,
}

/// What the holder laws sweep above the shank (#842), and the word a
/// refusal names it by: a modelled body's band stack (`body`, the bands
/// the simulation draws and the other stack laws read - each never
/// smaller than the body over its span), or the one holder cylinder.
/// No holder modelled sweeps nothing. A carried stack that is empty,
/// non-finite or reaches past the record's enclosing holder is not
/// trusted: the cylinder stands in, which can only over-report.
fn stack_bands(tool: &Tool, body: Option<&BodyBands>, name: &str) -> Result<(Vec<Band>, &'static str), GenError> {
    let Some((reach, hr)) = holder(tool, name)? else { return Ok((Vec::new(), "holder")) };
    let cyl = Band { above: reach, r: hr, len: finite_or_zero(tool.holder_len) };
    let wide = hr.max(0.5 * finite_or_zero(tool.shank_d)) + TOL;
    let ok = |b: &HolderBand| {
        [b.above, b.r, b.len].iter().all(|v| v.is_finite() && *v >= 0.0) && b.above >= reach - TOL && b.r <= wide
    };
    match body.map(BodyBands::bands) {
        Some(bs) if !bs.is_empty() && bs.iter().all(ok) => {
            Ok((bs.iter().map(|b| Band { above: b.above, r: b.r, len: b.len }).collect(), "body band"))
        }
        _ => Ok((vec![cyl], "holder")),
    }
}

/// `at` is the hole's mouth, the spot the refusal marks (#677).
/// `unit` spells the depths in the document's unit (#740); the refusal
/// runs on a worker thread with no World to read.
fn too_deep(what: &str, at: Point3, depth: f64, name: &str, flute: f64, fix: &str, unit: Unit) -> GenError {
    GenError::invalid_at(
        format!(
            "{what} is {} {} deep from the stock surface; tool {name}'s flute reaches {} {} - \
             past it the shank feeds into uncut stock (a collision); {fix}",
            units::len(depth, unit, 3),
            unit.suffix(),
            units::len(flute, unit, 3),
            unit.suffix()
        ),
        at,
    )
}

/// The cross holes' reach (spindle frame, mouths already on the raw
/// surface when the stock is wider than the part): the depth the kernel
/// will feed - the floor, plus the through-exit allowance, or the spot
/// dimple - against the flute. `world` names each hole as modelled.
/// `extra` is, per hole, how much further out than the mouth a shank
/// wider than the drill first meets the raw stock (`to_raw_mouths`):
/// the reach is the wider body's, the mouth stays the drill's.
/// `through_run` is the kernel's run past a through hole's far wall
/// (`drilling::through_tip_run`, #4757).
/// `part_grow` is the coarse-model mouth uncertainty when no raw stock
/// shifted the mouths (`st.raw.is_none()`, #1053).
#[allow(clippy::too_many_arguments)]
pub(super) fn cross_reach(
    local: &[CrossHole],
    extra: &[f64],
    part_grow: f64,
    world: &[CrossHole],
    cycle: CycleChoice,
    through_run: f64,
    tool: &Tool,
    name: &str,
    unit: Unit,
) -> Result<(), GenError> {
    let flute = finite_or_zero(tool.flute_len);
    for (i, (h, w)) in local.iter().zip(world).enumerate() {
        let floor = h.floor_d - if h.through { through_run } else { 0.0 };
        let body = extra.get(i).copied().unwrap_or(0.0);
        let depth = body + part_grow + if matches!(cycle, CycleChoice::Spot) { SPOT_DEPTH.min(-h.floor_d) } else { -floor };
        if depth.is_nan() || depth > flute + TOL {
            let o = w.origin;
            return Err(too_deep(
                &format!(
                    "cross hole {i} at ({}, {}, {})",
                    units::len(o.x, unit, 3),
                    units::len(o.y, unit, 3),
                    units::len(o.z, unit, 3)
                ),
                o,
                depth,
                name,
                flute,
                "drill it with a longer drill, or turn the bar to size first",
                unit,
            ));
        }
    }
    Ok(())
}

/// The axial (Z) holes' reach and holder, read off the cycle records the
/// kernel emitted: from the material top over the drill's (or a wider
/// shank's) disk down to the cycle's bottom against the flute, and the
/// holder's face - `flute_len + shank_len` above the bottom - against
/// the material top over the holder's disk. A tap, bore or back-bore
/// cycle runs in an existing hole (`holes`, the list the kernel cut):
/// past its flute only the shank must fit that hole's diameter.
///
/// `prior` (issue #89) is the grid the setup's earlier operations left
/// standing: over each disk the stock and the hole's mouth stand no
/// higher than its highest covered cell ([`prior_surface`]); `None`,
/// or a disk it cannot read, is the raw stock; a lathe's axial hole
/// reads it revolved about the axis ([`super::drill_prior::PriorRead`]).
/// `body` is the tool's modelled band stack (#842, `Cutter::body`), the
/// holder face law's reading where it is given.
#[allow(clippy::too_many_arguments)] // the law's inputs + the document's unit lens (#740)
pub(super) fn axial_reach(
    t: &Toolpath,
    holes: &[Hole],
    part: &[Triangle],
    stock: Option<&[Triangle]>,
    prior: Option<super::drill_prior::PriorRead<'_>>,
    (tool, body): (&Tool, Option<&BodyBands>),
    name: &str,
    unit: Unit,
) -> Result<Vec<f64>, GenError> {
    // No stock: the part alone is the material - every law below reads
    // the part too (#91 review). A stock source comes here as stock with
    // no part (#7436), so the prior reads it.
    let stock = stock.unwrap_or(&[]);
    let flute = finite_or_zero(tool.flute_len);
    let (bands, what) = stack_bands(tool, body, name)?;
    let body = 0.5 * finite_or_zero(tool.diameter).max(finite_or_zero(tool.shank_d));
    let mut r_tops = Vec::with_capacity(t.cycles.len());
    for c in &t.cycles {
        let Cycle { xy, r_z, bottom_z, .. } = *c;
        let q = Point2::new(xy.x, xy.y);
        let prior_at = |r: f64| prior.and_then(|p| p.surface(q, r));
        let pb = prior_at(body);
        r_tops.push(r_plane_clear(part, stock, c, body, pb)?);
        let entry = top::cut_by(Some(c.entry_z), pb).unwrap_or(c.entry_z);
        let top = top_over(part, stock, xy.x, xy.y, body, pb).unwrap_or(entry).max(entry.min(r_z));
        let depth = top - bottom_z;
        if matches!(c.kind, CycleKind::Tap | CycleKind::FloatingTap | CycleKind::Bore | CycleKind::BackBore | CycleKind::Ream | CycleKind::FineBore) {
            shank_fits(c, holes, top, depth, flute, tool, name, unit)?;
        } else if depth.is_nan() || depth > flute + TOL {
            return Err(too_deep(
                &format!("hole at ({}, {})", units::len(xy.x, unit, 3), units::len(xy.y, unit, 3)),
                Point3::new(xy.x, xy.y, top),
                depth,
                name,
                flute,
                "drill it with a longer drill, or in stages from both sides",
                unit,
            ));
        }
        // #842: each band's face disc against the material over that
        // band's own radius - a wide flange high on the body is judged
        // where it stands, not at the shank's top.
        for &Band { above: reach, r: hr, .. } in &bands {
            let face = bottom_z + reach;
            if let Some(ht) = top_over(part, stock, xy.x, xy.y, hr, prior_at(hr)).filter(|&z| face < z - TOL) {
                return Err(GenError::invalid_at(
                    format!(
                        "tool {name}'s {what} (dia. {}, {} {} above the tip) sinks to Z {} at the \
                         hole at ({}, {}), below the material top {} around it - the holder feeds into \
                         the stock (a collision); use a longer tool or a slimmer holder",
                        units::len(2.0 * hr, unit, 3),
                        units::len(reach, unit, 3),
                        unit.suffix(),
                        units::len(face, unit, 3),
                        units::len(xy.x, unit, 3),
                        units::len(xy.y, unit, 3),
                        units::len(ht, unit, 3)
                    ),
                    Point3::new(xy.x, xy.y, top),
                ));
            }
        }
    }
    Ok(r_tops)
}

/// A tap, bore or back-bore cycle `c`, `depth` deep: within the flute
/// only the cutting end is in the hole; past it the shank (the only
/// body between flutes and holder) must fit the hole's diameter, or it
/// is refused by name.
#[allow(clippy::too_many_arguments)] // the law's inputs + the document's unit lens (#740)
fn shank_fits(
    c: &Cycle,
    holes: &[Hole],
    top: f64,
    depth: f64,
    flute: f64,
    tool: &Tool,
    name: &str,
    unit: Unit,
) -> Result<(), GenError> {
    if depth.is_finite() && depth <= flute + TOL {
        return Ok(());
    }
    let at = |h: &&Hole| (h.xy.x - c.xy.x).abs() <= TOL && (h.xy.y - c.xy.y).abs() <= TOL;
    let hole_d = holes.iter().find(at).map(|h| 2.0 * h.radius);
    let shank_d = tool.shank_d;
    match hole_d {
        Some(hd) if depth.is_finite() && shank_d.is_finite() && shank_d <= hd + TOL => Ok(()),
        _ => Err(GenError::invalid_at(
            format!(
                "{:?} cycle at ({}, {}) is {} {} deep from the stock surface, past tool {name}'s \
                 {} {} flute, and its shank dia. {} does not fit the dia. {} hole - the shank \
                 feeds into the wall (a collision); use a tool with a longer flute or a slimmer shank",
                c.kind,
                units::len(c.xy.x, unit, 3),
                units::len(c.xy.y, unit, 3),
                units::len(depth, unit, 3),
                unit.suffix(),
                units::len(flute, unit, 3),
                unit.suffix(),
                units::len(shank_d, unit, 3),
                hole_d.map_or_else(|| "(unknown)".to_string(), |d| units::len(d, unit, 3))
            ),
            Point3::new(c.xy.x, c.xy.y, top),
        )),
    }
}

/// The widest material radius about the spindle origin `o` within the
/// Z band `z0..=z1`: each facet clipped to the band, read at the
/// clipped polygon's corners (the radius is convex, so no point inside
/// a facet stands further out than its corners). `None` when nothing
/// is there.
fn band_r(facets: &[Triangle], o: (f64, f64), z0: f64, z1: f64) -> Option<f64> {
    let rad = |x: f64, y: f64| (x - o.0).hypot(y - o.1);
    let mut best: Option<f64> = None;
    for t in facets {
        let v = [t.a, t.b, t.c];
        if v.iter().any(|p| !p.is_finite()) {
            continue;
        }
        for i in 0..3 {
            let (p, q) = (v[i], v[(i + 1) % 3]);
            let mut take = |r: f64| best = Some(best.map_or(r, |b| b.max(r)));
            if p.z >= z0 && p.z <= z1 {
                take(rad(p.x, p.y));
            }
            for zp in [z0, z1] {
                if (p.z - zp) * (q.z - zp) < 0.0 {
                    let s = (zp - p.z) / (q.z - p.z);
                    take(rad(p.x + s * (q.x - p.x), p.y + s * (q.y - p.y)));
                }
            }
        }
    }
    best
}

/// Every move of the cross-drill chain (spindle frame) proven to keep
/// the holder clear of the material: the holder is a cylinder of
/// radius `hr` whose face stands `reach` behind the tip along the
/// move's tool axis. Per move, the Z band the holder occupies (both
/// ends of the move, both ends of the holder, its radius across the
/// axis) is measured against the widest part or stock (world facets,
/// spindle origin `origin`) within that band - so a holder riding
/// above the end face meets nothing, and a flange far away in Z does
/// not refuse a hole in a slim section. The XY rectangle the holder's
/// footprint sweeps must stay outside that radius. Anything else is
/// refused by name - the swing is not raised to make room (a holder
/// that wide wants a clearance the user sets, not one the kernel
/// invents). Issue #119: that corner-radius reading is kept for the
/// swings round the bar; a move on one station (along its hole line,
/// across it, or in Z) reads the material in the tube its holder sweeps
/// (`station`), so a box is met at its face, not its corner circle.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn cross_holder(
    t: &Toolpath,
    part: &[Triangle],
    stock: Option<&[Triangle]>,
    origin: (f64, f64),
    tool: &Tool,
    body: Option<&BodyBands>,
    name: &str,
    unit: Unit,
) -> Result<(), GenError> {
    cross_holder_excess(t, part, stock, origin, tool, body, name, unit, 0.0)
}

/// [`cross_holder`] on a model `excess` coarser than promised (#1053):
/// grows station slabs, Z bands and measured radii by `band_growth(excess)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn cross_holder_excess(
    t: &Toolpath,
    part: &[Triangle],
    stock: Option<&[Triangle]>,
    origin: (f64, f64),
    tool: &Tool,
    body: Option<&BodyBands>,
    name: &str,
    unit: Unit,
    excess: f64,
) -> Result<(), GenError> {
    // #842: a body's bands each swept at their own face and radius (the
    // stack the other laws read); no body, the one holder cylinder.
    let (bands, what) = stack_bands(tool, body, name)?;
    if bands.is_empty() {
        return Ok(());
    }
    let grow = super::fidelity_law::band_growth(excess);
    let mat = station::material(part, stock, origin, excess);
    let cx = Swept { part, stock, origin, mat: &mat, grow, name, what, unit };
    for (i, m) in t.moves.iter().enumerate() {
        for b in &bands {
            band_clear(&cx, i, m, *b)?;
        }
    }
    Ok(())
}

/// What one cross-drill band is swept against, and how it is named.
struct Swept<'a> {
    part: &'a [Triangle],
    stock: Option<&'a [Triangle]>,
    origin: (f64, f64),
    mat: &'a station::Material,
    grow: f64,
    name: &'a str,
    what: &'a str,
    unit: Unit,
}

/// [`cross_holder`]'s law for move `i` and one band `b` of the stack.
fn band_clear(cx: &Swept<'_>, i: usize, m: &crate::cl::Move, b: Band) -> Result<(), GenError> {
    let Band { above: reach, r: hr, len: hl } = b;
    let (name, what, unit) = (cx.name, cx.what, cx.unit);
    let axis = m.axis.unwrap_or([0.0, 0.0, 1.0]);
    let az = axis[2].clamp(-1.0, 1.0);
    let across = hr * (1.0 - az * az).max(0.0).sqrt();
    let zs = [m.from.z, m.to.z].into_iter().flat_map(|z| [z + reach * az, z + (reach + hl) * az]);
    let (lo, hi) = zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)));
    let (z0, z1) = (lo - across, hi + across);
    if !(z0.is_finite() && z1.is_finite()) {
        return Err(GenError::Invalid(format!(
            "cross-drill move {i}: tool {name}'s {what} position is not finite - its clearance cannot be proven"
        )));
    }
    if let Some((tube, face)) = station::on_station(m.from, m.to, axis, reach, hr) {
        let Some(need) = station::reach_in(cx.mat, tube) else { return Ok(()) };
        if face.is_nan() || need.is_nan() || face < need - TOL {
            let (zl, zh) = (tube.line.z - tube.hz, tube.line.z + tube.hz);
            return Err(GenError::Invalid(format!(
                "cross-drill move {i}: tool {name}'s {what} (dia. {}, {} {} behind the tip) stands \
                 {} {} out along its hole's line, inside material {} {} out on that line at Z \
                 {} to {} - the holder feeds into the stock or part (a collision); use a tool with a \
                 longer reach, or turn or face the material back first",
                units::len(2.0 * hr, unit, 3),
                units::len(reach, unit, 3),
                unit.suffix(),
                units::len(face, unit, 3),
                unit.suffix(),
                units::len(need, unit, 3),
                unit.suffix(),
                units::len(zl, unit, 3),
                units::len(zh, unit, 3)
            )));
        }
        return Ok(());
    }
    let facets = [Some(cx.part), cx.stock].into_iter().flatten();
    let Some(wide) = facets.filter_map(|f| band_r(f, cx.origin, z0 - cx.grow, z1 + cx.grow)).reduce(f64::max) else { return Ok(()) };
    let wide = wide + cx.grow;
    let got = holder_approach(m.from, m.to, axis, reach, hl, hr);
    if got.is_nan() || got < wide - TOL {
        return Err(GenError::Invalid(format!(
            "cross-drill move {i}: tool {name}'s {what} (dia. {}, {} {} behind the tip) passes \
             {} {} from the spindle, inside the stock's radius {} at Z {} to {} - \
             the holder sweeps the stock (a collision); use a longer tool, raise the clearance above the \
             end face, or turn the bar to size first",
            units::len(2.0 * hr, unit, 3),
            units::len(reach, unit, 3),
            unit.suffix(),
            units::len(got, unit, 3),
            unit.suffix(),
            units::len(wide, unit, 3),
            units::len(z0, unit, 3),
            units::len(z1, unit, 3)
        )));
    }
    Ok(())
}

#[cfg(test)]
#[path = "drill_reach_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "drill_reach_body_tests.rs"]
mod body_tests;
