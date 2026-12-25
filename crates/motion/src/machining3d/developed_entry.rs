//! The wrap ladder's entry read at the level's own radius (#7479 slice
//! B). The rotary wrap develops the bar onto a sheet whose `s` is arc
//! length on `rho_ref`, the stock's outer radius; a level whose tool tip
//! stands on radius `z` is shorter around there by `k = z / rho_ref`. An
//! angle the user states is a true angle at the tool tip, so before each
//! level's descent its ramp and helix angles are mapped onto the sheet by
//! `tan a' = k tan a`: never steeper in the world than stated, at the tip
//! (the ball centre, farther out, is shallower still) and at every point
//! of the motion - a run around the bar climbs `tan a' / k = tan a`, a run
//! along the axis `tan a' <= tan a`. Off the wrap, or with only the plunge
//! asked, the params pass through untouched. A helix stated by its pitch
//! (a drop per turn, no angle) is not mapped.
//!
//! Provenance: arc length on a cylinder (s = rho theta), from elementary
//! geometry; composed on this codebase's own entry laws. No vendor
//! material.

use super::hsm::Seam;
use super::params::{Entry3D, Pocket3DParams};
use crate::cl::PathBuilder;

/// Does the op ask an entry motion other than the axial plunge - at the
/// first level or at a level change?
pub(super) fn asked(p: &Pocket3DParams) -> bool {
    p.entry != Entry3D::Plunge || p.links.transition.is_some_and(|e| e != Entry3D::Plunge)
}

/// The least `k` read: a level at (or below) the axis takes a near-flat
/// angle there, which no zig-zag or helix fits, so it falls back named.
const K_FLOOR: f64 = 1e-6;

/// The wrap's `k` at the level plane `z` (the tool tip's radius): the
/// true length of one developed millimetre around the bar there, capped
/// at 1 so a run along the axis (never shrunk) is never read steeper
/// either. `None` off the wrap or on a degenerate sheet.
fn shrink(seam: Option<&Seam>, z: f64) -> Option<f64> {
    let rho_ref = seam?.period / std::f64::consts::TAU;
    let k = z / rho_ref;
    let k = if k.is_finite() { k.clamp(K_FLOOR, 1.0) } else { K_FLOOR };
    (rho_ref.is_finite() && rho_ref > 0.0).then_some(k)
}

/// `atan(f tan a)` in degrees, for an angle in (0, 90); `a` itself, to
/// the bit, where `f` shrinks nothing. Out of range (or NaN) it is `a`
/// too, never asserted: `Links::validate` reads the links' own ramp angle
/// only where a link ramps, so a stored one past 90 can reach here.
fn scaled(a: f64, f: f64) -> f64 {
    if f >= 1.0 {
        return a;
    }
    let t = (a.to_radians().tan() * f).atan().to_degrees();
    if t.is_finite() && t > 0.0 { t } else { a }
}

/// The level's params with its entry angles read at the level's radius
/// (see the module). Pass-through unless on the wrap with an entry asked.
pub(super) fn level_params(mut p: Pocket3DParams, seam: Option<&Seam>, z: f64) -> Pocket3DParams {
    if !asked(&p) {
        return p;
    }
    let Some(k) = shrink(seam, z) else { return p };
    let ap = &mut p.links.approach;
    // A Ramp with no stated angle is one chord from wherever the last
    // level ended - on a bar nearly vertical: it zig-zags at the level
    // link's ramp angle instead.
    if ap.ramp_angle <= 0.0 && p.entry == Entry3D::Ramp {
        ap.ramp_angle = p.links.ramp_angle;
    }
    if ap.ramp_angle > 0.0 {
        ap.ramp_angle = scaled(ap.ramp_angle, k);
    }
    if p.links.ramp_angle > 0.0 {
        p.links.ramp_angle = scaled(p.links.ramp_angle, k);
    }
    // A developed circle is a world ellipse with semi-axes h and h k; the
    // helix falls uniformly in developed length, so where it runs around
    // the bar its slope is tan a' / k: mapped like the ramp, never steeper
    // anywhere on the turn (not only on average).
    if ap.helix_angle > 0.0 {
        ap.helix_angle = scaled(ap.helix_angle, k);
    }
    p
}

/// The letter a level is named by: R on the wrap (the plane is a radius),
/// Z elsewhere.
pub(super) fn letter(seam: Option<&Seam>) -> char {
    if seam.is_some() { 'R' } else { 'Z' }
}

/// Name the level on every note its descent stated since `mark`, on the
/// wrap with an entry asked; each level that falls back then says so.
pub(super) fn name_level(b: &mut PathBuilder, mark: usize, seam: Option<&Seam>, p: &Pocket3DParams, z: f64) {
    if seam.is_some() && asked(p) {
        b.tag_notes_since(mark, &format!("level R {z:.3}: "));
    }
}

#[cfg(test)]
#[path = "developed_entry_tests.rs"]
mod tests;
