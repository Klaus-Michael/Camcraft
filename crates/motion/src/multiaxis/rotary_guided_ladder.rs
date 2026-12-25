//! Rotary Guided's radial stepdown (#7471): the guided passes cut once
//! per level of the shared ladder (`rotary_ladder`, `rotary_ladder_run`),
//! top level first. Each level is the kind's own finishing plan at the
//! stock to leave (#7409's grown ball), every kept stretch of every pass
//! held outside the level's floor cylinder (one stepdown inside the
//! level above) and cut only on its spans that meet the setup's stock.
//! The spans and the levels join by Lift hops on a cylinder raised clear
//! of the stock.
//!
//! Each level is proved inside the kernel (the walk's guards on the
//! plan, the swept-ball proof of every held move with the grown ball
//! against the part); the joined program is
//! proved again with the real ball against the bare part. A level that
//! cannot be proved is refused by name, never thinned.
//!
//! Provenance: radial stepdown roughing of 4-axis rotary work from
//! general machining practice; our own composition over the kernel's
//! own laws (Rotary Flow's ladder, #7470). No vendor material consulted.

use std::cell::Cell;

use crate::cl::Toolpath;
use crate::finishing3d::scallop_stepover;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};
use crate::verify::AvoidSpec;

use super::axis::Axis;
use super::rotary_flow_checks::validate_numbers_as;
use super::rotary_flow_guard::prove_path;
use super::rotary_flow_pass::boxes_of;
use super::rotary_flow_unwrap;
use super::rotary_guided::{planned, RotaryGuidedParams};
use super::rotary_guided_link::RotaryGuidedLinks;
use super::rotary_guided_twist::KIND;
use super::rotary_ladder::{check_ladder, Air, AirSpec, Ladder};
use super::rotary_ladder_run::{hop_of, join, run_levels, said_once, stock_of, stock_radius, Levels, Rungs};
use super::rotary_keepout::Keepout;
use super::rotary_leave::{check_leave, grown, grown_keepout, lay_down, leave_note, named};
use super::tilt::AxisControl;

/// [`super::rotary_guided_leave`] cut in radial levels of `l.stepdown`
/// from the outer radius about `ax` of the setup stock `p.stock` down
/// to the stock to leave `s` (#7471), skipping the air the stock never
/// held.
pub fn rotary_guided_ladder(
    guides: &[Vec<Point3>],
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryGuidedParams<'_>,
    c: &AxisControl,
    s: f64,
    l: &Ladder,
) -> Result<Toolpath, GenError> {
    rotary_guided_ladder_avoiding(guides, (facets, ax), p, (c, None), s, l)
}

/// [`rotary_guided_ladder`] kept clear of the "Do not touch" items
/// `avoid` (#7407) as the finishing plan is: every level trims its held
/// spans by the one keep-out the grown ball reads (#7409's
/// `grown_keepout`), its Lift links and the joins between levels are
/// read against it, and its stops are named once for the program.
pub fn rotary_guided_ladder_avoiding(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    (c, avoid): (&AxisControl, Option<&AvoidSpec>),
    s: f64,
    l: &Ladder,
) -> Result<Toolpath, GenError> {
    let flow = p.flow();
    let r = validate_numbers_as(KIND, &flow)?;
    check_leave(KIND, s)?;
    let keep = avoid.and_then(|a| Keepout::of(&grown_keepout(a, s), r + s, &|t| t.to_vec()));
    let lv = levels(guides, (facets, ax), p, c, (s, l), keep.as_ref())?;
    let hop = lv.hop;
    let (cut, notes) = said_once(lv);
    let mut path = join(KIND, ax, &flow, (c, keep.as_ref()), r, hop, cut, notes)?;
    // The whole program, joins included, against the bare part with
    // the real ball: each level is already proved against the part
    // grown by the stock to leave inside the kernel.
    let tol = ARC_FIT_TOL.min(p.tolerance) * 0.25;
    prove_path(KIND, &path, facets, &boxes_of(facets), r, tol)?;
    path.notes.extend(keep.iter().flat_map(|k| k.notes(KIND, &|q| q)));
    Ok(path)
}

/// The levels of [`rotary_guided_ladder`], each the finishing plan at
/// the stock to leave held outside its own floor, proved, not yet
/// joined.
pub fn rotary_guided_levels(
    guides: &[Vec<Point3>],
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryGuidedParams<'_>,
    c: &AxisControl,
    s: f64,
    l: &Ladder,
) -> Result<Levels, GenError> {
    levels(guides, (facets, ax), p, c, (s, l), None)
}

fn levels(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    c: &AxisControl,
    (s, l): (f64, &Ladder),
    keep: Option<&Keepout>,
) -> Result<Levels, GenError> {
    check_leave(KIND, s)?;
    check_ladder(KIND, l)?;
    let r = validate_numbers_as(KIND, &p.flow())?;
    refuse_own(p)?;
    let stock = stock_of(KIND, p.stock)?;
    let stock_r = stock_radius(KIND, ax, stock)?;
    let rho_mesh = rotary_flow_unwrap::mesh_radius(ax, facets);
    let hop = hop_of(stock_r, r, rho_mesh, s, p.retract.unwrap_or(p.clearance));
    let rungs = Rungs { kind: KIND, ax, stock_r, r, s, l, hop, user: (p.clearance, p.retract), reach: "the passes", read: None, leaned: false };
    run_levels(&rungs, &mut |spec| level(guides, (facets, ax), p, (c, keep), s, hop, spec))
}

/// The options a level cannot carry, each refused by name.
fn refuse_own(p: &RotaryGuidedParams<'_>) -> Result<(), GenError> {
    let why = if p.links == RotaryGuidedLinks::Spiral {
        "a stepdown needs the one-way or both-ways links - the spiral end links stay in the cut \
         from pass to pass, so a level cannot split its passes into spans; choose one way or both \
         ways"
    } else if p.radial_band.is_some() {
        "a stepdown reads its own radial top (the stock) and bottom (the part) - clear the radial \
         band"
    } else if !p.tool.center_cutting {
        "a stepdown enters each span with a plunge along the radius into the stock the level above \
         left, which needs a centre-cutting ball - this ball is not centre cutting; use a \
         centre-cutting ball"
    } else if p.pass_lead.radius().is_some() {
        // #7471 with #6762: a lead is proved against the part (and its
        // keep-out), never against the stock the levels above left. Its
        // arc runs up to its radius past the span start: past the part's
        // end that is stock no level has cut, deeper than one stepdown.
        "a stepdown proves each level against the stock the levels above left only along the \
         plunge's radial - a tangential lead's arc runs past the span start into stock no level \
         has cut (beyond the part's end), and it is read against the part only; turn the \
         tangential lead off"
    } else {
        return Ok(());
    };
    Err(GenError::Invalid(format!("{KIND}: {why}, or leave the stepdown empty")))
}

/// One level: the finishing plan at the stock to leave `s` (#7409's
/// grown ball), its stretches held outside the floor `spec` states and
/// cut on their stock spans, its tips laid down. `None`: no span met
/// stock.
fn level(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    (c, keep): (&AxisControl, Option<&Keepout>),
    s: f64,
    hop: f64,
    spec: AirSpec<'_>,
) -> Result<Option<Toolpath>, GenError> {
    let r = spec.r;
    let tool = grown(p.tool, s);
    let q = RotaryGuidedParams {
        tool: if s == 0.0 { p.tool } else { &tool },
        stepover: Some(p.stepover.unwrap_or_else(|| scallop_stepover(r, p.tolerance))),
        clearance: p.clearance.max(hop),
        retract: Some(hop),
        ..*p
    };
    let Some(mut path) = planned(guides, (facets, ax), &q, (c, keep), (Some(spec), s)).map_err(|e| named(KIND, s, e))? else {
        return Ok(None);
    };
    if s > 0.0 {
        lay_down(KIND, &mut path, s)?;
        path.notes.push(leave_note(KIND, s));
    }
    Ok(Some(path))
}

/// One level of [`rotary_guided_levels`] with no air skipped: the
/// finishing plan at `s` held outside `floor` (`None`: the plan itself),
/// linked on `hop`, every stretch whole. The reference the air skip is
/// read against: each move a level drops is a move of this one.
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the level
pub fn rotary_guided_held_level(
    guides: &[Vec<Point3>],
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryGuidedParams<'_>,
    c: &AxisControl,
    s: f64,
    hop: f64,
    floor: Option<f64>,
) -> Result<Toolpath, GenError> {
    check_leave(KIND, s)?;
    let r = validate_numbers_as(KIND, &p.flow())?;
    let skipped = Cell::new(0usize);
    // A stock radius no chord clears: no move is air.
    let spec = AirSpec::cylinder(f64::INFINITY, r, floor, None, &skipped);
    level(guides, (facets, ax), p, (c, None), s, hop, spec)?
        .ok_or_else(|| GenError::Empty(format!("{KIND}: the held level planned no moves")))
}

/// The most stations one held chord is split into.
const SPLIT_CAP: usize = 256;

/// The kept stretches of a pass on a stepdown level: each held outside
/// the level's floor (`Air::hold`), cut into its spans that meet stock
/// (`Air::spans`), then each chord that ends on the floor split by its
/// turn about the axis ([`split_held`]). A held centre stands further
/// out on the line the radial drop swept the ball down to reach it
/// (`RadialDrop`), so the ball there is as clear of the part as the drop
/// proved; the level's swept-ball proof reads it again.
pub(super) fn held_spans(ax: &Axis, air: &Air<'_>, runs: Vec<Vec<Point3>>, tol: f64) -> Vec<Vec<Point3>> {
    let mut out = Vec::with_capacity(runs.len());
    for run in &runs {
        let held = air.hold(run);
        out.extend(air.spans(&held).into_iter().map(|span| split_held(ax, air, span, tol)));
    }
    out
}

/// A span with each chord that has an end on the floor cylinder split
/// so no piece turns about the axis by more than the angle whose sagitta
/// at the chord's larger radius is `tol`; the new stations are held too.
/// The hold moves stations, so a chord between two held stations dips
/// under the floor by its own sagitta, `(floor + r)(1 - cos(turn / 2))`,
/// which the walk (reading the part, nearer the axis) never bounded. The
/// air skip has already read the whole chords, so the split changes no
/// skip; a chord with both ends off the floor is the plan's own, kept.
fn split_held(ax: &Axis, air: &Air<'_>, span: &[Point3], tol: f64) -> Vec<Point3> {
    let Some(need) = air.need() else { return span.to_vec() };
    let mut out = Vec::with_capacity(span.len());
    for w in span.windows(2) {
        let (a, b) = (w[0], w[1]);
        out.push(a);
        let (wa, wb) = (perp(ax, a), perp(ax, b));
        let (ra, rb) = (wa.dot(wa).sqrt(), wb.dot(wb).sqrt());
        if ra > need + 1e-9 && rb > need + 1e-9 {
            continue;
        }
        let rad = ra.max(rb);
        let cos = wa.dot(wb) / (ra * rb);
        let turn = crate::det_trig::acos(cos.clamp(-1.0, 1.0));
        let step = 2.0 * crate::det_trig::acos((1.0 - tol / rad).clamp(-1.0, 1.0));
        let n = (turn / step).ceil();
        if !(n.is_finite() && n > 1.0) {
            continue;
        }
        let n = (n as usize).min(SPLIT_CAP);
        let mid: Vec<Point3> = (1..n)
            .map(|i| {
                let t = i as f64 / n as f64;
                Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
            })
            .collect();
        out.extend(air.hold(&mid));
    }
    out.extend(span.last().copied());
    out
}

/// The component of `p - origin` across the axis.
fn perp(ax: &Axis, p: Point3) -> Point3 {
    let d = p - ax.origin;
    let v = d.dot(ax.dir);
    d - Point3::new(ax.dir.x * v, ax.dir.y * v, ax.dir.z * v)
}
