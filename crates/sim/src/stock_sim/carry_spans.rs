//! Interval arithmetic on the spans an exact carried read keeps (#1805):
//! a cylinder's span along one ray (upright, level or slanted, #5435),
//! and clip, join and subtract `(lo, hi)` intervals along it.
//! Provenance: plain interval subtraction; the line-cylinder quadratic.

use super::carry_exact::Frame;
use super::carry_history::Span;

pub(super) fn cylinder_span(frame: Frame, cx: f64, cy: f64, r: f64, x: f64, y: f64) -> Option<Span> {
    let (a, d) = frame.ray(x, y);
    if d[0] == 0.0 && d[1] == 0.0 {
        return ((a.x - cx).hypot(a.y - cy) <= r).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    if d[2] != 0.0 || (d[0] != 0.0 && d[1] != 0.0) {
        // A slanted ray (#5435): |a.xy + s d.xy - c| = r, a quadratic in s.
        let (px, py) = (a.x - cx, a.y - cy);
        let (qa, half_b) = (d[0] * d[0] + d[1] * d[1], px * d[0] + py * d[1]);
        let rest = half_b * half_b - qa * (px * px + py * py - r * r);
        if rest < 0.0 {
            return None;
        }
        let root = rest.sqrt();
        return Some(((-half_b - root) / qa, (-half_b + root) / qa));
    }
    let (perp, axis_a, axis_d) = if d[0] != 0.0 {
        (a.y - cy, a.x - cx, d[0])
    } else {
        (a.x - cx, a.y - cy, d[1])
    };
    let rest = r * r - perp * perp;
    if rest < 0.0 {
        return None;
    }
    let half = rest.sqrt();
    let (u, v) = ((-half - axis_a) / axis_d, (half - axis_a) / axis_d);
    Some((u.min(v), u.max(v)))
}

pub(super) fn intersect_with_span(spans: &[Span], bound: Span) -> Vec<Span> {
    spans
        .iter()
        .filter_map(|&(a, b)| {
            let (lo, hi) = (a.max(bound.0), b.min(bound.1));
            (lo < hi).then_some((lo, hi))
        })
        .collect()
}

pub(super) fn joined(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        if let Some(last) = out.last_mut()
            && span.0 <= last.1
        {
            last.1 = last.1.max(span.1);
        } else {
            out.push(span);
        }
    }
    out
}

pub(super) fn minus(spans: Vec<Span>, remove: Span) -> Vec<Span> {
    let mut out = Vec::new();
    for (lo, hi) in spans {
        if remove.1 <= lo || remove.0 >= hi {
            out.push((lo, hi));
            continue;
        }
        if remove.0 > lo {
            out.push((lo, remove.0));
        }
        if remove.1 < hi {
            out.push((remove.1, hi));
        }
    }
    out
}
