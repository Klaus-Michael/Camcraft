//! Rotary Parallel on a part that is not a shape of revolution (#7175,
//! the first slice): an oval, a lobed cam, a bar with flats, clamped on
//! a STATED rotary line.
//!
//! The laid raster of `rotary.rs` plans contact for a turned surface,
//! and its moves between stations are not proved: on a part that is no
//! revolve they may dip into it (the claim on #7175 measured it). So
//! the slice plans a different contact law, already proved in this
//! crate. Pass `k` runs along the axis at the constant angle `theta_k`;
//! each station is the radial ball drop onto the real facets
//! (`radial_drop`), pushed out until every facet keeps the ball radius
//! plus the chord margin, chorded by the shared swept-ball walk, split
//! at air, and linked over the retract cylinder. That is the Rotary
//! Guided kernel with a twist of zero, so the slice hands the kernel
//! one straight guide along the axis (off the part: a guide sets the
//! pass direction only). The kernel's swept-ball proof
//! (`rotary_flow_guard::prove_path`) covers every emitted move; a move
//! it cannot prove refuses the program by name.
//!
//! The kind's own numbers read as they read for the laid raster:
//! the clearance and retract heights are TIP radii about the axis
//! (`rotary_links`), so the ball centre stands one ball radius past
//! them. The radial band and lead or lag have no reading here yet:
//! they are refused by name, never ignored.
//!
//! Provenance: 4-axis wrap finishing with a radial tool, one pass along
//! the axis per index angle, from public CAM practice and machine-tool
//! handbooks; composed from this crate's radial drop, Rotary Flow walk
//! and Rotary Guided kernel. No vendor material consulted.

use crate::cl::Toolpath;
use crate::finishing3d::{Finish3DParams, scallop_stepover};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};
use crate::tools::Tool;
use crate::verify::AvoidSpec;

use super::axis::{Axis, Datum, REL_TOL, data_of, report_of};
use super::linalg::solve3;
use super::axis_stated::{Stated, canonical};
use super::radial::RadialHeights;
use super::rotary_flow_unwrap::{basis, mesh_radius};
use super::rotary_avoid::rotary_guided_avoiding;
use super::rotary_guided::{RotaryGuidedParams, rotary_guided};
use super::rotary_leave::{check_leave, grown, grown_keepout, with_leave};
use super::rotary_guided_link::RotaryGuidedLinks;
use super::tilt::AxisControl;

/// The kind's name in its refusals and notes.
const KIND: &str = "Rotary Parallel";
/// The kernel's own name, replaced by [`KIND`] in what it says.
const KERNEL: &str = "Rotary Guided";

/// The Rotary Parallel program over `facets` about the stated line
/// `ax`, for a part that is not a shape of revolution about it (the
/// caller's judge has said so). `stock` is the setup stock: a model
/// end it goes on past is a held end, and the passes stop at its plane.
pub fn rotary_parallel_wrap(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    tool: &Tool,
    p: &Finish3DParams,
    c: &AxisControl,
    radial: RadialHeights,
) -> Result<Toolpath, GenError> {
    rotary_parallel_wrap_avoiding(facets, stock, ax, tool, p, radial, (c, None))
}

/// [`rotary_parallel_wrap`] kept clear of the "Do not touch" items
/// `avoid` (#7407 on the wrap passes): the passes are the Rotary Guided
/// kernel's, so they keep clear as Rotary Guided does - each pass stops
/// short of an item and goes on after it, and a link that comes too near
/// one is refused by name ([`super::rotary_avoid::rotary_guided_avoiding`]).
/// `None` is the program of [`rotary_parallel_wrap`], bit for bit.
pub fn rotary_parallel_wrap_avoiding(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    tool: &Tool,
    p: &Finish3DParams,
    radial: RadialHeights,
    (c, avoid): (&AxisControl, Option<&AvoidSpec>),
) -> Result<Toolpath, GenError> {
    if radial.top.is_some() || radial.bottom.is_some() {
        return Err(GenError::Invalid(format!(
            "{KIND}: a radial band (top or bottom radius) is not read yet on a part that is not a \
             shape of revolution about the stated rotary line (#7175) - clear the band, the passes \
             finish the whole part"
        )));
    }
    let r = tool.diameter * 0.5;
    // The laid raster's height law: a stated radius, else the plane's
    // height above the axis, read as a TIP radius; the centre is one
    // ball radius further out.
    let clear_tip = radial.clearance.unwrap_or(p.clearance_z - ax.origin.z);
    let hop_tip = match radial.retract {
        Some(h) => Some(h.min(clear_tip)),
        None => p.retract_z.map(|h| (h - ax.origin.z).min(clear_tip)),
    };
    let gp = RotaryGuidedParams {
        tool,
        stepover: p.stepover.or_else(|| default_stepover(r, p.tolerance)),
        tolerance: p.tolerance,
        clearance: clear_tip + r,
        retract: hop_tip.map(|h| h + r),
        feed: p.feed,
        plunge_feed: p.plunge_feed,
        climb: p.climb,
        lateral_shift: 0.0,
        window: None,
        stock,
        min_lead: None,
        agree_deg: None,
        max_passes: None,
        links: RotaryGuidedLinks::OneWay,
        angular_band: None,
        radial_band: None,
        pass_lead: super::rotary_lead::RotaryLead::None,
    };
    let guide = straight_guide(facets, ax, r)?;
    // The kernel's advice speaks of guides; this kind has none.
    let named = |m: String| {
        m.replace(KERNEL, KIND)
            .replace("; pick a guide that follows the flutes", " - the radial passes cannot follow it there")
    };
    let path = match avoid {
        Some(a) => rotary_guided_avoiding(&[guide], (facets, ax), &gp, (c, Some(a))),
        None => rotary_guided(&[guide], facets, ax, &gp, c),
    };
    let mut path = path.map_err(|e| e.map_msg(named))?;
    // The kernel's guide and twist notes speak of picks this kind has
    // not got; its other notes (held ends, air gaps, the fold) stand.
    let kept: Vec<String> = path
        .notes
        .drain(..)
        .filter(|n| !(n.contains("guide") || n.contains("twist")))
        .map(named)
        .collect();
    // #7072: a lost-coverage mark keeps the words of its renamed note.
    let lost: Vec<String> = path.lost.drain(..).map(named).collect();
    let notes = std::iter::once(format!(
        "{KIND}: the model is not a shape of revolution about the stated rotary line - each pass \
         runs along the axis at one angle, every station a radial ball drop onto the part, and \
         every move was proved clear of the part by the swept-ball guard"
    ))
    .chain(off_centre_note(KIND, facets, ax))
    .chain(kept)
    .collect();
    path.notes = notes;
    path.take_lost(lost);
    Ok(path)
}

/// The default stepover of a ball of radius `r`. The stations stand the
/// chord margin off the part (the kernel's push-out), so the default
/// spends only the rest of the tolerance on the cusp: the stock left
/// stays within the tolerance. The stock to leave reads it with the
/// REAL ball's radius, so the cusp is the real ball's (#7409).
pub(super) fn default_stepover(r: f64, tolerance: f64) -> Option<f64> {
    let margin = ARC_FIT_TOL.min(tolerance);
    let cusp = (tolerance - margin).max(0.5 * tolerance);
    Some(scallop_stepover(r, cusp)).filter(|s| *s > 0.0)
}

/// [`rotary_parallel_wrap_avoiding`] leaving `s` mm on the part (#7409):
/// the wrap kernel's drop, push-out, guide and swept-ball proof all read
/// the grown ball; shank and holder keep their real sizes
/// (`rotary_leave::grown`), and "Do not touch" is read by the grown tool
/// (`rotary_leave::grown_keepout`). 0 is the kind as it was.
#[allow(clippy::too_many_arguments)]
pub fn rotary_parallel_wrap_leave(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    tool: &Tool,
    p: &Finish3DParams,
    c: &AxisControl,
    radial: RadialHeights,
    (s, avoid): (f64, Option<&AvoidSpec>),
) -> Result<Toolpath, GenError> {
    check_leave(KIND, s)?;
    if s == 0.0 {
        return rotary_parallel_wrap_avoiding(facets, stock, ax, tool, p, radial, (c, avoid));
    }
    // The real ball's scallop ceiling and its default stepover: the cusp
    // is the real ball's, as at 0.
    crate::finishing3d::scallop_ceiling(&Finish3DParams { tool_diameter: tool.diameter, ..*p })?;
    let stepover = p.stepover.or_else(|| default_stepover(tool.diameter * 0.5, p.tolerance));
    let q = Finish3DParams { stepover, ..*p };
    let (big, keep) = (grown(tool, s), avoid.map(|a| grown_keepout(a, s)));
    with_leave(KIND, s, || rotary_parallel_wrap_avoiding(facets, stock, ax, &big, &q, radial, (c, keep.as_ref())))
}

/// A freeform part has no axis the fit can read, so a stated line off
/// the part's middle (a work-offset slip) is cut as stated: the passes
/// are proved and the verify runs, but the part comes out turned about
/// the wrong line. Not a refusal (a part may be clamped off its centre
/// on purpose); a note when the line misses the area centroid of the
/// part's faces by more than `REL_TOL` of its radius about the line.
/// `kind` names the planning kind (Rotary Parallel, Rotary Contour).
pub(super) fn off_centre_note(kind: &str, facets: &[Triangle], ax: &Axis) -> Option<String> {
    let (mut a_sum, mut s) = (0.0, Point3::new(0.0, 0.0, 0.0));
    for t in facets {
        let a = 0.5 * (t.b - t.a).cross(t.c - t.a).dot((t.b - t.a).cross(t.c - t.a)).sqrt();
        if !a.is_finite() {
            continue;
        }
        let w = a / 3.0;
        s = Point3::new(s.x + w * (t.a.x + t.b.x + t.c.x), s.y + w * (t.a.y + t.b.y + t.c.y), s.z + w * (t.a.z + t.b.z + t.c.z));
        a_sum += a;
    }
    if a_sum <= 0.0 {
        return None;
    }
    let c = Point3::new(s.x / a_sum, s.y / a_sum, s.z / a_sum);
    let w = off_line(ax.dir, c - ax.origin);
    let off = w.dot(w).sqrt();
    (off.is_finite() && off > REL_TOL * mesh_radius(ax, facets)).then(|| {
        format!(
            "{kind}: the stated rotary line runs {off:.3} mm from the part's centre (the area \
             centroid of its faces) - the part is cut about the stated line; check the work offset"
        )
    })
}

/// The scoped law's freeform arm alone (Rotary Parallel's fallback):
/// the first stated line, canonical, when the fit cannot read the
/// model as a revolution it trusts - an oval, a cam, a bar with flats.
/// A trusted revolve is `None` even on a line within the scoped
/// detector's budget (`axis_stated::judged_any_scoped`): the kind keeps
/// `judged_any`'s align-the-part refusal for it. So is a sphere whose
/// centre the stated line misses: its normals meet at one point, which
/// names where the line must run, so it is refused rather than taken on
/// the statement alone. A part only near isotropy (a lobed profile
/// the fit reads as 'every axis fits') meets no one point and is wrapped.
#[must_use]
pub fn freeform_line(facets: &[Triangle], lines: &[Stated]) -> Option<Axis> {
    let (data, _, a_total) = data_of(facets);
    if data.is_empty() || a_total <= 0.0 || matches!(report_of(&data, a_total), Ok(f) if f.trusted) {
        return None;
    }
    let line = lines.iter().find_map(|(_, l)| canonical([l.dir.x, l.dir.y, l.dir.z], l.origin))?;
    match point_of(&data) {
        Some((c, rho)) => {
            let w = c - line.origin;
            let off = off_line(line.dir, w);
            (off.dot(off).sqrt() <= REL_TOL * rho).then_some(line)
        }
        None => Some(line),
    }
}

/// `v` less its part along the unit `n`.
fn off_line(n: Point3, v: Point3) -> Point3 {
    let t = n.dot(v);
    Point3::new(v.x - n.x * t, v.y - n.y * t, v.z - n.z * t)
}

/// The point every facet's normal line meets, with the part's mean
/// radius about it, when they meet one within `REL_TOL` of that radius
/// (a sphere); `None` for any other part.
fn point_of(data: &[Datum]) -> Option<(Point3, f64)> {
    let proj = off_line;
    let (mut m, mut b, mut a_sum) = ([[0.0; 3]; 3], [0.0; 3], 0.0);
    for d in data {
        let n = [d.n.x, d.n.y, d.n.z];
        let q = proj(d.n, d.p);
        for (i, row) in m.iter_mut().enumerate() {
            for (j, e) in row.iter_mut().enumerate() {
                *e += d.a * (f64::from(u8::from(i == j)) - n[i] * n[j]);
            }
        }
        for (bi, qi) in b.iter_mut().zip([q.x, q.y, q.z]) {
            *bi += d.a * qi;
        }
        a_sum += d.a;
    }
    let c = solve3(m, b)?;
    let (mut miss, mut rho) = (0.0, 0.0);
    for d in data {
        let r = proj(d.n, c - d.p);
        miss += d.a * r.dot(r);
        rho += d.a * (c - d.p).dot(c - d.p).sqrt();
    }
    let rho = rho / a_sum;
    (rho > 0.0 && (miss / a_sum).sqrt() <= REL_TOL * rho).then_some((c, rho))
}

/// One guide along the axis at angle 0, outside the part, over the
/// model's whole axial span: its twist is zero, so every pass the
/// kernel steers by it holds one angle.
fn straight_guide(facets: &[Triangle], ax: &Axis, r: f64) -> Result<Vec<Point3>, GenError> {
    let (lo, hi) = facets
        .iter()
        .flat_map(|t| [t.a, t.b, t.c])
        .map(|q| (q - ax.origin).dot(ax.dir))
        .filter(|s| s.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), s| (l.min(s), h.max(s)));
    if lo > hi {
        return Err(GenError::Empty(format!("{KIND} found no model to machine")));
    }
    // The kernel reads a guide shorter than a ball diameter as no
    // twist at all; a part that short still gets a full-length guide.
    let (lo, hi) = (lo.min(hi - 2.0 * r) - r, hi + r);
    let e1 = basis(ax)?.e1;
    let out = mesh_radius(ax, facets) + 2.0 * r;
    let at = |s: f64| {
        Point3::new(
            ax.origin.x + ax.dir.x * s + e1.x * out,
            ax.origin.y + ax.dir.y * s + e1.y * out,
            ax.origin.z + ax.dir.z * s + e1.z * out,
        )
    };
    Ok(vec![at(lo), at(hi)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_straight_guide_holds_one_angle_off_the_part_over_the_whole_span() {
        // A unit tetra-ish triangle pair spanning x 2..5, radius <= 1.
        let t = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
            Triangle::new(Point3::new(a[0], a[1], a[2]), Point3::new(b[0], b[1], b[2]), Point3::new(c[0], c[1], c[2]))
        };
        let facets = vec![t([2.0, 1.0, 0.0], [5.0, 0.0, 1.0], [3.0, -1.0, 0.0]), t([2.0, 0.0, -1.0], [5.0, 1.0, 0.0], [4.0, 0.0, 1.0])];
        let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
        let g = straight_guide(&facets, &ax, 0.5).expect("a guide");
        assert_eq!(g.len(), 2);
        let (a, b) = (g[0], g[1]);
        // One angle: the two points differ along the axis only.
        assert!((a.y - b.y).abs() < 1e-12 && (a.z - b.z).abs() < 1e-12, "{a:?} {b:?}");
        // Off the part: two ball radii past its largest radius.
        assert!((a.y.hypot(a.z) - (1.0 + 1.0)).abs() < 1e-9, "{a:?}");
        // The whole span, one ball radius past each end.
        assert!((a.x - 1.5).abs() < 1e-12 && (b.x - 5.5).abs() < 1e-12, "{a:?} {b:?}");
    }
}
