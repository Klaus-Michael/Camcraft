//! The mouse wheel settings of Settings > Navigation (#7558), stored as one
//! `wheel` object in `prefs.json`. Split from `prefs.rs` along the domain
//! seam for the 400-line law.
//!
//! Provenance: our own design (docs/decisions/7558-wheel-and-key-moves.md). No vendor material consulted.

use serde::{Deserialize, Serialize};

/// The four wheel settings. A missing key reads its default.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct WheelPrefs {
    /// Flip the zoom direction of the wheel, pinch and drag zoom.
    pub zoom_reverse: bool,
    /// Zoom about the cursor (on) or the view centre (off).
    pub zoom_to_cursor: bool,
    /// Wheel notch multiplier, 0.25 to 4.0.
    pub wheel_zoom_speed: f32,
    /// Spread each wheel notch over later frames (on).
    pub smooth_wheel_zoom: bool,
}

impl Default for WheelPrefs {
    fn default() -> Self {
        Self { zoom_reverse: false, zoom_to_cursor: true, wheel_zoom_speed: 1.0, smooth_wheel_zoom: true }
    }
}

impl WheelPrefs {
    /// True when all four values are the defaults. The file then holds no `wheel` key.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// The same settings with the speed clamped to 0.25 to 4.0.
    pub fn clamped(self) -> Self {
        Self { wheel_zoom_speed: clamp_wheel_speed(self.wheel_zoom_speed), ..self }
    }
}

/// Clamp a wheel speed to 0.25 to 4.0. NaN gives 1.0.
pub fn clamp_wheel_speed(speed: f32) -> f32 {
    if speed.is_nan() { 1.0 } else { speed.clamp(0.25, 4.0) }
}
