//! #7549: the Navigation page of the Settings window: the mouse mapping of
//! the 3D view (`nav_presets`), with SolidCraft's list and ids, so a person
//! who uses both apps picks the same one in each. The choice is a per-user
//! preference (`mouse_mapping` in `prefs.json`), never a document command;
//! OK / Cancel / Apply hold it like every other setting (#5957).
//!
//! #6717 adds the 3D mouse (3Dconnexion SpaceMouse) choices of the same
//! page: the on/off switch, the roll switch, the overall speed and the
//! invert of each of the six cap axes (the device's order: X, Y, Z, Rx,
//! Ry, Rz). They are per-user preferences too (`spaceMouse*` in
//! `prefs.json`), held and written by the window like the rest. The
//! rows are drawn on Windows only, the only platform with a reader.
//!
//! Provenance: our own page; the list is SolidCraft's (`nav_presets`).

use egui::Ui;

use super::layout;
use super::nav_presets::{self, NAV_PRESETS};
use super::settings_rows::row;
use crate::state::State;
use camcraft_app::prefs::{DEFAULT_SPACE_MOUSE_INVERT, WheelPrefs, clamp_wheel_speed};

/// #7558: the wheel rows' names (and what the search finds them by).
pub(crate) const REVERSE_ZOOM: &str = "Reverse zoom direction";
pub(crate) const ZOOM_TO_CURSOR: &str = "Zoom to the cursor";
pub(crate) const WHEEL_SPEED: &str = "Mouse wheel zoom speed";
pub(crate) const SMOOTH_ZOOM: &str = "Smooth wheel zoom";

/// The row's name (and what the search finds it by).
pub(crate) const MOUSE_MAPPING: &str = "Mouse mapping";
/// #6717: the 3D mouse rows' names (and what the search finds them by).
/// Windows only, with the rows that draw them.
#[cfg(target_os = "windows")]
pub(crate) const SPACE_MOUSE: &str = "3D mouse navigation";
#[cfg(target_os = "windows")]
pub(crate) const SPACE_MOUSE_ROLL: &str = "3D mouse roll (Ry)";
#[cfg(target_os = "windows")]
pub(crate) const SPACE_MOUSE_SPEED: &str = "3D mouse speed";
/// #6717: the six invert rows, in the device's axis order.
#[cfg(target_os = "windows")]
pub(crate) const SPACE_MOUSE_INVERT: [&str; 6] = [
    "3D mouse invert X (left and right)",
    "3D mouse invert Y (in and out)",
    "3D mouse invert Z (up and down)",
    "3D mouse invert tilt (Rx)",
    "3D mouse invert roll (Ry)",
    "3D mouse invert twist (Rz)",
];
/// The width of the dropdown, at least (it grows to its longest row).
const DROP_W: f32 = 220.0;

/// The page as the Settings window draws it (a kit settings page).
pub(crate) fn page(ui: &mut Ui, state: &mut State) {
    solidcraft_ui_kit::settings_page(ui, |ui| draw(ui, state));
}

/// Restore page defaults: the default mapping and the default 3D mouse
/// choices (on, roll on, speed 1, X, Y and Z inverted).
pub(crate) fn defaults(state: &mut State) {
    set(state, None);
    state.space_mouse_enabled = true;
    state.space_mouse_roll = true;
    state.space_mouse_speed = 1.0;
    state.space_mouse_invert = DEFAULT_SPACE_MOUSE_INVERT;
    state.wheel = camcraft_app::prefs::WheelPrefs::default();
    state.persist_prefs();
}

/// Draw the page.
fn draw(ui: &mut Ui, state: &mut State) {
    let current = super::nav_input::preset_of(state);
    let help = "What the mouse buttons do in the 3D view. The same list as SolidCraft's.";
    let mut pick = current.id;
    row(ui, MOUSE_MAPPING, Some(help), |ui| {
        layout::prop_row_hint(ui, MOUSE_MAPPING, help, |ui| {
            let rows: Vec<(&'static str, String, Option<&str>)> =
                NAV_PRESETS.iter().map(|p| (p.id, p.label.to_owned(), Some(p.help))).collect();
            let r = layout::kit_choice(ui, "settings-mouse-mapping", &mut pick, &rows, DROP_W);
            layout::name_by_row(ui, r);
        });
    });
    ui.label(current.help);
    if pick != current.id {
        set(state, Some(pick));
    }
    wheel_rows(ui, state);
    #[cfg(target_os = "windows")]
    space_mouse(ui, state);
}

/// #6717: the 3D mouse rows - the switch, the roll, the speed and the
/// six inversions. Windows only: no other platform has a reader, so
/// the rows would be a switch that does nothing.
#[cfg(target_os = "windows")]
fn space_mouse(ui: &mut Ui, state: &mut State) {
    let help = "Tilt and twist to orbit, push sideways and up/down to pan, push in and pull out \
                to zoom, and roll to spin the view. A 3Dconnexion SpaceMouse (or another \
                multi-axis controller) must be plugged in.";
    let mut enabled = state.space_mouse_enabled;
    row(ui, SPACE_MOUSE, Some(help), |ui| {
        layout::prop_row_hint(ui, SPACE_MOUSE, help, |ui| {
            let r = solidcraft_ui_kit::checkbox(ui, "", &mut enabled).on_hover_text(help);
            layout::name_by_row(ui, r);
        });
    });
    if enabled != state.space_mouse_enabled {
        state.space_mouse_enabled = enabled;
        state.persist_prefs();
    }
    let roll_help = "Spin the view about the line of sight with the cap's roll axis (Ry). \
                     Off: rolling the cap does nothing.";
    let mut roll = state.space_mouse_roll;
    row(ui, SPACE_MOUSE_ROLL, Some(roll_help), |ui| {
        layout::prop_row_hint(ui, SPACE_MOUSE_ROLL, roll_help, |ui| {
            let r = solidcraft_ui_kit::checkbox(ui, "", &mut roll).on_hover_text(roll_help);
            layout::name_by_row(ui, r);
        });
    });
    if roll != state.space_mouse_roll {
        state.space_mouse_roll = roll;
        state.persist_prefs();
    }
    let speed_help = "How fast the view moves with the cap, 0.1 to 5; 1 is the device's own pace.";
    let mut speed = state.space_mouse_speed;
    let speed_changed = row(ui, SPACE_MOUSE_SPEED, Some(speed_help), |ui| {
        layout::prop_row_hint(ui, SPACE_MOUSE_SPEED, speed_help, |ui| {
            let r = super::fields::numeric::add(
                ui,
                &mut speed,
                0.1..=5.0,
                super::fields::numeric::Field { suffix: "x", ..super::fields::numeric::Field::new(0.02) },
            );
            let changed = r.changed();
            layout::name_by_row(ui, r);
            changed
        })
    });
    if speed_changed && speed != state.space_mouse_speed {
        state.space_mouse_speed = speed;
        state.persist_prefs();
    }
    for (axis, name) in SPACE_MOUSE_INVERT.iter().enumerate() {
        let help = match axis {
            0 => "Reverse the cap's left and right push (pan sideways).",
            1 => "Reverse the cap's push in and pull out (zoom).",
            2 => "Reverse the cap's up and down push (pan vertically).",
            3 => "Reverse the cap's tilt (orbit up and down).",
            4 => "Reverse the cap's roll (the view's spin about the line of sight).",
            _ => "Reverse the cap's twist (orbit left and right).",
        };
        let mut invert = state.space_mouse_invert[axis];
        row(ui, name, Some(help), |ui| {
            layout::prop_row_hint(ui, name, help, |ui| {
                let r = solidcraft_ui_kit::checkbox(ui, "", &mut invert).on_hover_text(help);
                layout::name_by_row(ui, r);
            });
        });
        if invert != state.space_mouse_invert[axis] {
            state.space_mouse_invert[axis] = invert;
            state.persist_prefs();
        }
    }
}

/// #7558: the four wheel rows, under the mapping. Each change is kept at once.
fn wheel_rows(ui: &mut Ui, state: &mut State) {
    let help = "Flip the zoom direction of the wheel, the pinch and the drag zoom. Off by default. Choosing the SolidWorks mapping turns it on.";
    check_row(ui, state, REVERSE_ZOOM, help, |w| &mut w.zoom_reverse);
    let help = "Zoom toward the point under the cursor. On by default. Off zooms about the centre of the view.";
    check_row(ui, state, ZOOM_TO_CURSOR, help, |w| &mut w.zoom_to_cursor);
    let help = "Multiply the zoom of each wheel notch, from 0.25x to 4.00x. The default is 1.00x.";
    row(ui, WHEEL_SPEED, Some(help), |ui| {
        layout::prop_row_hint(ui, WHEEL_SPEED, help, |ui| {
            let mut speed = state.wheel.wheel_zoom_speed;
            let range = 0.25..=4.0;
            let format = |v: f64| format!("{v:.2}×");
            let options = solidcraft_ui_kit::Slider { step: Some(0.05), format, ..Default::default() };
            let r = solidcraft_ui_kit::slider(ui, &mut speed, range, options);
            let r = layout::name_by_row(ui, r);
            if r.changed() {
                state.wheel.wheel_zoom_speed = clamp_wheel_speed(speed);
                state.persist_prefs();
            }
        });
    });
    let help = "Spread each wheel notch over the frames after it, for a smooth zoom. On by default. Off applies the notch at once.";
    check_row(ui, state, SMOOTH_ZOOM, help, |w| &mut w.smooth_wheel_zoom);
}

/// One wheel checkbox, named by its row, on the boolean that `field` names.
fn check_row(ui: &mut Ui, state: &mut State, label: &str, help: &str, field: fn(&mut WheelPrefs) -> &mut bool) {
    row(ui, label, Some(help), |ui| {
        layout::prop_row_hint(ui, label, help, |ui| {
            let mut on = *field(&mut state.wheel);
            let r = solidcraft_ui_kit::checkbox(ui, "", &mut on).on_hover_text(help);
            let r = layout::name_by_row(ui, r);
            if r.changed() {
                *field(&mut state.wheel) = on;
                state.persist_prefs();
            }
        });
    });
}

/// Keep the choice. `None` is the default mapping (Restore page defaults).
pub(crate) fn set(state: &mut State, id: Option<&str>) {
    state.mouse_mapping = id.filter(|id| nav_presets::preset(Some(id)).id == *id).map(str::to_owned);
    // #7558: the mapping sets the wheel's zoom direction when it is chosen.
    state.wheel.zoom_reverse = nav_presets::preset(state.mouse_mapping.as_deref()).reverse_wheel;
    state.persist_prefs();
}
