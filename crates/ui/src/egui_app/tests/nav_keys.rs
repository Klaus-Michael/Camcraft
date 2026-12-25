//! #7558: the arrow keys turn the 3D view and PageUp/PageDown zoom it. Each
//! test sends key events with the pointer over the view, unless it says
//! otherwise.
//! Provenance: our own design (docs/decisions/7558-wheel-and-key-moves.md). No vendor material consulted.

use super::*;
use crate::state::Sim;
use crate::viewport::ProjectionMode;
use std::f32::consts::{FRAC_PI_2, PI};

/// The orbit drag that an arrow of one step is: pixels of drag for `rad`.
fn drag_px(rad: f32) -> f32 {
    rad / 0.01
}

/// One key press and its release, in the same frame.
fn press(h: &mut Harness<'static, ShellUi>, key: Key, repeat: bool, modifiers: Modifiers) {
    h.input_mut().events.push(Event::Key { key, physical_key: None, pressed: true, repeat, modifiers });
    h.input_mut().events.push(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers });
    h.run_steps(2);
}

/// The view with the pointer on its centre.
fn over_view() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    set_pos(&mut h, c);
    // The first frames ease the camera into its start view: let that end first.
    h.run_steps(60);
    h
}

fn angles(h: &Harness<'static, ShellUi>) -> (f64, f64) {
    let cam = &h.state().state.cam;
    (cam.yaw, cam.pitch)
}

/// The arrow moves the camera like the orbit drag `(dx, dy)` in pixels.
fn turn_is_drag(key: Key, dx: f32, dy: f32) {
    let mut h = over_view();
    let before = h.state().state.cam;
    let mut drag = before;
    drag.orbit(dx, dy);
    press(&mut h, key, false, Modifiers::NONE);
    let (yaw, pitch) = angles(&h);
    assert!((yaw - drag.yaw).abs() < 1e-6 && (pitch - drag.pitch).abs() < 1e-6, "{key:?} matches the drag: {yaw} {pitch} vs {} {}", drag.yaw, drag.pitch);
    let turned = (yaw - before.yaw).abs() + (pitch - before.pitch).abs();
    assert!((turned - f64::from(PI / 12.0)).abs() < 1e-4, "{key:?} turns 15 degrees: {turned}");
}

#[test]
fn arrow_left_turns_like_an_orbit_drag_to_the_right() {
    turn_is_drag(Key::ArrowLeft, drag_px(PI / 12.0), 0.0);
}

#[test]
fn arrow_right_turns_like_an_orbit_drag_to_the_left() {
    turn_is_drag(Key::ArrowRight, -drag_px(PI / 12.0), 0.0);
}

#[test]
fn arrow_up_turns_like_an_orbit_drag_down() {
    turn_is_drag(Key::ArrowUp, 0.0, drag_px(PI / 12.0));
}

#[test]
fn arrow_down_turns_like_an_orbit_drag_up() {
    turn_is_drag(Key::ArrowDown, 0.0, -drag_px(PI / 12.0));
}

#[test]
fn shift_arrow_turns_a_quarter_turn() {
    let mut h = over_view();
    let before = h.state().state.cam;
    press(&mut h, Key::ArrowLeft, false, Modifiers::SHIFT);
    let (yaw, _) = angles(&h);
    assert!((before.yaw - yaw - f64::from(FRAC_PI_2)).abs() < 1e-4, "Shift+Left turns a quarter: {}", before.yaw - yaw);
}

#[test]
fn shift_arrow_up_stops_at_the_pitch_limit() {
    let mut h = over_view();
    for _ in 0..3 {
        press(&mut h, Key::ArrowUp, false, Modifiers::SHIFT);
    }
    let (_, pitch) = angles(&h);
    assert!((pitch - 1.5).abs() < 1e-9, "the pitch stops at 1.5: {pitch}");
}

#[test]
fn a_key_repeat_does_not_turn_again() {
    let mut h = over_view();
    let before = angles(&h);
    // The key stays down: egui marks its next press as a repeat itself.
    h.input_mut().events.push(Event::Key { key: Key::ArrowLeft, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    let once = angles(&h);
    assert_ne!(once, before, "the first press turns");
    h.input_mut().events.push(Event::Key { key: Key::ArrowLeft, physical_key: None, pressed: true, repeat: true, modifiers: Modifiers::NONE });
    h.run_steps(2);
    assert_eq!(angles(&h), once, "a repeat event turns nothing");
}

#[test]
fn an_os_key_repeat_turns_the_view_once() {
    let mut h = over_view();
    let before = angles(&h);
    let left = |pressed: bool| Event::Key { key: Key::ArrowLeft, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    // The first press turns the view one step.
    h.input_mut().events.push(left(true));
    h.run_steps(1);
    // egui-winit sends the OS repeat as another press with no release between.
    h.input_mut().events.push(left(true));
    h.run_steps(1);
    let (yaw, pitch) = angles(&h);
    let turned = (yaw - before.0).abs() + (pitch - before.1).abs();
    assert!((turned - f64::from(PI / 12.0)).abs() < 1e-4, "the held key turns one step in total: {turned}");
    // A release, then a new press, turns a second step.
    h.input_mut().events.push(left(false));
    h.run_steps(1);
    h.input_mut().events.push(left(true));
    h.run_steps(1);
    let (yaw2, pitch2) = angles(&h);
    let turned2 = (yaw2 - before.0).abs() + (pitch2 - before.1).abs();
    assert!((turned2 - f64::from(2.0 * PI / 12.0)).abs() < 1e-4, "a new press after a release turns again: {turned2}");
}

#[test]
fn arrows_do_nothing_with_ctrl_alt_or_command() {
    for modifiers in [Modifiers::CTRL, Modifiers::ALT, Modifiers::COMMAND] {
        let mut h = over_view();
        let before = angles(&h);
        press(&mut h, Key::ArrowLeft, false, modifiers);
        assert_eq!(angles(&h), before, "{modifiers:?} blocks the arrow");
    }
}

#[test]
fn keys_do_nothing_while_a_widget_has_focus() {
    let mut h = over_view();
    let before = angles(&h);
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::unique("nav-keys-test-focus")));
    press(&mut h, Key::ArrowLeft, false, Modifiers::NONE);
    assert_eq!(angles(&h), before, "a focused widget keeps the keys");
}

#[test]
fn keys_do_nothing_with_the_pointer_outside_the_view() {
    let mut h = shell_harness();
    set_pos(&mut h, egui::pos2(4.0, 4.0));
    let before = angles(&h);
    press(&mut h, Key::ArrowLeft, false, Modifiers::NONE);
    assert_eq!(angles(&h), before, "the pointer outside the view keeps the keys");
}

#[test]
fn keys_do_nothing_while_a_popup_is_open() {
    let mut h = over_view();
    // Control: with no menu open, the arrow turns from the same pointer spot.
    let before = angles(&h);
    press(&mut h, Key::ArrowLeft, false, Modifiers::NONE);
    assert_ne!(angles(&h), before, "the control arrow turns");
    // A real press on the Display button opens its menu.
    let p = hud(h.state()).nav_rect(viewport_hud::Nav::Display).center();
    click_viewport(&mut h, p);
    assert!(h.state().state.display_menu_open, "a press on Display opens the menu");
    // With the menu open the view is not hot (egui blocks hover under a popup),
    // so this check alone does not prove the menu gate; the gate is kept for it.
    let (lo, hi) = h.state().state.viewport_rect;
    let spot = egui::pos2(lo[0] + 0.25 * (hi[0] - lo[0]), lo[1] + 0.75 * (hi[1] - lo[1]));
    set_pos(&mut h, spot);
    let before = angles(&h);
    press(&mut h, Key::ArrowLeft, false, Modifiers::NONE);
    assert_eq!(angles(&h), before, "an open menu keeps the keys");
}

#[test]
fn arrows_do_nothing_while_the_simulation_plays() {
    let mut h = over_view();
    h.state_mut().state.sim = Some(Sim { t: 1.0, playing: true, speed: 1.0 });
    h.run_steps(2);
    let before = angles(&h);
    press(&mut h, Key::ArrowLeft, false, Modifiers::NONE);
    assert_eq!(angles(&h), before, "a playing simulation keeps the arrows");
}

#[test]
fn arrows_turn_while_the_simulation_is_paused() {
    let mut h = over_view();
    h.state_mut().state.sim = Some(Sim { t: 1.0, playing: false, speed: 1.0 });
    h.run_steps(2);
    let before = angles(&h);
    press(&mut h, Key::ArrowLeft, false, Modifiers::NONE);
    assert_ne!(angles(&h), before, "a paused simulation leaves the arrows");
}

/// Zoom by PageUp or PageDown in `mode`: dist ratio and target.
fn page_zoom(mode: ProjectionMode, key: Key, reverse: bool) -> (f64, [f64; 3], f64) {
    let mut h = over_view();
    h.state_mut().state.cam.projection = mode;
    h.state_mut().state.wheel.zoom_reverse = reverse;
    let d0 = h.state().state.cam.dist;
    let t0 = h.state().state.cam.target;
    press(&mut h, key, false, Modifiers::NONE);
    let cam = &h.state().state.cam;
    (cam.dist / d0, t0, if cam.target == t0 { 1.0 } else { 0.0 })
}

#[test]
fn page_up_zooms_in_and_page_down_zooms_out_by_1_25() {
    for mode in [ProjectionMode::Perspective, ProjectionMode::Orthographic] {
        let (up, _, same_up) = page_zoom(mode, Key::PageUp, false);
        let (down, _, same_down) = page_zoom(mode, Key::PageDown, false);
        assert!((up - 0.8).abs() < 1e-9, "{mode:?} PageUp zooms in to 0.8: {up}");
        assert!((down - 1.25).abs() < 1e-9, "{mode:?} PageDown zooms out to 1.25: {down}");
        assert!(same_up == 1.0 && same_down == 1.0, "{mode:?} the target stays");
    }
}

#[test]
fn page_keys_stay_with_an_open_simulation() {
    let mut h = over_view();
    h.state_mut().state.sim = Some(Sim { t: 1.0, playing: false, speed: 1.0 });
    h.run_steps(2);
    let before = h.state().state.cam.dist;
    press(&mut h, Key::PageUp, false, Modifiers::NONE);
    assert_eq!(h.state().state.cam.dist, before, "an open simulation keeps PageUp");
}

#[test]
fn reverse_zoom_does_not_flip_the_page_keys() {
    let (up, _, _) = page_zoom(ProjectionMode::Perspective, Key::PageUp, true);
    assert!((up - 0.8).abs() < 1e-9, "reverse zoom leaves PageUp zooming in: {up}");
}
