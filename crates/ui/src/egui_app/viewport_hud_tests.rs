//! The hud's laws against the kit's compass (#5963): the footprint holds the circle, a press
//! on the compass is consumed, the nav buttons keep their door, and each compass action lands
//! the camera where the toolbar's own press would.

use super::*;
use crate::view_frame::{ISO_PITCH, ISO_YAW};
use solidcraft_ui_kit::view_compass::ViewAction;

const SIX: [(&str, [f64; 3]); 6] = [
    ("x", [1.0, 0.0, 0.0]),
    ("-x", [-1.0, 0.0, 0.0]),
    ("y", [0.0, 1.0, 0.0]),
    ("-y", [0.0, -1.0, 0.0]),
    ("z", [0.0, 0.0, 1.0]),
    ("-z", [0.0, 0.0, -1.0]),
];

fn hud() -> Hud {
    Hud::new(egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(900.0, 640.0))).expect("room for the furniture")
}

fn eye(state: &State) -> [f64; 3] {
    view_axes(&state.cam).back
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
}

#[test]
fn the_footprint_holds_the_compass_circle() {
    let h = hud();
    assert!(h.compass.width() >= 2.0 * COMPASS_RADIUS && h.compass.height() >= 2.0 * COMPASS_RADIUS);
    assert!(h.on_compass(h.centre()));
    assert!(!h.on_compass(h.compass.min), "the footprint's corner is outside the circle");
}

#[test]
fn the_compass_is_inside_the_pane_and_clear_of_the_bar() {
    let h = hud();
    assert!(h.compass.max.x <= 900.0 && h.compass.min.y >= 0.0);
    assert!(!h.compass.intersects(h.bar));
}

#[test]
fn a_pane_too_narrow_for_the_furniture_has_no_hud() {
    let narrow = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(min_width() - 1.0, 640.0));
    assert!(Hud::new(narrow).is_none());
}

#[test]
fn the_hud_contains_the_compass_and_the_bar() {
    let h = hud();
    assert!(h.contains(h.centre()) && h.contains(h.bar.center()));
    assert!(!h.contains(egui::pos2(300.0, 300.0)));
}

#[test]
fn the_hand_cursor_is_for_the_nav_buttons_only() {
    let h = hud();
    assert!(!h.nav_contains(h.centre()), "the kit's compass sets its own cursor");
    assert!(h.nav_contains(h.nav_rect(Nav::Frame).center()));
}

#[test]
fn each_standard_view_has_one_toolbar_button() {
    for (_, d) in SIX {
        let kind = nav_of_dir(d).expect("an axis is a standard view");
        assert_eq!(viewport_toolbar::view_dir(kind), Some(d));
    }
    assert_eq!(nav_of_dir([0.577, 0.577, 0.577]), None);
}

#[test]
fn every_axis_tip_lands_the_eye_on_its_side() {
    for (axis, d) in SIX {
        let mut state = State::new();
        apply(&mut state, ViewAction::Snap { axis, direction: d });
        assert!(near(eye(&state), d), "{axis}: {:?}", eye(&state));
    }
}

#[test]
fn a_direction_that_is_no_standard_view_changes_nothing() {
    let mut state = State::new();
    let before = state.cam;
    apply(&mut state, ViewAction::Snap { axis: "x", direction: [0.7, 0.7, 0.0] });
    assert_eq!((state.cam.yaw, state.cam.pitch), (before.yaw, before.pitch));
}

#[test]
fn a_press_on_the_compass_is_consumed_and_changes_nothing() {
    let mut state = State::new();
    let h = hud();
    let before = (state.cam.yaw, state.cam.pitch);
    assert!(click(&mut state, &h, h.centre()));
    assert_eq!((state.cam.yaw, state.cam.pitch), before);
    assert!(state.pending.is_empty());
}

#[test]
fn a_press_outside_the_furniture_is_not_consumed() {
    let mut state = State::new();
    assert!(!click(&mut state, &hud(), egui::pos2(300.0, 300.0)));
}

#[test]
fn a_press_on_a_nav_button_runs_it() {
    let mut state = State::new();
    state.cam.yaw = 0.2;
    let h = hud();
    assert!(click(&mut state, &h, h.nav_rect(Nav::Iso).center()));
    assert_eq!((state.cam.yaw, state.cam.pitch), (ISO_YAW, ISO_PITCH), "#7556: the true isometric");
}

#[test]
fn the_tip_text_names_the_view_and_promises_no_shift_snap() {
    ensure_kit_host();
    let id = if SNAP_HINT { "ui.view_compass_tip_snap" } else { "ui.view_compass_tip" };
    let text = solidcraft_ui_text::format(id, &[("axis", "Z")]);
    assert_eq!(text, "View from Z. Click again to reverse. Drag to orbit.");
    assert!(!text.contains("Shift"), "a drag on the compass has no snap");
}

#[test]
fn the_view_menu_has_a_row_for_each_standard_view_and_frame() {
    use crate::egui_app::panes::{Cmd, Menu, TABLE};
    for kind in [Nav::Front, Nav::Back, Nav::Left, Nav::Right, Nav::Top, Nav::Bottom, Nav::Iso, Nav::Frame] {
        let cmd = viewport_toolbar::cmd_of(kind).expect("a view button has a command");
        assert!(
            TABLE.iter().any(|r| r.cmd == cmd && r.menu == Some(Menu::View)),
            "{kind:?} ({cmd:?}) has no View menu row, so the compass would be its only mouse route"
        );
        assert!(matches!(cmd, Cmd::Nav(_) | Cmd::Frame));
    }
}

#[test]
fn the_isometric_angle_is_the_true_one() {
    assert!((ISO_YAW + std::f64::consts::FRAC_PI_4).abs() < 1e-15, "45 degrees toward +X and -Y");
    assert!((ISO_PITCH - (1.0f64 / 2.0f64.sqrt()).atan()).abs() < 1e-12, "atan(1/sqrt 2) = 35.26 degrees");
    let mut s = State::new();
    crate::actions::view_iso(&mut s);
    let e = s.cam.eye();
    let l = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
    for v in e {
        assert!((v.abs() / l - 1.0 / 3.0f64.sqrt()).abs() < 1e-9, "the three axes draw equally short: {e:?}");
    }
    assert!(e[0] > 0.0 && e[1] < 0.0 && e[2] > 0.0, "from the front-right-top corner");
}

#[test]
fn home_goes_to_the_isometric_view_and_fits() {
    let mut s = State::new();
    s.cam = crate::viewport::Camera { yaw: 2.0, pitch: -0.4, dist: 999.0, ..crate::viewport::Camera::default() };
    apply(&mut s, ViewAction::Home);
    s.drain_actions();
    assert_eq!((s.cam.yaw, s.cam.pitch), (ISO_YAW, ISO_PITCH));
    assert!(s.cam.dist < 999.0, "and the fit ran");
}

#[test]
fn the_turn_around_is_a_half_turn_about_up_and_twice_is_none() {
    let mut s = State::new();
    let (y0, p0, d0) = (s.cam.yaw, s.cam.pitch, s.cam.dist);
    apply(&mut s, ViewAction::TurnAround);
    let e = s.cam.eye();
    let before = crate::viewport::Camera::default().eye();
    assert!((e[0] + before[0]).abs() < 1e-9 && (e[1] + before[1]).abs() < 1e-9, "x and y flip: {e:?}");
    assert!((e[2] - before[2]).abs() < 1e-9, "the height stays");
    assert_eq!((s.cam.pitch, s.cam.dist), (p0, d0));
    apply(&mut s, ViewAction::TurnAround);
    assert!((s.cam.yaw - y0).abs() < 1e-9, "two half turns are none");
}

/// #8697: in the lathe frame the half turn is about the frame's up axis, which is world X: the
/// eye keeps its X, and its Y and Z change sign about the target.
#[test]
fn the_turn_around_in_the_lathe_frame_is_about_world_x() {
    let mut s = State::new();
    let (yaw, pitch) = crate::view_frame::ViewFrame::Lathe.home();
    s.cam = crate::viewport::Camera {
        yaw: yaw + 0.4,
        pitch,
        target: [3.0, -2.0, 5.0],
        frame: crate::view_frame::ViewFrame::Lathe,
        ..crate::viewport::Camera::default()
    };
    let rel = |c: &crate::viewport::Camera| {
        let e = c.eye();
        [e[0] - c.target[0], e[1] - c.target[1], e[2] - c.target[2]]
    };
    let before = rel(&s.cam);
    apply(&mut s, ViewAction::TurnAround);
    let after = rel(&s.cam);
    assert!((after[0] - before[0]).abs() < 1e-6, "world X, the frame's up, stays: {before:?} -> {after:?}");
    assert!((after[1] + before[1]).abs() < 1e-6 && (after[2] + before[2]).abs() < 1e-6, "Y and Z change sign: {before:?} -> {after:?}");
    assert!(before[1].abs() + before[2].abs() > 1.0, "the probe is not at the axis");
}

#[test]
fn undo_has_nothing_to_undo_for_a_view_change() {
    let mut s = State::new();
    let before = s.history.undo_refusal(1);
    apply(&mut s, ViewAction::Home);
    apply(&mut s, ViewAction::TurnAround);
    s.drain_actions();
    assert_eq!(s.history.undo_refusal(1), before, "the camera is view state: nothing new to undo");
}
