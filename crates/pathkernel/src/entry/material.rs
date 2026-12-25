//! The entries into material, used only when the user chose one: the exact
//! helix (#4895 a1) that ends tangent to the first cut at its start, with
//! its flat circle as the lead; a ramp along the first cut; and a plunge
//! (only when asked and the tool can plunge). The helix descends at exactly
//! the typed angle, the ramp at no more than it. The helix circle and the
//! ramp stay in the legal room of the tool centre.
//! Provenance: helical and ramp entries as in public machining handbooks
//! (Machinery's Handbook, milling entry practice); the limit of the old
//! planners (`contour_link.rs` `MAX_RAMP_LAPS`) kept as a cap.

use super::helix_exact::{ExactHelix, HELIX_CORE, HELIX_NO_ROOM};
use super::proof::{Area, Entry, Lead, Proof};
use super::room::{Ctx, ROOM_TOL, disc, geo, path_of};
use super::EntryKind;
use crate::frame::{PlanePoint, Positive};
use crate::verdict::Stage;
use crate::{KERNEL_TOL, Point2, Region};

/// The most passes of one ramp along the first cut (two for each of the
/// old planners' 64 laps).
const MAX_RAMP_PASSES: f64 = 128.0;
/// The most points of one descent.
const MAX_DESCENT_POINTS: usize = 1 << 18;

/// The height of the descent: from the descent start down to the cut.
fn height(ctx: &Ctx<'_>) -> f64 {
    ctx.stage.heights().start() - ctx.depth()
}

/// The exact helix entry (#4895 a1). When the user asked for the helix, a
/// helix that does not fit is refused by name ([`HELIX_NO_ROOM`],
/// [`HELIX_CORE`]): the radius is never made smaller, and no ramp or plunge
/// is flown in its place. When the helix is only a fallback of another
/// asked kind, its reason is kept in [`Ctx::rejected`] and the stage tries
/// on.
pub(super) fn helix(ctx: &mut Ctx<'_>) -> Result<Option<Entry>, crate::Refusal> {
    match exact_helix(ctx)? {
        Ok(e) => Ok(Some(e)),
        Err(why) if ctx.choice.asked() == EntryKind::Helix => Err(why),
        Err(why) => {
            ctx.checked::<Entry>(EntryKind::Helix, Err(why));
            Ok(None)
        }
    }
}

/// The helix of the typed radius (default half the tool radius) at the typed
/// angle, tangent to the first cut at its start: the outer `Err` is a fault
/// of the geometry, the inner `Err` the named reason why the helix does not
/// fit. Each hand is tried, counter-clockwise first.
fn exact_helix(ctx: &mut Ctx<'_>) -> Result<Result<Entry, crate::Refusal>, crate::Refusal> {
    let m = ctx.choice.material();
    let (s, u, tol) = (ctx.start.at(), ctx.dir, ctx.stage.chord_tol());
    let radius = m.helix_radius().unwrap_or(0.5 * ctx.r());
    // The flat bottom of the tool reaches the tool radius less its corner
    // radius: a wider helix leaves a core on the floor (#4895 a1 review).
    let crate::frame::ToolShape::Disc(d) = ctx.tool();
    let reach = ctx.r() - d.corner_radius();
    if radius > reach + KERNEL_TOL {
        return Ok(Err(crate::Refusal::new(Stage::Entry, HELIX_CORE)
            .at(s)
            .fix("type a helix diameter of at most twice the flat bottom of the tool (the tool radius less its corner radius)")));
    }
    let mut why = crate::Refusal::new(Stage::Entry, HELIX_NO_ROOM)
        .at(s)
        .fix("type a smaller helix diameter, pick an entry with room for the helix disc, or pre-drill a hole");
    for ccw in [true, false] {
        let n = if ccw { Point2::new(-u.y, u.x) } else { Point2::new(u.y, -u.x) };
        let c = Point2::new(s.x + radius * n.x, s.y + radius * n.y);
        if !ctx.circle_clears(c, radius, tol)? {
            continue;
        }
        let end_angle = (s.y - c.y).atan2(s.x - c.x);
        let h = match ExactHelix::new(c, radius, m.angle(), end_angle, ctx.stage.heights().start(), ctx.depth(), ccw) {
            Ok(h) => h,
            Err(r) => return Ok(Err(r.at(c))),
        };
        let (mut descent, mut flat) = match h.sampled(tol) {
            Ok(v) => v,
            Err(r) => return Ok(Err(r.at(c))),
        };
        // The exact end is the cut start: no rounding of the trigonometry.
        for q in descent.last_mut().into_iter().chain(flat.first_mut()) {
            *q = ctx.start;
        }
        if let Some(q) = flat.last_mut() {
            *q = ctx.start;
        }
        let proof = Proof::IntoMaterial { area: disc(c, radius + ROOM_TOL)?, angle_or_pitch: Positive::new(Stage::Entry, m.angle())? };
        let approach = vec![PlanePoint::new(h.start_point(), h.start_depth().max(ctx.depth()))?];
        let made = Lead::new(flat, &ctx.legal_area)
            .and_then(|lead| Entry::led(EntryKind::Helix, approach, descent, Some(lead), proof, ctx.choice, ctx.tool()))
            .and_then(|e| e.with_arcs(h.arcs().to_vec()))
            .and_then(|e| ctx.feeds_in_level(e));
        match made {
            Ok(e) => return Ok(Ok(e)),
            Err(r) => why = r,
        }
    }
    Ok(Err(why))
}

/// The ramp entry along the first cut, if one fits.
pub(super) fn ramp(ctx: &mut Ctx<'_>) -> Result<Option<Entry>, crate::Refusal> {
    let path = path_of(ctx.cut);
    let len: f64 = path.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
    let deg = ctx.choice.material().angle();
    let drop = len * deg.to_radians().tan();
    if !(drop.is_finite() && drop > KERNEL_TOL) || !ctx.clears(&path, 0.0)? {
        return Ok(None);
    }
    let closed = ctx.cut.curve().closed();
    let mut passes = (height(ctx) / drop).ceil().max(1.0);
    if !closed && passes % 2.0 == 1.0 {
        passes += 1.0;
    }
    if passes > MAX_RAMP_PASSES || path.len().saturating_mul(passes as usize) > MAX_DESCENT_POINTS {
        return Ok(None);
    }
    let (top, total) = (ctx.stage.heights().start(), passes * len);
    let mut walked = 0.0;
    let mut prev = path.first().copied().unwrap_or(ctx.start.at());
    let mut descent = Vec::new();
    // `passes` is a whole number in [1, MAX_RAMP_PASSES]: the cast is exact.
    for i in 0..passes as usize {
        let leg: Vec<Point2> = if closed || i % 2 == 0 { path.clone() } else { path.iter().rev().copied().collect() };
        for q in leg.into_iter().skip(1) {
            walked += (q.x - prev.x).hypot(q.y - prev.y);
            descent.push(PlanePoint::new(q, top - height(ctx) * (walked / total).min(1.0))?);
            prev = q;
        }
    }
    if let Some(last) = descent.last_mut() {
        *last = ctx.start;
    }
    let area = Area::new(geo(Region::sweep(&[path], ROOM_TOL))?)?;
    let proof = Proof::IntoMaterial { area, angle_or_pitch: Positive::new(Stage::Entry, deg)? };
    let made = Entry::new(EntryKind::Ramp, vec![ctx.above(ctx.start.at())?], descent, proof, ctx.choice, ctx.tool())
        .and_then(|e| ctx.feeds_in_level(e));
    Ok(ctx.checked(EntryKind::Ramp, made))
}

/// The plunge at the cut start: only when the user asked for it and the
/// tool can plunge.
pub(super) fn plunge(ctx: &mut Ctx<'_>) -> Result<Option<Entry>, crate::Refusal> {
    if ctx.choice.asked() != EntryKind::Plunge || !ctx.tool().can_plunge() {
        return Ok(None);
    }
    let s = ctx.start.at();
    if !ctx.clears(&[s], 0.0)? {
        return Ok(None);
    }
    let proof = Proof::IntoMaterial { area: disc(s, ROOM_TOL)?, angle_or_pitch: Positive::new(Stage::Entry, 90.0)? };
    let made = Entry::new(EntryKind::Plunge, vec![ctx.above(s)?], vec![ctx.start], proof, ctx.choice, ctx.tool())
        .and_then(|e| ctx.feeds_in_level(e));
    Ok(ctx.checked(EntryKind::Plunge, made))
}
