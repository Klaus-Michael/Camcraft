//! The tool-column read of a rotary pass lead (#7479 slice A), moved out
//! of `rotary_lead_posed.rs` (400-line law) and made gap-free after the
//! counted review of head 015c1c653b.
//!
//! The column is the whole tool above each lead point, under the held
//! pose, as spans along the pose measured from the ball centre:
//! - the ball, from the centre out to the link cylinder (the Rotary
//!   Guided leads' column law, #6762);
//! - the flute, from the centre up to `flute_len - r`, at the tool's
//!   radius - the review found the span between the link cylinder and
//!   the shank unread, so a tilted lead could pass a feature below the
//!   link cylinder through the upper flute;
//! - each shank band (`Cutter::shank_bands`) and each holder band
//!   (`Cutter::holder_bands`) at its own radius over its own span;
//! - every stretch between 0 and the top of the highest span that no span
//!   covers (a drawn neck or body whose bands do not meet) at the larger
//!   radius of the spans on either side of it, which can only refuse more.
//!
//! Every radius is grown by the stock to leave `s` (the `rotary_leave`
//! keep-out's law). [`uncovered`] is the gap law the pins assert.
//!
//! Provenance: the tool stack (flute, shank, holder) of public tooling
//! catalogues; our own composition.

use crate::geometry::Point3;
use camcraft_sim::verify::Cutter;

use crate::finishing3d::seg_tri;
use crate::geometry::Triangle;

use super::super::rotary_flow_guard_sweep::pose_at;
use super::{add, pt, scale, Plan, TOUCH};

#[cfg(test)]
#[path = "rotary_lead_posed_column_tests.rs"]
mod tests;

/// One span of the column: `(from, to)` along the pose above the ball
/// centre, its radius, its name in the notes.
pub(super) type Span = ((f64, f64), f64, &'static str);

/// The column's spans for a ball of radius `r` read grown by `s`, the
/// tool `cutter`, and the ball's own reach `ball_top` above the centre
/// (the link cylinder's height over the lead point, at least 0).
pub(super) fn spans(r: f64, s: f64, cutter: &Cutter, ball_top: f64) -> Vec<Span> {
    let named = |w: &'static str| move |(at, rad, len): (f64, f64, f64)| ((at - r, at - r + len), rad + s, w);
    let mut out: Vec<Span> = vec![((0.0, ball_top.max(0.0)), r + s, "ball")];
    let flute_r = cutter.radius.max(r) + s;
    out.push(((0.0, (cutter.flute_len - r).max(0.0)), flute_r, "flute"));
    out.extend(cutter.shank_bands().into_iter().map(named("shank")));
    out.extend(cutter.holder_bands().into_iter().map(named("holder")));
    out.retain(|&((a, b), rad, _)| rad.is_finite() && rad > 0.0 && a.is_finite() && b.is_finite() && b >= a);
    closed(out)
}

/// `spans` with each stretch no span covers filled, at the larger radius
/// of the spans that meet it from below and from above.
pub(super) fn closed(mut spans: Vec<Span>) -> Vec<Span> {
    let mut fill = Vec::new();
    for (a, b) in uncovered(&spans) {
        let below = spans.iter().filter(|s| (s.0.1 - a).abs() <= 1e-9).map(|s| s.1).fold(0.0, f64::max);
        let above = spans.iter().filter(|s| (s.0.0 - b).abs() <= 1e-9).map(|s| s.1).fold(0.0, f64::max);
        fill.push(((a, b), below.max(above), "body"));
    }
    spans.extend(fill);
    spans
}

/// The stretches of `[0, top]` that no span of `spans` covers, `top` the
/// highest span end. Empty is the gap-free column.
pub(super) fn uncovered(spans: &[Span]) -> Vec<(f64, f64)> {
    let mut iv: Vec<(f64, f64)> = spans.iter().map(|s| s.0).collect();
    iv.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut gaps = Vec::new();
    let mut reach = 0.0f64;
    for (a, b) in iv {
        if a > reach + 1e-9 {
            gaps.push((reach, a));
        }
        reach = reach.max(b);
    }
    gaps
}

/// The parallelogram the axis stretch `[a, b]` along `up` sweeps from
/// `p` to `q` under one held pose, as its four corners in order.
fn sheet(p: Point3, q: Point3, up: Point3, (a, b): (f64, f64)) -> [Point3; 4] {
    [add(p, scale(up, a)), add(p, scale(up, b)), add(q, scale(up, b)), add(q, scale(up, a))]
}

/// The distance from the facet `f` to the parallelogram `c`: exact for
/// two convex flat pieces, as the least of each piece's edges against the
/// other (an edge pierces the other where they cross).
fn sheet_to(c: &[Point3; 4], f: &Triangle) -> f64 {
    let halves = [Triangle::new(c[0], c[1], c[2]), Triangle::new(c[0], c[2], c[3])];
    let mut best = f64::INFINITY;
    for k in 0..4 {
        best = best.min(seg_tri(c[k], c[(k + 1) % 4], f));
    }
    for (u, v) in [(f.a, f.b), (f.b, f.c), (f.c, f.a)] {
        for h in &halves {
            best = best.min(seg_tri(u, v, h));
        }
    }
    best
}

/// The first shortfall of the sheet `c` against the facets (each with its
/// box): the distance of a facet that comes nearer than `need`, or `None`
/// when none does. With `join` - the same span's sheet at the pass's
/// station and the blend charge - a facet may come as near as it stands
/// to the join (plus the charge), never nearer: the exception is each
/// facet's own, so a facet the join stands clear of is read at the full
/// `need`. Facets whose boxes stay `need` off are skipped. Non-finite
/// input reads 0: it fails closed.
pub(super) fn short(c: &[Point3; 4], model: (&[Triangle], &[[f64; 6]]), need: f64, join: Option<(&[Point3; 4], f64)>) -> Option<f64> {
    let reach = need + 1e-6;
    if !(c.iter().all(|v| v.is_finite()) && reach.is_finite()) {
        return Some(0.0);
    }
    let lo = |f: fn(&Point3) -> f64| c.iter().map(f).fold(f64::INFINITY, f64::min) - reach;
    let hi = |f: fn(&Point3) -> f64| c.iter().map(f).fold(f64::NEG_INFINITY, f64::max) + reach;
    let (x0, x1, y0, y1, z0, z1) = (lo(|v| v.x), hi(|v| v.x), lo(|v| v.y), hi(|v| v.y), lo(|v| v.z), hi(|v| v.z));
    for (f, bx) in model.0.iter().zip(model.1) {
        if x1 < bx[0] || x0 > bx[3] || y1 < bx[1] || y0 > bx[4] || z1 < bx[2] || z0 > bx[5] {
            continue;
        }
        let d = sheet_to(c, f);
        let allowed = match join {
            Some((j, pad)) => need.min(sheet_to(j, f) - 1e-9 + pad),
            None => need,
        };
        if d.is_nan() || d < allowed {
            return Some(d);
        }
    }
    None
}

impl Plan<'_> {
    /// The tool-column read of a lead. `chain` is the lead's ball centres
    /// in the order the tool runs them, with the pose it holds at each:
    /// on a lead-in the point the plunge comes from, then the circle; on
    /// a lead-out the join, the circle, then the point the lift rises to.
    /// Every step between two of them is read as the tool sweeps it, not
    /// only at its ends: each span of [`spans`] (the ball's reach taken at
    /// the step's lower end) keeps its radius, less the oracle's float
    /// allowance, off the part over the whole parallelogram its axis
    /// stretch sweeps under one pose. A step whose ends hold different
    /// poses (the controller blends them, `pose_at`) is cut into pieces,
    /// each read under the pose at its start and charged the farthest any
    /// point of the span moves as the pose blends on to the piece's end
    /// (its length from the tip times the poses' chord), the pieces as
    /// many as keep that charge within the chord tolerance. On a step that
    /// ends on `join`, the pass's station, a facet may come as near as the
    /// join itself stands to it, never nearer; every other facet is read at
    /// the full radius.
    pub(super) fn column(&self, chain: &[(Point3, [f64; 3])], top: Point3, join: Point3) -> Result<(), String> {
        let hop = self.rho(top);
        let r = self.r;
        for w in chain.windows(2) {
            let ((c0, p0), (c1, p1)) = (w[0], w[1]);
            let rho = self.rho(c0).min(self.rho(c1));
            let sp = spans(r, self.g - r, self.cutter, hop - rho);
            let reach = r + sp.iter().map(|x| x.0.0.abs().max(x.0.1.abs())).fold(0.0, f64::max);
            let turn = norm(sub(pt(p1), pt(p0)));
            let k = if turn > 0.0 { ((reach * turn / self.tol.max(1e-3)).ceil()).clamp(1.0, 4096.0) as usize } else { 1 };
            let (t0, t1) = (add(c0, scale(pt(p0), -r)), add(c1, scale(pt(p1), -r)));
            for j in 0..k {
                let (u0, u1) = (j as f64 / k as f64, (j + 1) as f64 / k as f64);
                let (Some(q0), Some(q1)) = (pose_at(p0, p1, u0), pose_at(p0, p1, u1)) else {
                    return Err("the tool turns its pose half round beside the lead".into());
                };
                let up = pt(q0);
                let along = |u: f64| add(add(t0, scale(sub(t1, t0), u)), scale(up, r));
                let (a, b) = (along(u0), along(u1));
                let drift = norm(sub(pt(q1), up));
                for &(span, rad, what) in &sp {
                    let pad = (r + span.0.abs().max(span.1.abs())) * drift;
                    let need = rad - TOUCH + pad;
                    // The join's own stretch, read under the same held pose `up` as the piece.
                    let at_join = sheet(join, join, up, span);
                    let near = (c0 == join || c1 == join).then_some((&at_join, pad));
                    if let Some(got) = short(&sheet(a, b, up, span), self.model, need, near) {
                        return Err(format!(
                            "the tool's {what} above it comes {:.4} mm from the part at R {rho:.3} mm, inside its \
                             {rad:.3} mm radius - a face overhangs the lead{}",
                            got.max(0.0),
                            self.grown.replacen("ball", what, 1)
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

fn sub(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn norm(a: Point3) -> f64 {
    a.dot(a).sqrt()
}
