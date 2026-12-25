//! Post-conditions of the thread plug (#6374 S5, plan 6.6): the result is
//! closed and consistently wound, no new vertex lies inside a bore, each
//! kept facet is bit-identical, the bounding box holds, the volume changes by
//! the analytic net amount, and no new facet crosses another one. Provenance: Pappus' centroid theorem
//! for a screw-symmetric solid between two planes square to its axis.

use std::f64::consts::TAU;

use super::loops::Thr;
use super::topo::{bounds, is_closed, signed_volume};
use super::{PlugCause, PlugError, PlugOptions, Plugged, PLUG_BOUNDS_TOL_MM, PLUG_MIN_FACET_AREA_MM2, PLUG_VOLUME_REL_TOL};
use crate::geometry::{Point3, Triangle};

/// The integral of r * f(r) from `a` to `b`, with f linear: f(c) = f0 and
/// slope g.
fn moment(f0: f64, g: f64, c: f64, a: f64, b: f64) -> f64 {
    (f0 - g * c) * (b * b - a * a) / 2.0 + g * (b * b * b - a * a * a) / 3.0
}

/// The analytic net volume that one thread's plug adds: the groove outside
/// the bore radius is filled, the crest inside it is cut away. Per pitch,
/// the open axial width is P - crest at the crest radius and the root width
/// at the root radius, linear between (straight flanks); averaged over a
/// full turn this is exact between two end planes square to the axis.
pub fn expected_volume_change(t: &super::PlugThread) -> f64 {
    let (rc, rr, rb, p) = (t.crest_radius, t.root_radius, t.bore_radius, t.pitch);
    let len = t.top - t.bottom;
    let f0 = p - t.crest_width;
    let g = (t.root_width - f0) / (rr - rc);
    if rb >= rc {
        let fill = moment(f0, g, rc, rb, rr);
        let cut = p * (rb * rb - rc * rc) / 2.0 - moment(f0, g, rc, rc, rb);
        TAU * len / p * (fill - cut)
    } else {
        TAU * len / p * moment(f0, g, rc, rc, rr) + std::f64::consts::PI * (rc * rc - rb * rb) * len
    }
}

/// The volume window of a set: the relative part, plus a shell of the chord
/// over each thread zone (each faceted surface lies within one chord of its
/// true surface).
pub fn volume_window(expected: f64, set: &[&super::PlugThread], chord_mm: f64) -> f64 {
    let shell: f64 = set.iter().map(|t| TAU * t.root_radius * (t.top - t.bottom) * chord_mm).sum();
    PLUG_VOLUME_REL_TOL * expected.abs() + shell
}

pub(crate) fn post(original: &[Triangle], set: &[Thr<'_>], built: &Plugged, opts: PlugOptions) -> Result<(), PlugError> {
    let first = set.first().map(|t| t.t.id);
    let fail = |cause: PlugCause| PlugError { thread: first, cause };
    if !is_closed(&built.facets) {
        return Err(fail(PlugCause::PostNotClosed));
    }
    let mut kept = 0usize;
    for (i, m) in built.map.iter().enumerate() {
        if let Some(j) = m {
            kept += 1;
            if built.facets.get(*j) != original.get(i) {
                return Err(fail(PlugCause::PostLocality));
            }
        }
    }
    if built.map.len() != original.len() || kept > built.facets.len() {
        return Err(fail(PlugCause::PostLocality));
    }
    // The map is one to one onto the first `kept` facets, in order.
    if !built.map.iter().flatten().enumerate().all(|(k, &j)| k == j) {
        return Err(fail(PlugCause::PostLocality));
    }
    for t in &built.facets[kept..] {
        let n = (t.b - t.a).cross(t.c - t.a);
        if n.dot(n).sqrt() <= 2.0 * PLUG_MIN_FACET_AREA_MM2 {
            return Err(fail(PlugCause::PostDegenerate));
        }
        for p in [t.a, t.b, t.c] {
            for th in set {
                let (s, r) = th.sr(p);
                let inside_extent = s >= th.t.bottom - opts.chord_mm && s <= th.t.top + opts.chord_mm;
                if inside_extent && r < th.t.bore_radius - opts.chord_mm {
                    return Err(PlugError::of(th.t.id, PlugCause::PostRadius));
                }
            }
        }
    }
    let (Some((lo0, hi0)), Some((lo1, hi1))) = (bounds(original), bounds(&built.facets)) else {
        return Err(fail(PlugCause::PostBounds));
    };
    let moved = [lo0.x - lo1.x, lo0.y - lo1.y, lo0.z - lo1.z, hi0.x - hi1.x, hi0.y - hi1.y, hi0.z - hi1.z];
    if moved.iter().any(|d| d.abs() > PLUG_BOUNDS_TOL_MM) {
        return Err(fail(PlugCause::PostBounds));
    }
    let o = Point3::new((lo0.x + hi0.x) / 2.0, (lo0.y + hi0.y) / 2.0, (lo0.z + hi0.z) / 2.0);
    let got = signed_volume(&built.facets, o) - signed_volume(original, o);
    let threads: Vec<&super::PlugThread> = set.iter().map(|t| t.t).collect();
    let expected: f64 = threads.iter().map(|t| expected_volume_change(t)).sum();
    let window = volume_window(expected, &threads, opts.chord_mm);
    // A non-finite number would make the comparison false: refuse it.
    if !(got.is_finite() && expected.is_finite() && window.is_finite()) || (got - expected).abs() > window {
        return Err(fail(PlugCause::PostVolume { expected, got }));
    }
    let plugs: Vec<super::PlugThread> = set.iter().map(|t| t.t.clone()).collect();
    if let Some(id) = super::crossing::crossing(&plugs, &built.facets[kept..], &built.facets) {
        return Err(PlugError::of(id, PlugCause::PostCrossing));
    }
    Ok(())
}
