//! Turn a path about the machine's A (X) or B (Y) axis (#3011).
//!
//! Provenance: right-handed rotations about X and Y, the RS-274 A / B
//! sense that `pose.rs` composes (A tips +Z toward -Y, B toward +X).
//! Our own model; no vendor material consulted.
//!
//! The tool turns with the work: every move states the turned axis
//! (`Move::axis`, normalized by `pose.rs`), as a [`super::super::TiltedFrame`]
//! path does. An arc does not keep its plane meaningfully under a tilt,
//! so every arc is flattened to chords at `chord_tol` with exact
//! endpoints. The move count then changes, so the records that index
//! moves cannot follow: a canned cycle and a plasma statement are
//! refused, a compensated span is dropped with a note (its cutter-centre
//! moves still post, compensation in computer), as the tilted frame does.

use crate::geometry::Point3;

use super::super::moves::{circle_radius_noise, ArcMove, Move};
use super::super::path::Toolpath;
use super::{Rigid, TransformError, checked, map_breaks, map_path, refuse_records, sin_cos_deg};

/// The rotary axis to turn about: A turns about X, B about Y.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotaryAxis {
    A,
    B,
}

/// Turn the path by `angle_deg` about the `axis` line through `origin`.
/// A whole turn is the identity and keeps every record; any other angle
/// flattens the arcs at `chord_tol` (mm, positive) and states the
/// turned tool axis on each move. Refuses an arc when the bounded
/// subdivision or coordinate rounding cannot meet that tolerance.
pub fn rotate_about_axis(
    tp: &Toolpath,
    axis: RotaryAxis,
    origin: Point3,
    angle_deg: f64,
    chord_tol: f64,
) -> Result<Toolpath, TransformError> {
    if !angle_deg.is_finite() || !origin.is_finite() {
        return Err(TransformError::BadInput("the rotary transform"));
    }
    if !chord_tol.is_finite() || chord_tol <= 0.0 {
        return Err(TransformError::BadInput("the chord tolerance"));
    }
    refuse_records(tp)?;
    let (s, c) = sin_cos_deg(angle_deg);
    let m = match axis {
        RotaryAxis::A => [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
        RotaryAxis::B => [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
    };
    let o = [origin.x, origin.y, origin.z];
    let r = Rigid { m, t: Rigid::pivot_offset(&m, o, [0.0; 3]) };
    if r.keeps_up() {
        return map_path(tp, &r);
    }
    if !tp.cycles.is_empty() {
        return Err(TransformError::CannedCycleTilt);
    }
    if tp.plasma.is_some() {
        return Err(TransformError::PlasmaCut);
    }
    let mut moves = Vec::with_capacity(tp.moves.len());
    for m in &tp.moves {
        let Some(arc) = m.arc else {
            moves.push(r.straight(m, m.from, m.to)?);
            continue;
        };
        // Leave room for coordinate rounding. The sampler caps its count,
        // so its requested tolerance alone does not prove its actual error.
        let chords = m.segments3(chord_tol * 0.5);
        let curve_error = chord_error_bound(m, arc, chords.len());
        let last = chords.len().saturating_sub(1);
        for (i, (a, b)) in chords.into_iter().enumerate() {
            // The run's own endpoints, never a re-derived Z: the chain
            // into and out of the arc stays exact.
            let a = if i == 0 { m.from } else { a };
            let b = if i == last { m.to } else { b };
            let chord = r.straight(m, a, b)?;
            // Rotation preserves the curve error. Linear interpolation of
            // rounded endpoints adds at most their largest displacement.
            let rounding = distance(r.raw(a), chord.from).max(distance(r.raw(b), chord.to));
            let error = curve_error + rounding;
            if !error.is_finite() || error > chord_tol {
                return Err(TransformError::ArcChordTolerance);
            }
            // A standing tip still moves when the tool axis changes.
            if chord.from != chord.to || moves.last().and_then(|m| m.axis) != chord.axis {
                moves.push(chord);
            }
        }
    }
    let mut notes = tp.notes.clone();
    if !tp.comps.is_empty() {
        notes.push(
            "compensation: control compensation does not ride a tilt - this path posts its cutter-centre moves (in computer)"
                .into(),
        );
    }
    let breaks = map_breaks(tp, &r, &mut notes);
    checked(Toolpath { moves, notes, breaks, skipped: tp.skipped, lost: tp.lost.clone(), ..Toolpath::default() })
}

fn distance(a: Point3, b: Point3) -> f64 {
    (a.x - b.x).hypot(a.y - b.y).hypot(a.z - b.z)
}

/// The same circular/radius-ramp curve that `Move::segments3` samples.
/// The normal coordinate is linear, so it contributes no chord error.
fn chord_error_bound(m: &Move, arc: ArcMove, count: usize) -> f64 {
    let (au, av, _) = arc.plane.uvw(m.from);
    let (bu, bv, _) = arc.plane.uvw(m.to);
    let (cu, cv) = arc.plane.center_uv(arc.center);
    let ra = (au - cu).hypot(av - cv);
    let rb = (bu - cu).hypot(bv - cv);
    let start = (av - cv).atan2(au - cu);
    let end = (bv - cv).atan2(bu - cu);
    let sweep = if arc.ccw { end - start } else { start - end }.rem_euclid(std::f64::consts::TAU);
    // Treat a shared ray conservatively as a full turn, including when
    // the sampler falls back to a single chord for degenerate input.
    let sweep = if sweep == 0.0 { std::f64::consts::TAU } else { sweep };
    let step = sweep / count.max(1) as f64;
    if let Some(noise) = circle_radius_noise(ra, rb) {
        // One circle through float noise (#2520): its sagitta, plus the
        // noise by which each endpoint is off that circle.
        let s = (step * 0.25).sin();
        ra.max(rb) * (2.0 * s * s) + noise
    } else {
        // For radius linear in angle: |p''| <= hypot(r, 2*|dr/dtheta|).
        ra.max(rb).hypot(2.0 * (rb - ra).abs() / sweep) * step * step / 8.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::MoveKind;
    use crate::geo2d::Point2;

    fn bound(to: Point3, count: usize) -> f64 {
        let m = Move::new(MoveKind::Feed, Point3::new(5.0, 0.0, 0.0), to, Some(100.0)).with_arc(Point2::new(0.0, 0.0), true);
        let Some(arc) = m.arc else {
            panic!("the move has no arc");
        };
        chord_error_bound(&m, arc, count)
    }

    #[test]
    fn noise_radii_get_the_circle_bound_plus_the_noise() {
        // #2520: an end radius off by float steps is one circle, not a
        // spiral; its bound is the sagitta plus that noise.
        let on = Point3::new(5.0 * 0.8_f64.cos(), 5.0 * 0.8_f64.sin(), 0.0);
        let circle = bound(on, 7);
        let noisy = (1..64u64)
            .map(|i| Point3::new(f64::from_bits(on.x.to_bits() + i), on.y, 0.0))
            .find(|p| p.x.hypot(p.y) != 5.0);
        let Some(noisy) = noisy else {
            panic!("no float step changes the end radius");
        };
        let noise = (noisy.x.hypot(noisy.y) - 5.0).abs();
        assert!(noise > 0.0 && noise < 1e-14);
        let b = bound(noisy, 7);
        assert!(b >= circle && b <= circle + noise + 1e-15, "bound {b}, circle {circle}, noise {noise}");
        // A real ramp keeps the spiral bound.
        let ramp = bound(Point3::new(5.5 * 0.8_f64.cos(), 5.5 * 0.8_f64.sin(), 0.0), 7);
        let step: f64 = 0.8 / 7.0;
        assert!((ramp - 5.5_f64.hypot(2.0 * 0.5 / 0.8) * step * step / 8.0).abs() < 1e-12);
    }
}
