//! The radial stock to leave of the rotary ball kinds (#7409): Rotary
//! Flow, Rotary Guided and Rotary Parallel leave `s` mm of material on
//! the part, measured along the surface normal.
//!
//! A ball of radius `r` whose centre stands on the part offset by `s`
//! is a ball of radius `r + s` on the part itself: the offset surface
//! of a ball's envelope is the envelope of the grown ball. So each kind
//! plans, guards and proves its whole program with the grown ball -
//! the centre drop, the pass, pair, spiral and ramp builders, the end
//! stops and the swept-ball guards all read `r + s` and so keep the
//! ball `s` off the part. Only the emitted point changes: the stream
//! states the TIP of the real ball (`retip`), `r` under the centre
//! along the pose, so each point is moved `s` back along its own pose
//! ([`lay_down`]). The centres, the poses and every proof stay as
//! planned. An arc keeps its shape only where both ends move together;
//! any other arc is refused by name, never bent.
//!
//! `s = 0` calls the kind unchanged: the program is the same bit for
//! bit. A negative or non-finite `s` is refused.
//!
//! "Do not touch" (#7407) rides the same plan: the `_avoiding` entries
//! trim the grown-ball program, read by [`grown_keepout`], before the
//! tips are laid down.
//!
//! Provenance: the offset-surface / grown-ball equivalence of a ball
//! end mill from public CAM literature (tool-centre offset surfaces,
//! e.g. Choi & Jerard, "Sculptured Surface Machining"); our own
//! composition. No vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::finishing3d::{scallop_stepover, Finish3DParams};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::tools::Tool;
use crate::verify::AvoidSpec;

use super::axis::Axis;
use super::radial::RadialHeights;
use super::retip::{along, UP};
use super::rotary_flow_checks::validate_numbers_as;
use super::tilt::AxisControl;
use super::{RotaryFlowParams, RotaryGuidedParams};

/// The refusal of an unusable allowance, in the words of `kind`.
pub fn check_leave(kind: &str, s: f64) -> Result<(), GenError> {
    if s.is_finite() && s >= 0.0 && (2.0 * s).is_finite() {
        return Ok(());
    }
    if s.is_finite() && s > 0.0 {
        // #7409 review: a value no grown ball can carry (its diameter
        // overflows) is named here, not by a later read of the tool.
        return Err(GenError::Invalid(format!(
            "{kind}: the stock to leave {s:e} mm is too large - the ball grown by it has no finite size"
        )));
    }
    Err(GenError::Invalid(format!(
        "{kind}: the stock to leave must be 0 or more mm, not {s} - a negative allowance would \
         plan the ball inside the part"
    )))
}

/// The note that states the allowance on the program.
#[must_use]
pub fn leave_note(kind: &str, s: f64) -> String {
    format!(
        "{kind}: {s:.3} mm stock to leave - the ball centre stands {s:.3} mm further off the part \
         along its normal, and the guards prove each move against the part grown by {s:.3} mm"
    )
}

/// The real ball grown by `s`: the tool the planner and the guards read.
/// The whole stack grows with it (#7985): the flute stands `s` longer
/// over the tip that stands `s` lower, so its top stays where the real
/// one is, and the shank and holder are `s` wider (each when stated). The lead column
/// (`rotary_lead::Body`) is their one reader in these kernels; the kernels
/// state `s` to it (`Body::leaving`), so it reads each flat foot `s` lower
/// as the grown solid's stands: the grown radii alone leave a face less
/// than `s` under a wide band's foot unread (#8018's second review).
pub(super) fn grown(tool: &Tool, s: f64) -> Tool {
    let mut t = tool.clone();
    t.diameter += 2.0 * s;
    for (v, by) in [(&mut t.flute_len, s), (&mut t.shank_d, 2.0 * s), (&mut t.holder_d, 2.0 * s)] {
        if *v > 0.0 {
            *v += by;
        }
    }
    // No rotary kernel reads the corner radius today (an equivalent
    // mutant); it grows with the radius so the grown tool stays a true
    // ball for any reader that later tells a ball by it.
    t.corner_r += s;
    t
}

/// `avoid` as the grown tool reads it (#7407 with #7409). The spec's
/// clearance already carries the allowance (the app's `spec_of`), and
/// the kernel builds its keep-out from the grown ball `r + s` on the
/// very centres the real ball will stand on. Each keep-out distance is
/// a tool radius plus the clearance, so the grown tool - ball, flute
/// top and shank each `s` larger - at the clearance less `s` keeps
/// exactly what the real tool keeps at the stated one: `s` is counted
/// once. A clearance under `s` (no caller of ours) stops at 0, which
/// only keeps the tool further off.
pub(super) fn grown_keepout(avoid: &AvoidSpec, s: f64) -> AvoidSpec {
    let mut a = avoid.clone();
    a.clearance = (avoid.clearance - s).max(0.0);
    a.cutter.flute_len += s;
    a.cutter.shank_radius += s;
    a
}

/// A refusal of the grown-ball plan, with the allowance named, so a
/// radius in its words is not read as the tool's own.
pub(super) fn named(kind: &str, s: f64, e: GenError) -> GenError {
    let tail = format!(" ({kind} planned the ball grown by the {s:.3} mm stock to leave)");
    match e {
        GenError::Invalid(m) => GenError::Invalid(m + &tail),
        GenError::At { msg, at } => GenError::At { msg: msg + &tail, at },
        GenError::Ghosted { msg, at, ghost } => GenError::Ghosted { msg: msg + &tail, at, ghost },
        other => other,
    }
}

/// Moves each emitted tip of a grown-ball program `s` along its own
/// pose: the tip of the real ball on the planned centre. A move whose
/// start is not the previous end, and an arc whose ends would move
/// apart, are refused - the program is never bent silently.
pub fn lay_down(kind: &str, path: &mut Toolpath, s: f64) -> Result<(), GenError> {
    let mut prev: Option<(Point3, Point3)> = None;
    for (i, m) in path.moves.iter_mut().enumerate() {
        let to = along(m.to, m.axis.unwrap_or(UP), s);
        let from = match prev {
            Some((old, new)) if old == m.from => new,
            Some(_) => {
                return Err(GenError::Invalid(format!(
                    "{kind}: move {i} does not start where move {} ends - the stock to leave \
                     cannot move its tips; set the stock to leave to 0",
                    i - 1
                )))
            }
            None => along(m.from, m.axis.unwrap_or(UP), s),
        };
        if let Some(arc) = m.arc.as_mut() {
            let (df, dt) = (from - m.from, to - m.to);
            let e = df - dt;
            if e.dot(e) > 1e-18 {
                return Err(GenError::Invalid(format!(
                    "{kind}: move {i} is an arc whose pose turns - the stock to leave would bend \
                     it; set the stock to leave to 0"
                )));
            }
            let w = arc.plane.words(Point3::new(dt.x, dt.y, dt.z));
            arc.center = Point2::new(arc.center.x + w.x, arc.center.y + w.y);
        }
        prev = Some((m.to, to));
        m.from = from;
        m.to = to;
    }
    Ok(())
}

/// Plans with the grown ball, lays the tips down and states the note.
pub(super) fn with_leave(kind: &str, s: f64, run: impl FnOnce() -> Result<Toolpath, GenError>) -> Result<Toolpath, GenError> {
    let mut path = run().map_err(|e| named(kind, s, e))?;
    lay_down(kind, &mut path, s)?;
    path.notes.push(leave_note(kind, s));
    Ok(path)
}

/// [`super::rotary_flow`] leaving `s` mm on the part (#7409).
pub fn rotary_flow_leave(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    s: f64,
) -> Result<Toolpath, GenError> {
    const KIND: &str = "Rotary Flow";
    check_leave(KIND, s)?;
    if s == 0.0 {
        return super::rotary_flow(chains, facets, ax, p, c);
    }
    // The real ball's own refusals (the scallop ceiling reads its
    // diameter) and its scallop law: the cusp is the real ball's.
    let r = validate_numbers_as(KIND, p)?;
    let tool = grown(p.tool, s);
    let q = RotaryFlowParams {
        tool: &tool,
        stepover: Some(p.stepover.unwrap_or_else(|| scallop_stepover(r, p.tolerance))),
        ..*p
    };
    // The leads read the grown tool's flat feet `s` lower (#8018).
    let none = || GenError::Empty("Rotary Flow planned no moves - no band survived the picks".into());
    with_leave(KIND, s, || super::rotary_flow::flow_core(chains, facets, None, ax, &q, c, None, (None, s))?.ok_or_else(none))
}

/// [`super::rotary_guided`] leaving `s` mm on the part (#7409).
pub fn rotary_guided_leave(
    guides: &[Vec<Point3>],
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryGuidedParams<'_>,
    c: &AxisControl,
    s: f64,
) -> Result<Toolpath, GenError> {
    rotary_guided_leave_avoiding(guides, (facets, ax), p, (c, None), s)
}

/// [`rotary_guided_leave`] kept clear of the "Do not touch" items
/// `avoid` (#7407): the real tool keeps the spec's clearance.
pub fn rotary_guided_leave_avoiding(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    (c, avoid): (&AxisControl, Option<&AvoidSpec>),
    s: f64,
) -> Result<Toolpath, GenError> {
    const KIND: &str = "Rotary Guided";
    check_leave(KIND, s)?;
    if s == 0.0 {
        return super::rotary_guided_avoiding(guides, (facets, ax), p, (c, avoid));
    }
    let r = validate_numbers_as(KIND, &p.flow())?;
    let tool = grown(p.tool, s);
    let q = RotaryGuidedParams {
        tool: &tool,
        stepover: Some(p.stepover.unwrap_or_else(|| scallop_stepover(r, p.tolerance))),
        ..*p
    };
    let keep = avoid.map(|a| grown_keepout(a, s));
    with_leave(KIND, s, || super::rotary_avoid::guided_avoiding(guides, (facets, ax), &q, (c, keep.as_ref()), s))
}

/// Rotary Parallel's params for the ball grown by `s` (above 0).
pub(super) fn grown_finish(p: &Finish3DParams, s: f64) -> Result<Finish3DParams, GenError> {
    // #7409 review: the pass spacing is the REAL ball's. A stated
    // stepover at or past its diameter (or a tolerance at or past half
    // its radius) leaves uncut ground under it, however wide the grown
    // ball is - refused before growth, as at 0.
    crate::finishing3d::scallop_ceiling(p)?;
    // The raster's own spacing law is `√(8·r·tol)` scaled by the
    // slope, read off `tool_diameter`: with no stated stepover the
    // budget shrinks by `r / (r + s)`, so the grown ball spaces its
    // passes as the real ball does (the cusp is the real ball's). A
    // tighter budget only plans finer.
    let r = p.tool_diameter * 0.5;
    let tolerance = match p.stepover {
        None if r > 0.0 => p.tolerance * r / (r + s),
        _ => p.tolerance,
    };
    Ok(Finish3DParams { tool_diameter: p.tool_diameter + 2.0 * s, tolerance, ..*p })
}

/// [`super::rotary_parallel_over_stated`] leaving `s` mm on the part
/// (#7409).
#[allow(clippy::too_many_arguments)]
pub fn rotary_parallel_leave(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    picked: Option<&[Triangle]>,
    ax: Axis,
    p: &Finish3DParams,
    c: &AxisControl,
    radial: RadialHeights,
    s: f64,
) -> Result<Toolpath, GenError> {
    rotary_parallel_leave_avoiding(facets, stock, picked, ax, p, c, radial, (s, None))
}

/// [`rotary_parallel_leave`] kept clear of the "Do not touch" items
/// `avoid` (#7407): the real tool keeps the spec's clearance.
#[allow(clippy::too_many_arguments)]
pub fn rotary_parallel_leave_avoiding(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    picked: Option<&[Triangle]>,
    ax: Axis,
    p: &Finish3DParams,
    c: &AxisControl,
    radial: RadialHeights,
    (s, avoid): (f64, Option<&AvoidSpec>),
) -> Result<Toolpath, GenError> {
    const KIND: &str = "Rotary Parallel";
    check_leave(KIND, s)?;
    if s == 0.0 {
        return super::rotary_parallel_over_stated_avoiding(facets, stock, picked, ax, p, c, radial, avoid);
    }
    let q = grown_finish(p, s)?;
    // The stated band, read as at 0 (its own refusals by name).
    let band = super::radial_band::band_window(&radial, KIND)?;
    let r = p.tool_diameter * 0.5;
    // The band trim reads the grown tip, `s` under the real one: the
    // band it is handed stands `s` lower, so the real tips keep to the
    // stated band. The emitted cut is then judged against that band.
    let lower = |v: f64| (v - s).max(0.0);
    let trimmed = RadialHeights { top: radial.top.map(lower), bottom: radial.bottom.map(lower), ..radial };
    let keep = avoid.map(|a| grown_keepout(a, s));
    let path = with_leave(KIND, s, || {
        super::rotary_parallel_over_stated_avoiding(facets, stock, picked, ax, &q, c, trimmed, keep.as_ref())
    })?;
    match band {
        Some(b) => held_in_band(KIND, &path, (&ax, r, p.tolerance), b).map(|()| path),
        None => Ok(path),
    }
}

/// The emitted cut against the stated radial band (#7409 review): each
/// cut tip, read as the band trim reads it - its ball centre's radius
/// about the axis less the REAL ball radius `r` - stands inside the
/// band within the trim's chord budget (a quarter of the tolerance), or
/// the program is refused by name, never posted past it. The cut is
/// every Feed with no Rapid beside it: the relink's lifts lead to a
/// Rapid and its ramped infeeds come from one (`rotary_links`).
fn held_in_band(kind: &str, path: &Toolpath, (ax, r, tol): (&Axis, f64, f64), (lo, hi): (f64, f64)) -> Result<(), GenError> {
    let l = ax.dir.dot(ax.dir).sqrt();
    let d = Point3::new(ax.dir.x / l, ax.dir.y / l, ax.dir.z / l);
    let rho = |p: Point3| {
        let v = p - ax.origin;
        let a = v.dot(d);
        let w = Point3::new(v.x - d.x * a, v.y - d.y * a, v.z - d.z * a);
        w.dot(w).sqrt()
    };
    let slack = 0.25 * tol;
    let ms = &path.moves;
    let rapid = |i: Option<usize>| i.and_then(|i| ms.get(i)).is_some_and(|m| m.kind == MoveKind::Rapid);
    let cut = |(i, m): &(usize, &crate::cl::Move)| m.kind == MoveKind::Feed && !rapid(i.checked_sub(1)) && !rapid(Some(i + 1));
    for (i, m) in ms.iter().enumerate().filter(cut) {
        for tip in [m.from, m.to] {
            let at = rho(along(tip, m.axis.unwrap_or(UP), r)) - r;
            if !(at >= lo - slack && at <= hi + slack) {
                return Err(GenError::Invalid(format!(
                    "{kind}: move {i} cuts at a radius of {at:.3} mm, outside the stated band {lo:.3}..{hi:.3} mm \
                     with the stock to leave - widen the band or lower the stock to leave"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::Move;

    /// A cut along x at tip radius `t` about the x axis (pose +z, so the
    /// centre stands at `t + 3`), between two plunges.
    fn cut_at(t: f64) -> Toolpath {
        let m = |k: MoveKind, a: Point3, b: Point3| {
            let mut m = Move::new(k, a, b, Some(500.0));
            m.axis = Some(UP);
            m
        };
        let (a, b, c) = (Point3::new(0.0, 0.0, 20.0), Point3::new(0.0, 0.0, t), Point3::new(5.0, 0.0, t));
        Toolpath::new(vec![m(MoveKind::Plunge, a, b), m(MoveKind::Feed, b, c), m(MoveKind::Feed, c, c), m(MoveKind::Plunge, c, a)])
    }

    /// #7407 with #7409: the grown ball at the clearance less the
    /// allowance keeps each distance the real tool keeps at the spec's
    /// clearance - the allowance is counted once. A clearance under the
    /// allowance never keeps less.
    #[test]
    fn the_grown_tool_keeps_what_the_real_tool_keeps() {
        use crate::tools::ToolGeom;
        use crate::verify::{AvoidItem, Cutter};
        let g = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 4.0, shank_len: 25.0, holder_radius: 10.0, holder_len: 20.0 };
        let tri = Triangle::new(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0));
        let item = AvoidItem { label: "a".into(), tris: vec![tri], edges: Vec::new() };
        let spec = |clearance: f64| AvoidSpec { items: vec![item.clone()], cutter: Cutter::flat(&g), clearance };
        let law = |a: &AvoidSpec, r: f64| super::super::rotary_keepout::Keepout::of(a, r, &|t| t.to_vec()).map(|k| k.law());
        let (r, s) = (3.0, 1.0);
        let (Some(real), Some(grown)) = (law(&spec(1.5), r), law(&grown_keepout(&spec(1.5), s), r + s)) else { panic!("an item is protected") };
        let same = |a: &[f64; 4], b: &[f64; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12);
        assert!(same(&real, &[4.5 + crate::verify::AVOID_PAD, 27.0, 5.5, 25.0]), "{real:?}");
        assert!(same(&grown, &real), "the ball reach, the flute top, the shank gap and the shank length: {grown:?} vs {real:?}");
        let (thin, wide) = (law(&spec(0.4), r), law(&grown_keepout(&spec(0.4), s), r + s));
        let (Some(thin), Some(wide)) = (thin, wide) else { panic!("an item is protected") };
        assert!(thin.iter().zip(wide).all(|(a, b)| b >= *a), "a clearance under the allowance keeps no less: {thin:?} vs {wide:?}");
        assert!((wide[0] - (r + s + crate::verify::AVOID_PAD)).abs() < 1e-12, "{wide:?}");
        assert!(grown_keepout(&spec(0.4), s).clearance == 0.0, "the copy's clearance stops at 0, never negative");
    }

    #[test]
    fn a_cut_past_the_stated_band_is_refused_by_name() {
        let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
        let held = |t: f64| held_in_band("Rotary Parallel", &cut_at(t), (&ax, 3.0, 0.1), (6.5, 9.8));
        assert!(held(9.8).is_ok() && held(6.5).is_ok() && held(9.82).is_ok(), "the edges and the chord budget hold");
        let e = held(10.3).expect_err("half a millimetre past the band");
        assert!(e.to_string().contains("cuts at a radius of 10.300 mm, outside the stated band 6.500..9.800 mm"), "{e}");
        assert!(held(6.4).is_err(), "under the band too");
    }
}
