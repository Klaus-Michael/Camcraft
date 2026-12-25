//! #7558: the mouse wheel and zoom settings of the 3D view. Each setting at
//! its default keeps today's behaviour; each one changes the wheel, the
//! trackpad pinch, the drag zoom or the touch pinch as the spec states.
//! Provenance: our own design (docs/decisions/7558-wheel-and-key-moves.md). No vendor material consulted.

use super::*;
use crate::egui_app::nav_input::{self, wheel};
use crate::state::DragMode;
use crate::viewport::ProjectionMode;
use camcraft_app::prefs::WheelPrefs;

/// One wheel line event at the pointer, then two frames.
fn notch(h: &mut Harness<'static, ShellUi>, dy: f32, modifiers: Modifiers) {
    h.input_mut().events.push(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers,
    });
    h.run_steps(2);
}

/// The wheel settings, changed while the harness is open.
fn wheel(h: &mut Harness<'static, ShellUi>, edit: impl FnOnce(&mut WheelPrefs)) {
    edit(&mut h.state_mut().state.wheel);
}

/// (distance, target) of the camera.
fn cam_of(h: &Harness<'static, ShellUi>) -> (f64, [f64; 3]) {
    let cam = &h.state().state.cam;
    (cam.dist, cam.target)
}

/// A shell with the pointer at the view centre and smooth wheel zoom off,
/// so one notch is applied in one frame.
fn still_harness() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    set_pos(&mut h, c);
    wheel(&mut h, |w| w.smooth_wheel_zoom = false);
    h
}

#[test]
fn reverse_zoom_flips_the_wheel() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    set_pos(&mut h, c);
    let d0 = h.state().state.cam.dist;
    wheel(&mut h, |w| w.zoom_reverse = true);
    notch(&mut h, 1.0, Modifiers::NONE);
    assert!(h.state().state.cam.dist > d0, "reversed: one notch in moves the camera out");
}

#[test]
fn wheel_speed_scales_the_step() {
    let mut ratios = Vec::new();
    for speed in [1.0_f32, 2.0] {
        let mut h = still_harness();
        wheel(&mut h, |w| w.wheel_zoom_speed = speed);
        let d0 = h.state().state.cam.dist;
        notch(&mut h, 1.0, Modifiers::NONE);
        ratios.push(h.state().state.cam.dist / d0);
    }
    let (a1, a2) = (1.0 - ratios[0], 1.0 - ratios[1]);
    assert!(a1 > 0.0, "speed 1.0 zooms in: {ratios:?}");
    assert!(a2 > 1.5 * a1, "speed 2.0 zooms in by a larger factor: {ratios:?}");
}

#[test]
fn zoom_to_cursor_off_zooms_about_the_view_centre() {
    for mode in [ProjectionMode::Perspective, ProjectionMode::Orthographic] {
        let mut away = still_harness();
        let c = vp_center(away.state());
        wheel(&mut away, |w| w.zoom_to_cursor = false);
        away.state_mut().state.cam.projection = mode;
        let (d0, t0) = cam_of(&away);
        set_pos(&mut away, c + egui::vec2(150.0, -80.0));
        notch(&mut away, 1.0, Modifiers::NONE);
        let (d_away, t_away) = cam_of(&away);

        let mut centre = still_harness();
        wheel(&mut centre, |w| w.zoom_to_cursor = false);
        centre.state_mut().state.cam.projection = mode;
        notch(&mut centre, 1.0, Modifiers::NONE);
        let (d_centre, _) = cam_of(&centre);

        assert_eq!(t_away, t0, "{mode:?}: the target stays when the notch is away from the centre");
        assert!((d_away - d_centre).abs() < 1e-9 && d_away < d0, "{mode:?}: same dist as the centre notch: {d_away} vs {d_centre}");
    }
}

#[test]
fn smooth_wheel_zoom_off_applies_the_notch_in_one_frame() {
    let mut h = still_harness();
    wheel(&mut h, |w| w.zoom_to_cursor = false);
    let d0 = h.state().state.cam.dist;
    let mut expected = h.state().state.cam;
    expected.zoom(1.0);
    h.input_mut().events.push(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    h.run();
    let d1 = h.state().state.cam.dist;
    assert!(d1 < d0, "the notch zooms in on its first frame");
    assert!((d1 - expected.dist).abs() < 1e-9, "one notch is the exact zoom factor: {d1} vs {}", expected.dist);
}

#[test]
fn ctrl_wheel_is_not_zoomed_twice_with_smooth_off() {
    let mut on = shell_harness();
    let c = vp_center(on.state());
    set_pos(&mut on, c);
    let d0 = on.state().state.cam.dist;
    notch(&mut on, 1.0, Modifiers::COMMAND);
    on.run_steps(30);
    let with_smooth = d0 - on.state().state.cam.dist;

    let mut off = shell_harness();
    set_pos(&mut off, c);
    wheel(&mut off, |w| w.smooth_wheel_zoom = false);
    notch(&mut off, 1.0, Modifiers::COMMAND);
    off.run_steps(30);
    let without_smooth = d0 - off.state().state.cam.dist;

    assert!(with_smooth > 0.0, "a Ctrl+wheel notch zooms in with smooth on");
    assert!((with_smooth - without_smooth).abs() < 1e-6 * d0, "same amount: {with_smooth} vs {without_smooth}");
}

/// A trackpad pinch (`Event::Zoom`) at the pointer, then two frames.
fn pinch(h: &mut Harness<'static, ShellUi>, factor: f32) {
    h.input_mut().events.push(Event::Zoom(factor));
    h.run_steps(2);
}

#[test]
fn reverse_zoom_flips_the_pinch() {
    let mut out = shell_harness();
    let c = vp_center(out.state());
    set_pos(&mut out, c);
    let d0 = out.state().state.cam.dist;
    wheel(&mut out, |w| w.zoom_reverse = true);
    pinch(&mut out, 1.2);
    assert!(out.state().state.cam.dist > d0, "reversed: spreading the fingers zooms out");

    let mut plain = shell_harness();
    set_pos(&mut plain, c);
    pinch(&mut plain, 1.2);
    assert!(plain.state().state.cam.dist < d0, "default: spreading the fingers zooms in");
}

#[test]
fn zoom_to_cursor_off_keeps_the_target_on_pinch() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    set_pos(&mut h, c + egui::vec2(150.0, -80.0));
    wheel(&mut h, |w| w.zoom_to_cursor = false);
    let (d0, t0) = cam_of(&h);
    pinch(&mut h, 1.2);
    let (d1, t1) = cam_of(&h);
    assert_eq!(t1, t0, "the target stays with the cursor off");
    assert!(d1 < d0, "the pinch still zooms");
}

#[test]
fn reverse_zoom_flips_drag_zoom_and_cancels_creo() {
    let drag_down = |id: &str, reverse: bool| {
        let mut h = shell_harness();
        h.state_mut().state.mouse_mapping = Some(id.to_owned());
        wheel(&mut h, |w| w.zoom_reverse = reverse);
        let d0 = h.state().state.cam.dist;
        nav_input::drag(&mut h.state_mut().state, DragMode::Zoom, egui::vec2(0.0, 20.0));
        h.state().state.cam.dist - d0
    };
    let plain = drag_down("camcraft", false);
    assert!(drag_down("camcraft", true) * plain < 0.0, "reverse flips the drag zoom");
    assert!((drag_down("creo", true) - plain).abs() < 1e-9, "Creo with reverse on drags like the default: {plain}");
}

#[test]
fn default_wheel_settings_keep_todays_behaviour() {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    let p = c + egui::vec2(120.0, 60.0);
    set_pos(&mut h, p);
    let (d0, _) = cam_of(&h);
    let st = &h.state().state;
    let [[x0, y0], [x1, y1]] = [[st.viewport_rect.0[0], st.viewport_rect.0[1]], [st.viewport_rect.1[0], st.viewport_rect.1[1]]];
    let (w, hgt) = (x1 - x0, y1 - y0);
    let ndc = [(p.x - x0) / w * 2.0 - 1.0, 1.0 - (p.y - y0) / hgt * 2.0];
    let mut expected = st.cam;
    expected.dolly_cursor(ndc, f64::from(w / hgt), 1.0);
    notch(&mut h, 1.0, Modifiers::NONE);
    h.run_steps(30);
    let (d1, t1) = cam_of(&h);
    assert!(d1 < d0, "a notch zooms in");
    assert!((d1 - expected.dist).abs() < 1e-2 * d0, "same dist as one dolly step: {d1} vs {}", expected.dist);
    for (a, b) in t1.iter().zip(expected.target) {
        assert!((a - b).abs() < 1e-2 * d0.max(1.0), "same target as one dolly step: {t1:?} vs {:?}", expected.target);
    }
}

/// #7558: the smooth-off sum leaves out a Ctrl or Cmd wheel turn. The
/// trackpad gate hides that in the shell (its pinch path consumes the
/// frame), so this checks the sum itself.
#[test]
fn ctrl_wheel_lines_are_left_out_of_the_smooth_off_sum() {
    let wheel_ev = |dy: f32, modifiers: Modifiers| Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers,
    };
    let ctx = egui::Context::default();
    ctx.begin_pass(egui::RawInput {
        // On macOS the Ctrl key alone sets `ctrl` and not `command`.
        events: vec![wheel_ev(1.0, Modifiers::COMMAND), wheel_ev(4.0, Modifiers::CTRL), wheel_ev(2.0, Modifiers::NONE)],
        ..Default::default()
    });
    let off = WheelPrefs { smooth_wheel_zoom: false, ..WheelPrefs::default() };
    let steps = wheel::wheel_steps(&ctx, &off, 0.0, 1.0);
    let mut out = ctx.end_pass();
    out.textures_delta.clear();
    assert_eq!(steps, 2.0, "only the plain line turn counts");
}

/// The dist ratio after a trackpad pinch of `factor` with the wheel speed `speed`.
fn pinch_ratio(speed: f32, reverse: bool, factor: f32) -> f64 {
    let mut h = still_harness();
    wheel(&mut h, |w| {
        w.wheel_zoom_speed = speed;
        w.zoom_reverse = reverse;
    });
    let d0 = h.state().state.cam.dist;
    pinch(&mut h, factor);
    h.state().state.cam.dist / d0
}

#[test]
fn wheel_speed_does_not_change_the_pinch() {
    assert_eq!(pinch_ratio(1.0, false, 1.2), pinch_ratio(4.0, false, 1.2), "the speed is for the wheel only");
}

#[test]
fn wheel_speed_does_not_change_drag_zoom() {
    let drag_ratio = |speed: f32| {
        let mut h = shell_harness();
        wheel(&mut h, |w| w.wheel_zoom_speed = speed);
        let d0 = h.state().state.cam.dist;
        nav_input::drag(&mut h.state_mut().state, DragMode::Zoom, egui::vec2(0.0, 20.0));
        h.state().state.cam.dist / d0
    };
    assert_eq!(drag_ratio(1.0), drag_ratio(4.0), "the speed is for the wheel only");
}

/// Two fingers that start at `c -/+ 35` px and spread to `c -/+ 40` px
/// (a pinch of 8/7). The pinch stays inside the 0.5 to 2 clamp of
/// `Camera::zoom`, so a speed factor on the pinch would change the ratio.
fn touch_spread(h: &mut Harness<'static, ShellUi>, c: egui::Pos2) {
    const DEVICE: egui::TouchDeviceId = egui::TouchDeviceId(9);
    let touch = |id: u64, phase: egui::TouchPhase, pos: egui::Pos2| Event::Touch {
        device_id: DEVICE,
        id: egui::TouchId(id),
        phase,
        pos,
        force: None,
    };
    let (a, b) = (c + egui::vec2(-35.0, 0.0), c + egui::vec2(35.0, 0.0));
    h.input_mut().events.extend([
        touch(1, egui::TouchPhase::Start, a),
        Event::PointerMoved(a),
        Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
    ]);
    h.run();
    h.input_mut().events.push(touch(2, egui::TouchPhase::Start, b));
    h.run();
    let (a2, b2) = (c + egui::vec2(-40.0, 0.0), c + egui::vec2(40.0, 0.0));
    h.input_mut().events.extend([touch(1, egui::TouchPhase::Move, a2), Event::PointerMoved(a2), touch(2, egui::TouchPhase::Move, b2)]);
    h.run();
    h.run_steps(2);
}

/// The dist ratio after a two-finger pinch spread with speed `speed`.
fn touch_ratio(speed: f32, reverse: bool) -> f64 {
    let mut h = shell_harness();
    let c = vp_center(h.state());
    set_pos(&mut h, c);
    wheel(&mut h, |w| {
        w.wheel_zoom_speed = speed;
        w.zoom_reverse = reverse;
    });
    let d0 = h.state().state.cam.dist;
    touch_spread(&mut h, c);
    h.state().state.cam.dist / d0
}

#[test]
fn wheel_speed_does_not_change_the_touch_pinch() {
    assert_eq!(touch_ratio(1.0, false), touch_ratio(4.0, false), "the speed is for the wheel only");
}

#[test]
fn reverse_zoom_flips_the_touch_pinch() {
    assert!(touch_ratio(1.0, false) < 1.0, "a spread zooms in by default");
    assert!(touch_ratio(1.0, true) > 1.0, "a spread zooms out with reverse on");
}

#[test]
fn reverse_zoom_flips_ctrl_wheel() {
    let ctrl_ratio = |reverse: bool| {
        let mut h = shell_harness();
        let c = vp_center(h.state());
        set_pos(&mut h, c);
        wheel(&mut h, |w| w.zoom_reverse = reverse);
        let d0 = h.state().state.cam.dist;
        notch(&mut h, 1.0, Modifiers::COMMAND);
        h.run_steps(30);
        h.state().state.cam.dist / d0
    };
    assert!(ctrl_ratio(false) < 1.0, "Ctrl+wheel up zooms in by default");
    assert!(ctrl_ratio(true) > 1.0, "Ctrl+wheel up zooms out with reverse on");
}

#[test]
fn smooth_off_ignores_point_wheel_events() {
    let ctx = egui::Context::default();
    ctx.begin_pass(egui::RawInput {
        events: vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 30.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    });
    let off = WheelPrefs { smooth_wheel_zoom: false, ..WheelPrefs::default() };
    let steps = wheel::wheel_steps(&ctx, &off, 0.0, 1.0);
    let mut out = ctx.end_pass();
    out.textures_delta.clear();
    assert_eq!(steps, 0.0, "a point-unit wheel stays on the trackpad path");
}
