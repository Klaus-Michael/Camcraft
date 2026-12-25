//! #6717: the 3D mouse cap's axes into the 3D view's motion. Pure and
//! tested without a device: the six raw axes in the order the device
//! reports them (X, Y, Z, then Rx, Ry, Rz - the kit's `Report` order),
//! the per-axis invert, the roll switch and the overall speed go in; the
//! camera moves and the answer says whether it moved, so the shell can
//! keep repainting while the cap is deflected.
//!
//! The mapping (issue #6717's spec, for CamCraft's Z-up camera; every
//! sign has its per-axis invert in the settings). The directions below
//! are the base mapping, with no axis inverted. The shipped default
//! (`DEFAULT_SPACE_MOUSE_INVERT`) inverts X, Y and Z, so a new user
//! gets the opposite of the base pan and zoom: push right pans left
//! (the model follows the cap), push in zooms out, push down pans up.
//! Rx, Ry and Rz are not inverted by default. The tests pin both the
//! base and the default.
//!
//! - X (push left/right), + = right: pan sideways, the view follows the
//!   cap (push right and the camera strafes right, the model slides left).
//! - Y (push in / pull out), + = towards the user: zoom; push in (away)
//!   zooms in, at the same 1.5-per-second rate SolidCraft uses, converted
//!   to Camcraft's wheel-step `zoom`.
//! - Z (push up/down), + = down (the kit's `Axes` convention): pan
//!   vertically, the view follows the cap (push down and the camera moves
//!   down), agreeing with X.
//! - Rx (tilt), + = the cap's top away from you: orbit up (the eye rises
//!   over the model).
//! - Rz (twist), + = clockwise seen from above: orbit yaw, the model
//!   turns the way the cap is turned.
//! - Ry (roll): spins the view about the line of sight at ~2 rad/s when
//!   the settings' roll switch is on (the default); off, it moves nothing.
//!
//! Provenance: the dead zone (20 of 350 raw), the pan and turn rates and
//! the zoom rate are SolidCraft's (`crates/ui-egui/src/space_mouse.rs`
//! `normalized` and `navigation.rs` `device_camera`, MIT OR Apache-2.0
//! at the pinned rev feb7a6ceaafe); the axis-to-camera mapping is
//! CamCraft's own.
//!
//! Gate map: unit tests below (no device, no window); the shell hook is
//! `space_mouse::update`.

use crate::viewport::Camera;

/// A raw value this close to rest reads as rest: the small dead zone
/// that avoids drift at rest (SolidCraft's own number, of a ±350 cap).
const DEAD_RAW: f64 = 20.0;
/// The raw span from the dead zone's edge to full deflection: 350 = 20 +
/// 330, SolidCraft's own numbers.
const SPAN_RAW: f64 = 330.0;
/// Pan at full deflection, in Camcraft pan-pixels per second: 0.6
/// viewport heights per second (SolidCraft's `device_camera`) in units
/// of `Camera::pan`, where 1 px moves the target `dist * 0.0015` world
/// units and the view is `2 * dist * tan(30deg)` world units tall (the
/// trace eye geometry's `TAN_HALF_FOV`); `dist` cancels.
const PAN_PX_PER_S: f32 = 0.6 * 2.0 * 0.577_350_26 / 0.0015;
/// Orbit at full deflection, in Camcraft orbit-pixels per second: about
/// 2 rad/s (SolidCraft's turn rate) at `Camera::orbit`'s 0.01 rad/px.
const ORBIT_PX_PER_S: f32 = 200.0;
/// Roll at full deflection, in radians per second about the line of
/// sight: the same ~2 rad/s pace as orbit, and SolidCraft's own roll
/// rate (its `device_camera` free-orbit path rolls at 2.0 rad/s).
const ROLL_RAD_PER_S: f32 = 2.0;
/// The zoom rate at full deflection, per second: the multiplicative
/// factor SolidCraft's `device_camera` uses (1.5 e-folds per second),
/// converted to wheel steps below (`Camera::zoom`'s factor is
/// 1 - 0.1 * steps, so steps = 10 * (1 - factor)).
const ZOOM_RATE: f32 = 1.5;
/// The longest frame gap one application of motion may span: a stall or
/// a first frame after idle moves the view only this much, never a jump.
const DT_MAX: f32 = 0.05;
/// The overall speed's bounds, clamped again here as at every use.
const SPEED_MIN: f32 = 0.1;
const SPEED_MAX: f32 = 5.0;

/// One raw axis past the dead zone, as a fraction of full deflection in
/// -1..=1 (SolidCraft's `normalized`: rest reads as rest, past the
/// declared full scale the fraction stops growing).
#[must_use]
pub(crate) fn normalized(value: i16) -> f64 {
    let v = f64::from(value);
    if v.abs() <= DEAD_RAW {
        0.0
    } else {
        v.signum() * ((v.abs() - DEAD_RAW) / SPAN_RAW).min(1.0)
    }
}

/// Whether any of the six axes is past the dead zone: the cap is being
/// moved and the view should keep repainting.
#[must_use]
pub(crate) fn moving(axes: &[i16; 6]) -> bool {
    axes.iter().any(|&v| normalized(v) != 0.0)
}

/// Move the camera by one frame of the cap's deflection. `invert` flips
/// an axis's direction (the settings' six checkboxes), `roll` is the
/// settings' roll switch (off: the cap's Ry moves nothing, as in every
/// build before #6717's roll), `speed` scales every axis (clamped to its
/// bounds), `dt` is the seconds since the last application (clamped to
/// `(0, DT_MAX]`). True when the view moved.
pub(crate) fn apply(cam: &mut Camera, axes: &[i16; 6], invert: &[bool; 6], roll: bool, speed: f32, dt: f32) -> bool {
    if dt <= 0.0 || !dt.is_finite() {
        return false;
    }
    let dt = dt.min(DT_MAX);
    let speed = speed.clamp(SPEED_MIN, SPEED_MAX);
    let axis = |i: usize| {
        let v = normalized(axes[i]) * f64::from(speed);
        if invert.get(i).copied().unwrap_or(false) {
            -v
        } else {
            v
        }
    };
    let (x, y, z, rx, ry, rz) = (axis(0), axis(1), axis(2), axis(3), axis(4), axis(5));
    let mut moved = false;
    // Pan: the base mapping follows the cap - push right and the camera
    // strafes right (the model slides left), push down and it moves down.
    // `pan` moves the target against `right` for its dx and with `up` for
    // its dy, and Z's + is down, so both X and Z carry a minus here; the
    // settings' invert flips either axis from this base, and the shipped
    // default inverts both.
    let (px, pz) = (-(x as f32) * PAN_PX_PER_S * dt, -(z as f32) * PAN_PX_PER_S * dt);
    if px != 0.0 || pz != 0.0 {
        cam.pan(px, pz);
        moved = true;
    }
    // Zoom: push in (Y's -) zooms in, at ZOOM_RATE e-folds per second.
    if y != 0.0 {
        let factor = (y * f64::from(ZOOM_RATE) * f64::from(dt)).exp();
        cam.zoom((10.0 * (1.0 - factor)) as f32);
        moved = true;
    }
    // Orbit: tilt (Rx) lifts the eye, twist (Rz) turns the model the way
    // the cap is turned.
    let (ox, oy) = (-(rz as f32) * ORBIT_PX_PER_S * dt, rx as f32 * ORBIT_PX_PER_S * dt);
    if ox != 0.0 || oy != 0.0 {
        cam.orbit(ox, oy);
        moved = true;
    }
    // Roll: the cap's Ry spins the view about the line of sight when the
    // settings' roll switch is on (the Fusion-style free roll); off, it
    // does nothing. The invert row flips it from the base, and the
    // shipped default leaves Ry uninverted.
    if roll && ry != 0.0 {
        cam.roll_by(ry as f32 * ROLL_RAD_PER_S * dt);
        moved = true;
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All axes at rest: nothing moves, on any speed.
    #[test]
    fn rest_moves_nothing() {
        let mut cam = Camera::default();
        let before = (cam.target, cam.yaw, cam.pitch, cam.roll, cam.dist);
        let axes = [0; 6];
        assert!(!moving(&axes));
        assert!(!apply(&mut cam, &axes, &[false; 6], false, 1.0, 1.0 / 60.0));
        assert_eq!((cam.target, cam.yaw, cam.pitch, cam.roll, cam.dist), before);
    }

    /// The dead zone: a raw value at or inside 20 reads as rest, 21 is
    /// past it, and full deflection is 350 (the kit's scale).
    #[test]
    fn the_dead_zone_is_twenty_of_three_hundred_fifty() {
        assert_eq!(normalized(20), 0.0);
        assert_eq!(normalized(-20), 0.0);
        assert!(normalized(21).abs() > 0.0);
        assert_eq!(normalized(350), 1.0);
        assert_eq!(normalized(-350), -1.0);
        // Past the declared scale the fraction stops growing.
        assert_eq!(normalized(i16::MAX), 1.0);
        assert!(moving(&[0, 0, 0, 0, 0, 30]));
        assert!(moving(&[0, 25, 0, 0, 0, 0]));
    }

    /// A non-positive or non-finite frame gap moves nothing (the first
    /// frame after idle, a stalled loop); a huge gap moves only DT_MAX's
    /// worth, never a jump.
    #[test]
    fn the_frame_gap_is_clamped() {
        let mut cam = Camera::default();
        let axes = [350, 0, 0, 0, 0, 0];
        assert!(!apply(&mut cam, &axes, &[false; 6], false, 1.0, 0.0));
        assert!(!apply(&mut cam, &axes, &[false; 6], false, 1.0, -1.0));
        assert!(!apply(&mut cam, &axes, &[false; 6], false, 1.0, f32::NAN));
        let mut a = Camera::default();
        let mut b = Camera::default();
        apply(&mut a, &axes, &[false; 6], false, 1.0, 10.0);
        apply(&mut b, &axes, &[false; 6], false, 1.0, DT_MAX);
        assert_eq!(a.target, b.target);
    }

    /// The view follows the cap: push right (X +) pans with a negative dx
    /// and push down (Z +, the kit's "Z down") with a negative dy, so the
    /// two axes agree (the grab-metaphor invert in the settings flips
    /// either). The expected pixels are the documented rate times the
    /// frame gap.
    #[test]
    fn the_view_follows_the_cap() {
        let want = PAN_PX_PER_S * DT_MAX;
        let mut right = Camera::default();
        apply(&mut right, &[350, 0, 0, 0, 0, 0], &[false; 6], false, 1.0, DT_MAX);
        let mut direct = Camera::default();
        direct.pan(-want, 0.0);
        assert_eq!(right.target, direct.target, "X + pans -dx (view right)");
        let mut down = Camera::default();
        apply(&mut down, &[0, 0, 350, 0, 0, 0], &[false; 6], false, 1.0, DT_MAX);
        let mut direct = Camera::default();
        direct.pan(0.0, -want);
        assert_eq!(down.target, direct.target, "Z + (down) pans -dy (view down)");
    }

    /// Push in (Y -, away from the user) zooms in: the distance shrinks.
    /// Pull out (Y +) zooms out from there.
    #[test]
    fn push_in_zooms_in() {
        let mut cam = Camera::default();
        let d0 = cam.dist;
        apply(&mut cam, &[0, -350, 0, 0, 0, 0], &[false; 6], false, 1.0, DT_MAX);
        assert!(cam.dist < d0, "push in zooms in: {} -> {}", d0, cam.dist);
        let d1 = cam.dist;
        apply(&mut cam, &[0, 350, 0, 0, 0, 0], &[false; 6], false, 1.0, DT_MAX);
        assert!(cam.dist > d1, "pull out zooms out: {} -> {}", d1, cam.dist);
    }

    /// Tilt (Rx +, the cap's top away) lifts the eye: `orbit`'s dy is
    /// positive. Twist (Rz +, clockwise from above) turns the model that
    /// way: `orbit`'s dx is negative (its yaw carries a minus).
    #[test]
    fn tilt_lifts_and_twist_turns() {
        let want = ORBIT_PX_PER_S * DT_MAX;
        let mut tilted = Camera::default();
        apply(&mut tilted, &[0, 0, 0, 350, 0, 0], &[false; 6], false, 1.0, DT_MAX);
        let mut direct = Camera::default();
        direct.orbit(0.0, want);
        assert_eq!((tilted.yaw, tilted.pitch), (direct.yaw, direct.pitch), "Rx + orbits +dy");
        let mut twisted = Camera::default();
        apply(&mut twisted, &[0, 0, 0, 0, 0, 350], &[false; 6], false, 1.0, DT_MAX);
        let mut direct = Camera::default();
        direct.orbit(-want, 0.0);
        assert_eq!((twisted.yaw, twisted.pitch), (direct.yaw, direct.pitch), "Rz + orbits -dx");
    }

    /// The invert flips one axis's direction and leaves the rest; the
    /// speed scales every axis.
    #[test]
    fn the_invert_flips_and_the_speed_scales() {
        let mut plain = Camera::default();
        let mut flipped = Camera::default();
        apply(&mut plain, &[350, 0, 0, 0, 0, 0], &[false; 6], false, 1.0, DT_MAX);
        apply(&mut flipped, &[350, 0, 0, 0, 0, 0], &[true, false, false, false, false, false], false, 1.0, DT_MAX);
        let mid = Camera::default();
        assert!(
            (plain.target[0] - mid.target[0]) * (flipped.target[0] - mid.target[0]) < 0.0
                || (plain.target[1] - mid.target[1]) * (flipped.target[1] - mid.target[1]) < 0.0,
            "the invert flips the pan"
        );
        let mut slow = Camera::default();
        let mut fast = Camera::default();
        apply(&mut slow, &[350, 0, 0, 0, 0, 0], &[false; 6], false, 0.5, DT_MAX);
        apply(&mut fast, &[350, 0, 0, 0, 0, 0], &[false; 6], false, 2.0, DT_MAX);
        let d = |c: &Camera| [c.target[0], c.target[1], c.target[2]];
        let (s, f) = (d(&slow), d(&fast));
        let n2 = |v: &[f64; 3]| v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        assert!(n2(&f) > n2(&s) && n2(&s) > 0.0, "the speed scales the pan");
    }

    /// The roll switch gates the cap's Ry: off, the axis moves nothing
    /// (the camera every build before #6717's roll had); on, Ry + spins
    /// the view at the documented rate, and the invert row flips it from
    /// that default.
    #[test]
    fn the_roll_switch_gates_the_cap_s_ry() {
        let ry = [0, 0, 0, 0, 350, 0];
        let mut off = Camera::default();
        assert!(!apply(&mut off, &ry, &[false; 6], false, 1.0, DT_MAX));
        assert_eq!(off.roll, 0.0, "off: the roll axis moves nothing");
        let mut on = Camera::default();
        assert!(apply(&mut on, &ry, &[false; 6], true, 1.0, DT_MAX), "on: the view moved");
        let want = f64::from(ROLL_RAD_PER_S * DT_MAX);
        assert!((on.roll - want).abs() < 1e-12, "Ry + rolls at the documented rate: {}", on.roll);
        let mut flipped = Camera::default();
        apply(&mut flipped, &ry, &[false, false, false, false, true, false], true, 1.0, DT_MAX);
        let tau = std::f64::consts::TAU;
        assert!(
            (flipped.roll - (tau - want)).abs() < 1e-9,
            "the invert flips the roll: {}",
            flipped.roll
        );
    }

    /// The shipped default inverts X, Y and Z and leaves the rotational
    /// axes alone: a new user's push right pans left (the model follows
    /// the cap), push in zooms out, push down pans up, and Ry rolls the
    /// same way as the base mapping. This pins what a new user gets,
    /// which the other tests (all on `[false; 6]` or their own list)
    /// do not.
    #[test]
    fn the_default_invert_flips_the_linear_axes() {
        use camcraft_app::prefs::DEFAULT_SPACE_MOUSE_INVERT;
        assert_eq!(DEFAULT_SPACE_MOUSE_INVERT, [true, true, true, false, false, false]);
        // X: the default pans the opposite way to the base mapping.
        let mut base = Camera::default();
        apply(&mut base, &[350, 0, 0, 0, 0, 0], &[false; 6], false, 1.0, DT_MAX);
        let mut default = Camera::default();
        apply(&mut default, &[350, 0, 0, 0, 0, 0], &DEFAULT_SPACE_MOUSE_INVERT, false, 1.0, DT_MAX);
        assert!(
            (base.target[0] - Camera::default().target[0]) * (default.target[0] - Camera::default().target[0]) < 0.0,
            "push right pans left under the default: {base:?} vs {default:?}"
        );
        // Y: push in zooms out under the default, in under the base.
        let d0 = Camera::default().dist;
        let mut base = Camera::default();
        apply(&mut base, &[0, -350, 0, 0, 0, 0], &[false; 6], false, 1.0, DT_MAX);
        assert!(base.dist < d0, "base: push in zooms in");
        let mut default = Camera::default();
        apply(&mut default, &[0, -350, 0, 0, 0, 0], &DEFAULT_SPACE_MOUSE_INVERT, false, 1.0, DT_MAX);
        assert!(default.dist > d0, "default: push in zooms out");
        // Z: push down pans up under the default.
        let mut base = Camera::default();
        apply(&mut base, &[0, 0, 350, 0, 0, 0], &[false; 6], false, 1.0, DT_MAX);
        let mut default = Camera::default();
        apply(&mut default, &[0, 0, 350, 0, 0, 0], &DEFAULT_SPACE_MOUSE_INVERT, false, 1.0, DT_MAX);
        assert!(
            (base.target[1] - Camera::default().target[1]) * (default.target[1] - Camera::default().target[1]) < 0.0,
            "push down pans up under the default"
        );
        // Ry: not inverted by default, so the roll matches the base.
        let mut base = Camera::default();
        apply(&mut base, &[0, 0, 0, 0, 350, 0], &[false; 6], true, 1.0, DT_MAX);
        let mut default = Camera::default();
        apply(&mut default, &[0, 0, 0, 0, 350, 0], &DEFAULT_SPACE_MOUSE_INVERT, true, 1.0, DT_MAX);
        assert_eq!(default.roll, base.roll, "Ry is not inverted by default");
    }

    /// The pan rate is SolidCraft's 0.6 viewport heights per second in
    /// Camcraft's pan units (the derivation lives on the constant).
    #[test]
    fn the_pan_rate_is_the_derived_one() {
        assert!((PAN_PX_PER_S - 461.9).abs() < 0.5, "PAN_PX_PER_S = {PAN_PX_PER_S}");
        assert_eq!(ORBIT_PX_PER_S, 200.0);
        assert_eq!(ROLL_RAD_PER_S, 2.0);
    }
}
