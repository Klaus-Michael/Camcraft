//! Rotary Contour on a part that is not a shape of revolution (#7175,
//! the second slice): an oval, a lobed cam, a bar with flats, clamped
//! on a STATED rotary line.
//!
//! The waterline rings of `rotary.rs` plan contact for a turned
//! surface. This ladder plans the contact itself: at each axial
//! station one ring runs once round the part, every station a radial
//! ball drop onto the real facets pushed out to the ball radius plus
//! the chord margin, chorded by the shared swept-ball walk, split where
//! the radial ball cannot finish (`rotary_contour_ring`), and linked
//! over the retract cylinder. It is slice 1's wrap-pass kernel
//! (`rotary_parallel_wrap`, the Rotary Guided kernel) turned 90
//! degrees. The swept-ball proof (`rotary_flow_guard::prove_path`)
//! covers every emitted move; a move it cannot prove refuses the
//! program by name.
//!
//! The rings' axial spacing holds the stepover on the pushed-out ball
//! centres: the next ring is the farthest station within one stepover
//! whose centres stand at most one stepover from this ring's at every
//! grid angle where both are solid; the search halves at most three
//! times, and a face it cannot hold is named. A ring with no gap is
//! closed at the seam (angle 0 of the frame): every closed ring starts
//! there, so A turns on, one way, ring after ring, and never unwinds.
//!
//! Provenance: constant-station 4-axis finishing with a radial ball
//! (rings round the part, stepping along it) from public CAM practice
//! and machine-tool handbooks; ball-centre stepover control from
//! public iso-scallop literature. Our own composition. No vendor
//! material consulted.

use crate::cl::Toolpath;
use crate::finishing3d::{Finish3DParams, scallop_stepover};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};
use crate::tools::Tool;

use super::axis::Axis;
use super::radial::RadialHeights;
use super::radial_drop::RadialDrop;
use super::rotary_contour_rest::Rest;
use super::rotary_contour_ring::{BODY_MARGIN, Body, KIND, Ring, Spot};
use super::rotary_flow::{RotaryFlowParams, RotaryLinkStyle};
use super::rotary_flow_checks::{validate_axis, validate_facets_as, validate_numbers_as, validate_reach_as};
use super::rotary_flow_emit::Emitter;
use super::rotary_flow_guard::prove_path;
use super::rotary_flow_pass::boxes_of;
use super::rotary_flow_sense::SenseCtx;
use super::rotary_flow_unwrap::{basis, mesh_radius, TAU};
use super::rotary_parallel_wrap::off_centre_note;
use super::tilt::AxisControl;

/// The most rings one program may plan.
const MAX_RINGS: usize = 4096;
/// The most times the axial step is halved to hold the stepover.
const HALVINGS: u32 = 3;

/// The Rotary Contour program over `facets` about the stated line `ax`,
/// for a part that is not a shape of revolution about it (the caller's
/// judge has said so).
pub fn rotary_contour_rings(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    tool: &Tool,
    p: &Finish3DParams,
    c: &AxisControl,
    radial: RadialHeights,
) -> Result<Toolpath, GenError> {
    if radial.top.is_some() || radial.bottom.is_some() {
        return Err(GenError::Invalid(format!(
            "{KIND}: a radial band (top or bottom radius) is not read yet on a part that is not a \
             shape of revolution about the stated rotary line (#7175) - clear the band, the rings \
             finish the whole part"
        )));
    }
    if c.lead_deg != 0.0 || c.lag_deg != 0.0 {
        return Err(GenError::Invalid(format!(
            "{KIND} poses the tool on the radial only on a part that is not a shape of revolution \
             about the stated rotary line: the axis control states {} degrees of lead and {} \
             degrees of side tilt - set both to 0 (a tilted tool carries the shank off the radial the \
             gouge proof covers)",
            c.lead_deg, c.lag_deg
        )));
    }
    let r = tool.diameter * 0.5;
    // Slice 1's height law: a stated radius, else the plane's height
    // above the axis, read as a TIP radius; the centre is one ball
    // radius further out.
    let clear_tip = radial.clearance.unwrap_or(p.clearance_z - ax.origin.z);
    let hop_tip = match radial.retract {
        Some(h) => Some(h.min(clear_tip)),
        None => p.retract_z.map(|h| (h - ax.origin.z).min(clear_tip)),
    };
    let margin = ARC_FIT_TOL.min(p.tolerance);
    // The stations stand the margin off the part, so the cusp gets the
    // rest of the tolerance (slice 1's law).
    let cusp = (p.tolerance - margin).max(0.5 * p.tolerance);
    let flow = RotaryFlowParams {
        tool,
        stepover: Some(scallop_stepover(r, cusp)).filter(|s| s.is_finite() && *s > 0.0),
        tolerance: p.tolerance,
        clearance: clear_tip + r,
        retract: hop_tip.map(|h| h + r),
        feed: p.feed,
        plunge_feed: p.plunge_feed,
        climb: p.climb,
        link_style: RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        pass_lead: super::rotary_lead::RotaryLead::None,
        lean_about_axis: false,
    };
    let r = validate_numbers_as(KIND, &flow)?;
    validate_axis(ax)?;
    if facets.is_empty() {
        return Err(GenError::Empty(format!("{KIND} found no model to machine")));
    }
    validate_facets_as(KIND, facets)?;
    let rho_mesh = mesh_radius(ax, facets);
    validate_reach_as(KIND, &flow, rho_mesh, r)?;
    let Some(step) = flow.stepover else {
        return Err(GenError::Invalid(format!("{KIND}: the tolerance {} mm gives no stepover", p.tolerance)));
    };
    let (m_lo, m_hi) = span(ax, facets).ok_or_else(|| GenError::Empty(format!("{KIND} found no model to machine")))?;
    // A free end's flank is reached by balls centred past it, so the
    // rings run one ball radius past each end - except a held end (the
    // stock goes on past it, Rotary Guided's reading), where they stop
    // at the end's plane.
    let held = |beyond: f64| beyond > 2.0 * r + p.tolerance;
    let (held_lo, held_hi) = match stock.and_then(|s| span(ax, s)) {
        Some((s_lo, s_hi)) => (held(m_lo - s_lo), held(s_hi - m_hi)),
        None => (false, false),
    };
    let lo = if held_lo { m_lo } else { m_lo - r };
    let hi = if held_hi { m_hi } else { m_hi + r };
    // Every ring stands at most one stepover past the last: a span that
    // asks for more rings than the cap is refused before any is planned.
    let least = ((hi - lo) / step).ceil();
    if !(least.is_finite() && least < MAX_RINGS as f64) {
        return Err(too_many(step));
    }
    let b = basis(ax)?;
    let drop = RadialDrop::new(facets, ax, r)?;
    // The angular grid: no coarser than half a ball radius at the
    // largest ball-centre radius.
    let rho_max = rho_mesh + r;
    let n = (TAU * rho_max / (0.5 * r)).ceil().clamp(64.0, 8192.0);
    if n.is_nan() {
        return Err(GenError::Invalid(format!("{KIND}: the part's radius {rho_mesh} mm is not a length")));
    }
    let n = n as usize;
    let boxes = boxes_of(facets);
    // The rings advance along +v: that is the uncut side of each ring.
    let sense = SenseCtx::new(ax, &b, facets, &boxes, r, (0.0, 1.0), 1.0);
    let hop = flow.retract.unwrap_or(flow.clearance);
    let mut emit = Emitter::new(ax, &b, c, r, flow.clearance, p.feed, p.plunge_feed).named(KIND);
    let body = Body { segs: body_of(tool, r), rho_mesh, facets, boxes: &boxes };
    // The body on every radial lift and plunge: a retract or plunge
    // that would carry it into the part refuses the program by name.
    let lift = |c: Point3, to: f64, v: f64| -> Result<(), GenError> {
        if body.lifts_clear(ax, &b, c, to) {
            return Ok(());
        }
        Err(GenError::invalid_at(
            format!(
                "{KIND}: the stated shank or holder would come within {BODY_MARGIN} mm of the part on \
                 the radial lift between the ring at axial station {v:.3} mm and the retract cylinder \
                 - a face stands beside the tool's way out; check the stated holder, or finish that \
                 face with another operation"
            ),
            c,
        ))
    };
    let ring_at = |v: f64| Ring::new(ax, &b, &drop, &body, facets, r, margin, v);
    let stock_drop = stock.and_then(|s| RadialDrop::new(s, ax, r).ok());
    let mut rest = Rest::new(&drop, stock_drop.as_ref());
    let (mut walls, mut capped) = (Vec::new(), false);
    let (mut rings, mut closed, mut last): (usize, usize, Option<Point3>) = (0, 0, None);
    let mut v = lo;
    let mut ring = ring_at(v);
    let mut row = ring.row(n)?;
    loop {
        rings += 1;
        if rings > MAX_RINGS {
            return Err(too_many(step));
        }
        let (stretches, shut) = ring.stretches(&row, &mut rest);
        closed += usize::from(shut);
        let mut runs = Vec::with_capacity(stretches.len());
        for s in &stretches {
            for po in ring.walk(n, s, &mut rest)? {
                capped |= po.depth_capped;
                runs.push(po.centers);
            }
        }
        orient(&sense, &mut runs, p.climb, v)?;
        for run in runs.iter().filter(|r| r.len() >= 2) {
            match last {
                None => {
                    lift(run[0], flow.clearance, v)?;
                    emit.open(run[0])?;
                }
                Some(l) => {
                    lift(l, hop, v)?;
                    lift(run[0], hop, v)?;
                    emit.retract(l, hop)?;
                    emit.link(l, run[0], hop)?;
                }
            }
            emit.pass(run)?;
            last = run.last().copied();
        }
        if v >= hi {
            break;
        }
        // The next ring: the farthest station within one stepover that
        // holds it on the centres, halving at most HALVINGS times.
        let mut dv = step;
        let mut tries = 0;
        let (v1, ring1, row1) = loop {
            let v1 = (v + dv).min(hi);
            let ring1 = ring_at(v1);
            let row1 = ring1.row(n)?;
            let ok = holds(&row, &row1, step);
            if ok || tries == HALVINGS {
                if !ok {
                    walls.push(v1);
                }
                break (v1, ring1, row1);
            }
            dv *= 0.5;
            tries += 1;
        };
        (v, ring, row) = (v1, ring1, row1);
    }
    let Some(l) = last else {
        return Err(GenError::Empty(format!(
            "{KIND} found no station the radial ball can finish on the part - every ring met air, \
             a wall, or ground thinner than the ball"
        )));
    };
    lift(l, flow.clearance, v)?;
    emit.retract(l, flow.clearance)?;
    let mut notes = notes_of(facets, ax, (lo, hi), (rings, closed, step), &rest, &walls, capped, p.climb);
    for (end, is_held) in [(m_lo, held_lo), (m_hi, held_hi)] {
        if is_held {
            notes.push(format!(
                "{KIND}: the stock goes on past the model's end at axial station {end:.3} mm (a held \
                 end) - the rings stop at that end's plane and leave the end face"
            ));
        }
    }
    let path = emit.finish(notes)?;
    prove_path(KIND, &path, facets, &boxes, r, margin * 0.25)?;
    Ok(path)
}

/// The refusal of a ladder past [`MAX_RINGS`].
fn too_many(step: f64) -> GenError {
    GenError::Invalid(format!(
        "{KIND}: the {step:.3} mm stepover asks for more than {MAX_RINGS} rings along the part - \
         raise the tolerance or use a larger ball"
    ))
}

/// The stated tool body above the ball as cylinders along the radial
/// from the ball centre: the shank past the flutes, then the holder past
/// the shank, each kept only when wider than the ball and stated with a
/// positive finite length and diameter.
fn body_of(tool: &Tool, r: f64) -> Vec<(f64, f64, f64)> {
    let shank_at = tool.flute_len - r;
    let holder_at = shank_at + tool.shank_len;
    [(shank_at, tool.shank_len, tool.shank_d), (holder_at, tool.holder_len, tool.holder_d)]
        .into_iter()
        .filter(|&(a, l, d)| a.is_finite() && l.is_finite() && l > 0.0 && d.is_finite() && 0.5 * d > r)
        .map(|(a, l, d)| (a.max(0.0), a.max(0.0) + l, 0.5 * d))
        .collect()
}

/// The axial span of the model's vertices, when it has one.
fn span(ax: &Axis, t: &[Triangle]) -> Option<(f64, f64)> {
    let (lo, hi) = t
        .iter()
        .flat_map(|f| [f.a, f.b, f.c])
        .map(|q| (q - ax.origin).dot(ax.dir))
        .filter(|s| s.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), s| (l.min(s), h.max(s)));
    (lo <= hi).then_some((lo, hi))
}

/// Whether ring `b` holds the stepover from ring `a`: at every grid
/// angle where both are solid, their centres stand at most `step`
/// apart (never below the true distance between the two rings).
fn holds(a: &[Spot], b: &[Spot], step: f64) -> bool {
    a.iter().zip(b).all(|(p, q)| match (p, q) {
        (Spot::At(p), Spot::At(q)) => {
            let d = (*q - *p).dot(*q - *p).sqrt();
            d <= step * (1.0 + 1e-9)
        }
        _ => true,
    })
}

/// Orients one ring's runs by the #6288 law: each run reversed when its
/// sense is not the one `climb` asks for, the run order following the
/// walk. A run with no sense is refused by name.
fn orient(ctx: &SenseCtx<'_>, runs: &mut [Vec<Point3>], climb: bool, v: f64) -> Result<(), GenError> {
    let mut turned = false;
    for (i, run) in runs.iter_mut().enumerate() {
        let at = run.first().copied().unwrap_or(ctx.ax.origin);
        let got = ctx.climb_as_walked(run).ok_or_else(|| {
            GenError::invalid_at(
                format!(
                    "{KIND}: the ring at axial station {v:.3} mm states no cut sense - its travel \
                     neither crosses the rings' advance nor turns the cutter's edge against the \
                     part, so climb or conventional cannot be set"
                ),
                at,
            )
        })?;
        if got != climb {
            run.reverse();
        }
        if i == 0 {
            turned = got != climb;
        }
    }
    if turned {
        runs.reverse();
    }
    Ok(())
}

/// The program's notes: how it was planned, the ladder, what was left.
#[allow(clippy::too_many_arguments)] // one note set's flat read
fn notes_of(
    facets: &[Triangle],
    ax: &Axis,
    (lo, hi): (f64, f64),
    (rings, closed, step): (usize, usize, f64),
    rest: &Rest<'_>,
    walls: &[f64],
    capped: bool,
    climb: bool,
) -> Vec<String> {
    let mut notes = vec![format!(
        "{KIND}: the model is not a shape of revolution about the stated rotary line - each ring \
         runs once round the part at one axial station, every station a radial ball drop onto the \
         part, and every move was proved clear of the part by the swept-ball guard"
    )];
    notes.extend(off_centre_note(KIND, facets, ax));
    notes.push(format!(
        "{KIND}: {rings} rings over axial stations {lo:.3} to {hi:.3} mm (the model's whole span, a \
         ball radius past each free end; the axial window is not read on this part), at most \
         {step:.3} mm apart between neighbouring ball centres; {closed} closed ring(s) start at \
         the seam (angle 0 about the line) and turn A one whole turn each, the same way, {} - \
         A winds at least {closed} turns ({:.0} degrees) one way, which the next operation \
         unwinds; each ring is linked over the retract cylinder",
        if climb { "climb" } else { "conventional" },
        closed as f64 * 360.0
    ));
    notes.extend(rest.note());
    if let (Some(a), Some(b)) = (walls.first(), walls.last()) {
        notes.push(format!(
            "{KIND}: at {} ring(s) between axial stations {a:.3} and {b:.3} mm the rings cannot hold \
             the {step:.3} mm stepover even an eighth of it along the axis - a face there stands \
             nearly square to the axis, and more than the tolerance is left on it",
            walls.len()
        ));
    }
    if capped {
        notes.push(format!("{KIND}: a ring reached the chord depth cap - check the model's facets there"));
    }
    notes
}

#[cfg(test)]
#[path = "rotary_contour_tests.rs"]
mod tests;
