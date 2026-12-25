//! The measured gap of each B-rep edge of an import (#6594, owner decision
//! O4): a proved upper bound, for the budget of a ride on the exact edge.
//! It has two parts. The kernel proves how far the trims of the edge stand
//! from the edge's own curve. A face table does not keep that curve: it
//! keeps a line between the two vertices, or a circle from the angle of the
//! first vertex ([`EdgeKind`]). How far that stand-in can be from the curve
//! is the second part, so the sum is true for the curve that a ride follows.
//!
//! The kernel takes a part of the edge as proved as soon as its enclosure is
//! under the distance asked for, so the bound it gives is often near that
//! distance, whatever the gap is. A line or circle edge is thus asked again
//! at shorter distances, and the least proved bound counts.
//! Provenance: our own rule over `solidcore_ops::Body::edge_trim_gap_bound`;
//! the second part is the distance of the ends of two segments, or of two
//! arcs of one circle. No HSMWorks material was consulted.

use solidcore::Kernel;
use solidcore::curve::curve::{Curve as KernelCurve, CurveKind};
use solidcore::kernel::CancelToken;
use solidcore::topology::EdgeId;
use solidcore::topology::edgeuse::p1::face as face_of;
use solidcore_record::brep::{Brep, Curve, Edge};

use crate::P3;
use crate::brep_view::{EdgeKind, edge_kind};
use crate::thread_detect::vec3::{cross, dot, norm, sub};

/// The most edges of one record that [`measured_edge_gaps`] measures. A
/// record with more edges is not measured at all, so the time that the
/// import spends here has a bound (decision 6594-edge-gap).
pub const MEASURED_EDGES_MAX: usize = 2048;

/// The shortest distance (mm) the kernel is asked to prove: a hundredth of
/// the budget of an exact ride.
const FINE_MM: f64 = 1e-4;
/// How often the span between a proved and a refused distance is halved.
const HALVINGS: usize = 6;
/// The rounding of the sums below, as a part of the largest number in them
/// (some 4000 units in the last place).
const ROUNDING: f64 = 1e-12;

/// The measured gap (mm) of each edge of `record` to its faces, in record
/// order: at most this far is each point of the edge, as
/// [`crate::brep_view::edges_of`] gives it, from each of its faces. For an
/// edge that is no line or circle the gap is that of the edge's own curve.
/// `None` marks an edge that was not measured: a use of it holds no trim to
/// prove, a part of the bound is not proved, its tolerance is not a finite
/// positive number, the record has more than [`MEASURED_EDGES_MAX`] edges,
/// or `stop` was set. Never a sample and never a guess.
#[must_use]
pub fn measured_edge_gaps(record: &Brep, stop: &CancelToken) -> Vec<Option<f64>> {
    measured_edge_gaps_upto(record, stop, MEASURED_EDGES_MAX)
}

/// [`measured_edge_gaps`] with the edge limit `most`.
#[doc(hidden)]
#[must_use]
pub fn measured_edge_gaps_upto(record: &Brep, stop: &CancelToken, most: usize) -> Vec<Option<f64>> {
    let none = vec![None; record.edges.len()];
    if none.is_empty() || none.len() > most {
        return none;
    }
    let Ok((body, order)) = solidcore_ops::Body::from_record(record, true) else {
        return none;
    };
    let k = Kernel::default();
    let mut gaps = none.clone();
    for ((i, slot), e) in gaps.iter_mut().enumerate().zip(&record.edges) {
        if stop.is_cancelled() {
            return none;
        }
        if !(e.tolerance.is_finite() && e.tolerance > 0.0) {
            continue;
        }
        let view = edge_kind(record, e);
        let own = order.edges.get(i).and_then(|&id| own_part(&k, &body.kernel(), id, record, e, &view));
        let Some(own) = own else { continue };
        let ask = |within: f64| match body.edge_trim_gap_bound(&order, i, within) {
            Ok(Some(b)) if b.is_finite() && b >= 0.0 => Some(b),
            _ => None,
        };
        // Only a line or circle carries a ride.
        let proved = match view {
            EdgeKind::Line { .. } | EdgeKind::Circle { .. } => tightest(ask, e.tolerance, || stop.is_cancelled()),
            _ => ask(e.tolerance),
        };
        *slot = proved.map(|b| b + own).filter(|b| b.is_finite());
    }
    // The last edge can be the one that the stop cut short.
    if stop.is_cancelled() { none } else { gaps }
}

/// The least bound that `ask` proves, starting from the distance `first`.
/// `ask(d)` is a proved bound of at most `d`, or `None` when `d` is not
/// proved. A refusal never loosens what is already proved. At most
/// `2 + HALVINGS` questions.
fn tightest(ask: impl Fn(f64) -> Option<f64>, first: f64, stopped: impl Fn() -> bool) -> Option<f64> {
    let mut best = ask(first)?;
    if best <= FINE_MM {
        return Some(best);
    }
    if let Some(b) = ask(FINE_MM) {
        return Some(best.min(b));
    }
    let mut refused = FINE_MM;
    for _ in 0..HALVINGS {
        if best - refused <= FINE_MM || stopped() {
            break;
        }
        let d = 0.5 * (best + refused);
        match ask(d) {
            Some(b) => best = best.min(b),
            None => refused = d,
        }
    }
    Some(best)
}

/// The second part of the gap: how far `view` can be from the kernel's curve
/// of the edge `id`, the one its proof is about. `None` when the kernel has
/// no trim for a use of the edge (its proof then says nothing of that face),
/// or when the two are not compared.
fn own_part(k: &Kernel, b: &solidcore::Brep, id: EdgeId, record: &Brep, e: &Edge, view: &EdgeKind) -> Option<f64> {
    let edge = b.edge(id).ok()?;
    // Each use of the record is two in the kernel, one for each side of the
    // face, and one of the two holds the trim. Any other count is not judged.
    let mut held = 0_usize;
    for &u in &edge.edgeuses {
        if b.edgeuse(u).ok()?.uv_trim_curve.is_some() && face_of(b, u).ok()?.is_some() {
            held += 1;
        }
    }
    if e.uses.is_empty() || held != e.uses.len() {
        return None;
    }
    let curve = edge.curve.as_ref()?;
    let [t0, t1] = [edge.interval.min(), edge.interval.max()];
    let off = stand_in(k, curve, [t0, t1], &e.curve, view)?;
    // The view was read within these tolerances: more is no stand-in.
    let reach = e.vertices.iter().try_fold(e.tolerance, |m, &v| {
        let v = record.vertices.get(usize::try_from(v).ok()?)?;
        Some(m.max(v.tolerance))
    })?;
    (off <= 2.0 * reach).then_some(off)
}

/// The largest distance of a point of `view` from `curve` over `[t0, t1]`.
/// 0 for an edge that is no line or circle: nothing stands in for its curve.
fn stand_in(k: &Kernel, curve: &KernelCurve, [t0, t1]: [f64; 2], label: &Curve, view: &EdgeKind) -> Option<f64> {
    let at = |t: f64| curve.evaluate_point(k, t).ok().map(|p| [p.x, p.y, p.z]);
    let (off, size) = match (view, curve.kind(), label) {
        (EdgeKind::Other | EdgeKind::Unread, _, _) => return Some(0.0),
        (EdgeKind::Line { start, end }, CurveKind::Line(_), _) => {
            // Both run evenly from end to end, so no point between the ends
            // is farther off than an end.
            let (p0, p1) = (at(t0)?, at(t1)?);
            (norm(sub(p0, *start)).max(norm(sub(p1, *end))), size_of(&[p0, p1, *start, *end]))
        }
        // The kernel keeps a circle only when it proved the edge's curve on
        // the label's circle; the view has that centre, plane and radius.
        (EdgeKind::Circle { center, axis, x_axis, radius, start, sweep }, CurveKind::Ellipse(_), Curve::Circle { frame, .. }) => {
            let y = cross(*axis, *x_axis);
            let frames = radius * (norm(sub(frame.x_axis, *x_axis)) + norm(sub(frame.y_axis, y)));
            let angle = |p: P3| {
                let q = sub(p, *center);
                dot(q, y).atan2(dot(q, *x_axis))
            };
            let angles = [angle(at(t0)?), angle(at(0.5 * (t0 + t1))?), angle(at(t1)?)];
            (frames + radius * past_ends(angles, *start, *sweep), size_of(&[*center]) + radius)
        }
        _ => return None,
    };
    let b = off + ROUNDING * (1.0 + size);
    b.is_finite().then_some(b)
}

/// How far (radians) the arc from `start` over `sweep` runs past an end of
/// the arc through the angles `[a0, middle, a1]`, both anticlockwise on one
/// circle. A whole turn has no ends to pass, only a turn that is not whole.
fn past_ends([a0, middle, a1]: [f64; 3], start: f64, sweep: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    let turn = (middle - a0).rem_euclid(tau) + (a1 - middle).rem_euclid(tau);
    if sweep >= tau {
        return (tau - turn).abs();
    }
    let first = (a0 - start + std::f64::consts::PI).rem_euclid(tau) - std::f64::consts::PI;
    first.abs().max((first + turn - sweep).abs())
}

fn size_of(points: &[P3]) -> f64 {
    points.iter().flatten().fold(0.0, |m, c| m.max(c.abs()))
}

#[cfg(test)]
#[path = "step_edge_measure_tests.rs"]
mod tests;
