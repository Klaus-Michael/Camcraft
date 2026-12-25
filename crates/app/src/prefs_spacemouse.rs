//! #6717: the 3D mouse (3Dconnexion SpaceMouse) choices of the prefs
//! file - the on/off switch, the roll switch, the overall speed and the
//! per-axis invert - split out of `prefs` to keep that file under the
//! 400-line rule. The four keys are written only away from their
//! defaults (enabled false, roll off, speed not 1, an axis inverted
//! differently from [`DEFAULT_SPACE_MOUSE_INVERT`]); absent reads as
//! on, roll on, 1 and [`DEFAULT_SPACE_MOUSE_INVERT`].
//! Provenance: our own design, specced from issue #6717.

/// The default per-axis invert, in the device's axis order (X, Y, Z, Rx,
/// Ry, Rz): X (left and right), Y (front and back - in and out) and Z
/// (up and down) are inverted by default; the rotational axes are not.
pub const DEFAULT_SPACE_MOUSE_INVERT: [bool; 6] = [true, true, true, false, false, false];

/// The four 3D mouse keys as the file carries them, from the current
/// choices: each key is written only away from its default, so a default
/// choice adds no key and an older build ignores the file.
#[must_use]
pub(super) fn to_disk(
    enabled: bool,
    roll: bool,
    speed: f32,
    invert: &[bool; 6],
) -> (Option<bool>, Option<bool>, Option<f32>, Option<Vec<bool>>) {
    let enabled = (!enabled).then_some(false);
    let roll = (!roll).then_some(false);
    let speed = (speed.is_finite() && speed != 1.0).then_some(speed);
    let invert = (*invert != DEFAULT_SPACE_MOUSE_INVERT).then(|| invert.to_vec());
    (enabled, roll, speed, invert)
}

/// The four 3D mouse keys as the file states them, into the current
/// choices. A speed that is not a positive number, or an invert list
/// that is not six axes, falls back to its default and names the reason
/// in `notes`; the rest of the file stands (one bad key does not refuse
/// the file).
pub(super) fn from_disk(
    enabled: Option<bool>,
    roll: Option<bool>,
    speed: Option<f32>,
    invert: Option<Vec<bool>>,
    notes: &mut Vec<String>,
) -> (bool, bool, f32, [bool; 6]) {
    let enabled = enabled != Some(false);
    let roll = roll != Some(false);
    let speed = match speed {
        Some(v) if v.is_finite() && v > 0.0 => {
            // The settings row only holds 0.1 to 5; clamp a stated value
            // to that range (naming it) instead of starting the row out
            // of range. The mapping clamps again at use.
            if !(0.1..=5.0).contains(&v) {
                notes.push(format!(
                    "3D mouse speed {v} is outside 0.1 to 5 - using {}",
                    v.clamp(0.1, 5.0)
                ));
                v.clamp(0.1, 5.0)
            } else {
                v
            }
        }
        Some(v) => {
            notes.push(format!(
                "3D mouse speed {v} is not a positive number - using 1"
            ));
            1.0
        }
        None => 1.0,
    };
    let invert = match invert {
        Some(v) if v.len() == 6 => {
            let mut invert = [false; 6];
            invert.copy_from_slice(&v);
            invert
        }
        Some(v) => {
            notes.push(format!(
                "3D mouse invert has {} axes, not six - using the default (X, Y and Z inverted)",
                v.len()
            ));
            DEFAULT_SPACE_MOUSE_INVERT
        }
        None => DEFAULT_SPACE_MOUSE_INVERT,
    };
    (enabled, roll, speed, invert)
}

#[cfg(test)]
mod tests {
    use super::super::ViewPrefs;
    use super::DEFAULT_SPACE_MOUSE_INVERT;

    /// #6717: the defaults write no 3D mouse keys, and a file without
    /// them reads as on, roll on, speed 1, with X, Y and Z inverted.
    #[test]
    fn the_3d_mouse_defaults_are_quiet() {
        let text = ViewPrefs::default().to_json();
        assert!(
            !text.contains("spaceMouse"),
            "the defaults write no 3D mouse key: {text}"
        );
        let (prefs, notes) =
            ViewPrefs::from_json(&text).expect("the defaults write a readable file");
        assert!(notes.is_empty(), "no notes: {notes:?}");
        assert!(prefs.space_mouse_enabled);
        assert!(prefs.space_mouse_roll);
        assert_eq!(prefs.space_mouse_speed, 1.0);
        assert_eq!(prefs.space_mouse_invert, DEFAULT_SPACE_MOUSE_INVERT);
        assert_eq!(prefs.space_mouse_invert, [true, true, true, false, false, false]);
    }

    /// #6717: a changed 3D mouse choice survives the round trip.
    #[test]
    fn the_3d_mouse_choices_survive_a_round_trip() {
        let prefs = ViewPrefs {
            space_mouse_enabled: false,
            space_mouse_roll: false,
            space_mouse_speed: 2.5,
            space_mouse_invert: [false, false, true, false, false, true],
            ..Default::default()
        };
        let text = prefs.to_json();
        assert!(
            text.contains("spaceMouseEnabled")
                && text.contains("spaceMouseRoll")
                && text.contains("spaceMouseSpeed")
                && text.contains("spaceMouseInvert")
        );
        let (read, notes) = ViewPrefs::from_json(&text).expect("a written file reads back");
        assert!(notes.is_empty(), "no notes: {notes:?}");
        assert!(!read.space_mouse_enabled);
        assert!(!read.space_mouse_roll);
        assert_eq!(read.space_mouse_speed, 2.5);
        assert_eq!(
            read.space_mouse_invert,
            [false, false, true, false, false, true]
        );
    }

    /// #6717: a stated speed outside the row's 0.1 to 5 range clamps
    /// to the range and names it, instead of starting the row out of
    /// range.
    #[test]
    fn a_speed_outside_the_row_range_clamps_and_names_it() {
        let (prefs, notes) = ViewPrefs::from_json(
            r#"{"format":"camcraft-prefs/1","spaceMouseSpeed":1000.0}"#,
        )
        .expect("a stated speed keeps the file");
        assert_eq!(prefs.space_mouse_speed, 5.0, "clamped to the row's top");
        assert_eq!(notes.len(), 1, "the clamp is named: {notes:?}");
        let (prefs, notes) = ViewPrefs::from_json(
            r#"{"format":"camcraft-prefs/1","spaceMouseSpeed":0.01}"#,
        )
        .expect("a stated speed keeps the file");
        assert_eq!(prefs.space_mouse_speed, 0.1, "clamped to the row's bottom");
        assert_eq!(notes.len(), 1, "the clamp is named: {notes:?}");
    }

    /// #6717: a 3D mouse value this build cannot use falls back to the
    /// default, named; the rest of the file stands.
    #[test]
    fn a_bad_3d_mouse_value_is_named_and_the_file_stands() {
        let text = r#"{
            "format": "camcraft-prefs/1",
            "spaceMouseSpeed": -1.0,
            "spaceMouseInvert": [true, false],
            "spaceMouseEnabled": false
        }"#;
        let (prefs, notes) = ViewPrefs::from_json(text).expect("a known-bad value keeps the file");
        assert_eq!(
            notes.len(),
            2,
            "the speed and the invert list are each named: {notes:?}"
        );
        assert_eq!(prefs.space_mouse_speed, 1.0);
        assert_eq!(prefs.space_mouse_invert, DEFAULT_SPACE_MOUSE_INVERT);
        assert!(!prefs.space_mouse_enabled, "the good key stands");
        assert!(prefs.space_mouse_roll, "the absent roll key reads as on");
    }
}
