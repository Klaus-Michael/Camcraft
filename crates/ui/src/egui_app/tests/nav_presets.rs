//! #7549: each mouse mapping of `nav_presets` drives the 3D view through
//! egui's own button events, as `mmb_orbits_and_rmb_pans` does for the
//! default: one test per mapping, with the bindings that SolidCraft's table
//! states, the two-button chords (NX, CATIA, FreeCAD), the default, the
//! latched tool, and the preferences file.
//! Provenance: our own tests over our own shell; the expected bindings are
//! SolidCraft's (`crates/ui-egui/src/prefs.rs`, `NAV_PRESETS`).

use super::*;
use crate::egui_app::nav_presets::{self, DEFAULT_PRESET, NAV_PRESETS};
use egui::PointerButton::{Middle, Primary, Secondary};

const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const CTRL: Modifiers = Modifiers::CTRL;
const ALT: Modifiers = Modifiers::ALT;

fn shift_alt() -> Modifiers {
    Modifiers { shift: true, alt: true, ..Modifiers::NONE }
}

fn shift_ctrl() -> Modifiers {
    Modifiers { shift: true, ctrl: true, ..Modifiers::NONE }
}

/// A shell with the mapping `id` chosen.
fn harness_with(id: &str) -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.mouse_mapping = Some(id.to_owned());
    h.run();
    h
}

/// A press or release of `b` at `p` with `m` held, as the window sends it.
fn button_mods(h: &mut Harness<'static, ShellUi>, b: egui::PointerButton, p: egui::Pos2, pressed: bool, m: Modifiers) {
    h.input_mut().events.push(Event::ModifiersChanged(m));
    h.input_mut().events.push(Event::PointerButton { pos: p, button: b, pressed, modifiers: m });
    h.run();
}

/// What the camera did between two readings.
fn moved(h: &Harness<'static, ShellUi>, before: &(f64, [f64; 3], f64)) -> Option<DragMode> {
    let cam = &h.state().state.cam;
    let now = (cam.yaw, cam.target, cam.dist);
    if now.0 != before.0 && now.1 == before.1 {
        Some(DragMode::Orbit)
    } else if now.1 != before.1 && now.0 == before.0 && now.2 == before.2 {
        Some(DragMode::Pan)
    } else if now.2 != before.2 && now.0 == before.0 {
        Some(DragMode::Zoom)
    } else {
        assert_eq!(now, *before, "the camera moved in a mixed way");
        None
    }
}

fn reading(h: &Harness<'static, ShellUi>) -> (f64, [f64; 3], f64) {
    let cam = &h.state().state.cam;
    (cam.yaw, cam.target, cam.dist)
}

/// Drag `b` with `m` held across the view; the drag mode and the camera's
/// change must both be `want`, and nothing is picked or queued.
fn drag_is(h: &mut Harness<'static, ShellUi>, b: egui::PointerButton, m: Modifiers, want: Option<DragMode>) {
    let c = vp_center(h.state());
    let status0 = h.state().state.status.clone();
    set_pos(h, c);
    let before = reading(h);
    button_mods(h, b, c, true, m);
    let to = c + egui::vec2(24.0, 14.0);
    h.input_mut().events.push(Event::PointerMoved(to));
    h.run();
    let id = h.state().state.mouse_mapping.clone();
    assert_eq!(h.state().state.drag, want, "{id:?}: {b:?} with {m:?}");
    assert_eq!(moved(h, &before), want, "{id:?}: the camera for {b:?} with {m:?}");
    button_mods(h, b, to, false, m);
    h.input_mut().events.push(Event::ModifiersChanged(NONE));
    h.run_steps(2);
    let st = &h.state().state;
    assert_eq!(st.drag, None, "{id:?}: the release ends the drag");
    assert_eq!(st.status, status0, "{id:?}: a camera drag is no pick");
    assert!(st.pending.is_empty(), "{id:?}: camera drags are not commands");
}

/// Each row: the button, the keys held and what the drag must do.
type Row = (egui::PointerButton, Modifiers, Option<DragMode>);

fn check(id: &str, rows: &[Row]) {
    assert!(NAV_PRESETS.iter().any(|p| p.id == id), "{id} is a preset");
    let mut h = harness_with(id);
    for &(b, m, want) in rows {
        drag_is(&mut h, b, m, want);
    }
}

use DragMode::{Orbit, Pan, Zoom};

#[test]
fn preset_camcraft() {
    check("camcraft", &[(Middle, NONE, Some(Orbit)), (Middle, SHIFT, Some(Orbit)), (Secondary, NONE, Some(Pan)), (Primary, NONE, Some(Orbit))]);
}

#[test]
fn preset_fusion() {
    // #7559: no operation is open here, so a plain left drag draws no box
    // and, in a mapping shared with SolidCraft, moves no camera.
    check("fusion", &[(Middle, NONE, Some(Pan)), (Middle, SHIFT, Some(Orbit)), (Middle, shift_ctrl(), Some(Zoom)), (Secondary, NONE, Some(Orbit)), (Primary, NONE, None)]);
}

#[test]
fn preset_right_drag_orbit() {
    check("right-drag-orbit", &[(Secondary, NONE, Some(Orbit)), (Secondary, CTRL, Some(Pan)), (Middle, NONE, Some(Pan))]);
}

#[test]
fn preset_solidworks() {
    check("solidworks", &[(Middle, NONE, Some(Orbit)), (Middle, CTRL, Some(Pan)), (Middle, SHIFT, Some(Zoom)), (Secondary, NONE, Some(Orbit))]);
}

/// Creo zooms in on a downward drag: the opposite of SolidWorks' Shift+middle.
#[test]
fn preset_creo() {
    check("creo", &[(Middle, NONE, Some(Orbit)), (Middle, SHIFT, Some(Pan)), (Middle, CTRL, Some(Zoom)), (Secondary, NONE, None)]);
    let down = |id: &str, m: Modifiers| {
        let mut h = harness_with(id);
        let c = vp_center(h.state());
        set_pos(&mut h, c);
        let d0 = h.state().state.cam.dist;
        button_mods(&mut h, Middle, c, true, m);
        set_pos(&mut h, c + egui::vec2(0.0, 40.0));
        let d1 = h.state().state.cam.dist;
        button_mods(&mut h, Middle, c + egui::vec2(0.0, 40.0), false, NONE);
        d1 - d0
    };
    let (creo, solidworks) = (down("creo", CTRL), down("solidworks", SHIFT));
    assert!(creo != 0.0 && solidworks != 0.0, "both drags zoom");
    assert!(creo.signum() != solidworks.signum(), "Creo's drag zoom runs the other way: {creo} vs {solidworks}");
}

#[test]
fn preset_catia() {
    check("catia", &[(Middle, NONE, Some(Pan)), (Middle, SHIFT, Some(Orbit)), (Middle, CTRL, Some(Zoom)), (Secondary, NONE, None)]);
    // Middle pans; holding left too orbits; letting left go with middle still down zooms.
    chord("catia", Primary, &[Some(Pan), Some(Orbit), Some(Zoom)]);
}

#[test]
fn preset_nx() {
    check("nx", &[(Middle, NONE, Some(Orbit)), (Middle, SHIFT, Some(Pan)), (Middle, CTRL, Some(Zoom)), (Secondary, NONE, None)]);
    chord("nx", Secondary, &[Some(Orbit), Some(Pan), Some(Orbit)]);
    chord("nx", Primary, &[Some(Orbit), Some(Zoom), Some(Orbit)]);
}

#[test]
fn preset_inventor() {
    check("inventor", &[(Middle, NONE, Some(Pan)), (Middle, SHIFT, Some(Orbit)), (Middle, CTRL, Some(Zoom)), (Secondary, NONE, Some(Orbit))]);
}

#[test]
fn preset_alias() {
    check(
        "alias",
        &[
            (Primary, shift_alt(), Some(Orbit)),
            (Middle, shift_alt(), Some(Pan)),
            (Secondary, shift_alt(), Some(Zoom)),
            (Middle, CTRL, Some(Zoom)),
            (Middle, NONE, Some(Pan)),
            (Secondary, NONE, Some(Orbit)),
        ],
    );
}

#[test]
fn preset_maya() {
    check("maya", &[(Primary, ALT, Some(Orbit)), (Middle, ALT, Some(Pan)), (Secondary, ALT, Some(Zoom)), (Middle, NONE, Some(Pan)), (Secondary, NONE, None)]);
}

#[test]
fn preset_blender() {
    check("blender", &[(Middle, NONE, Some(Orbit)), (Middle, SHIFT, Some(Pan)), (Middle, CTRL, Some(Zoom)), (Secondary, NONE, None)]);
}

#[test]
fn preset_tinkercad() {
    check("tinkercad", &[(Secondary, NONE, Some(Orbit)), (Secondary, SHIFT, Some(Pan)), (Middle, NONE, Some(Pan))]);
}

#[test]
fn preset_openscad() {
    check("openscad", &[(Primary, NONE, Some(Orbit)), (Secondary, NONE, Some(Pan)), (Middle, NONE, Some(Pan)), (Secondary, SHIFT, Some(Zoom)), (Middle, SHIFT, Some(Zoom))]);
}

#[test]
fn preset_freecad() {
    check("freecad", &[(Middle, NONE, Some(Pan)), (Secondary, NONE, None)]);
    chord("freecad", Secondary, &[Some(Pan), Some(Orbit), Some(Pan)]);
    chord("freecad", Primary, &[Some(Pan), Some(Orbit), Some(Pan)]);
}

#[test]
fn preset_hfss() {
    // #7559: a plain left drag moves no camera in a mapping shared with
    // SolidCraft ("A plain left drag still selects" in SolidCraft's own
    // HFSS test). Before #7559 it orbited by CamCraft's old fallback.
    check("hfss", &[(Primary, ALT, Some(Pan)), (Primary, shift_alt(), Some(Zoom)), (Primary, NONE, None)]);
}

/// A middle drag, then `other` held too, then `other` let go with the
/// middle button still down: the drag mode at each of the three steps.
/// The left press of a chord is no pick.
fn chord(id: &str, other: egui::PointerButton, want: &[Option<DragMode>; 3]) {
    let mut h = harness_with(id);
    let c = vp_center(h.state());
    let status0 = h.state().state.status.clone();
    set_pos(&mut h, c);
    button_mods(&mut h, Middle, c, true, NONE);
    set_pos(&mut h, c + egui::vec2(10.0, 0.0));
    assert_eq!(h.state().state.drag, want[0], "{id}: the middle drag alone");
    button_mods(&mut h, other, c + egui::vec2(10.0, 0.0), true, NONE);
    let before = reading(&h);
    set_pos(&mut h, c + egui::vec2(30.0, 12.0));
    assert_eq!(h.state().state.drag, want[1], "{id}: middle + {other:?}");
    assert_eq!(moved(&h, &before), want[1], "{id}: the camera for middle + {other:?}");
    button_mods(&mut h, other, c + egui::vec2(30.0, 12.0), false, NONE);
    set_pos(&mut h, c + egui::vec2(40.0, 20.0));
    assert_eq!(h.state().state.drag, want[2], "{id}: {other:?} let go, middle still down");
    button_mods(&mut h, Middle, c + egui::vec2(40.0, 20.0), false, NONE);
    h.run_steps(2);
    let st = &h.state().state;
    assert_eq!(st.drag, None, "{id}: the middle release ends the drag");
    assert_eq!(st.status, status0, "{id}: a chord is no pick");
    assert!(st.pending.is_empty(), "{id}: a chord queues no command");
}

/// Every mapping of the table has its test above, and the ids are
/// SolidCraft's (with CamCraft's own first).
#[test]
fn every_preset_has_a_test_and_the_default_is_camcraft() {
    let ids: Vec<&str> = NAV_PRESETS.iter().map(|p| p.id).collect();
    assert_eq!(
        ids,
        [
            "camcraft", "fusion", "right-drag-orbit", "solidworks", "creo", "catia", "nx", "inventor", "alias", "maya",
            "blender", "tinkercad", "openscad", "freecad", "hfss"
        ]
    );
    assert_eq!(DEFAULT_PRESET, "camcraft", "option a of #7549 until the maintainer answers");
    assert_eq!(nav_presets::preset(None).id, DEFAULT_PRESET);
    assert_eq!(nav_presets::preset(Some("no-such-mapping")).id, DEFAULT_PRESET);
    assert_eq!(nav_presets::checked(Some("no-such-mapping".into())).0, None, "an unknown id is the default");
    assert!(nav_presets::checked(Some("no-such-mapping".into())).1.is_some(), "and it is named");
}

/// The viewport's hint line names what the buttons do in the mapping in
/// force, and leaves out a button that the mapping does not bind.
#[test]
fn the_hint_line_reads_the_mapping() {
    use super::structural::painted;
    use crate::egui_app::viewport_layout::LEGEND;
    for (id, want) in [
        ("camcraft", LEGEND),
        // #7559: in a mapping shared with SolidCraft a plain left drag draws
        // the pick box, so the line says "box" there.
        ("fusion", "Mouse: left pick/box · middle pan · right orbit · wheel zoom · F fit"),
        ("blender", "Mouse: left pick/box · middle orbit · wheel zoom · F fit"),
        ("hfss", "Mouse: left pick/box · wheel zoom · F fit"),
        ("openscad", "Mouse: left pick/orbit · middle pan · right pan · wheel zoom · F fit"),
    ] {
        let h = harness_with(id);
        let texts = painted(&h);
        assert!(texts.iter().any(|(t, _)| t == want), "{id}: the hint line paints {want:?}");
        assert!(id == "camcraft" || !texts.iter().any(|(t, _)| t == LEGEND), "{id}: not the default's line");
    }
}

/// A latched viewport-bar tool owns every button whatever the mapping.
#[test]
fn a_latched_tool_still_owns_every_button() {
    let mut h = harness_with("fusion");
    h.state_mut().state.nav_tool = Some(DragMode::Zoom);
    drag_is(&mut h, Middle, NONE, Some(Zoom));
    drag_is(&mut h, Secondary, NONE, Some(Zoom));
    h.state_mut().state.nav_tool = Some(DragMode::Pan);
    drag_is(&mut h, Middle, SHIFT, Some(Pan));
}

/// The choice is kept in the preferences file, written only once chosen.
#[test]
fn the_mapping_round_trips_through_the_preferences_file() {
    use camcraft_app::prefs::ViewPrefs;
    let default = ViewPrefs::default().to_json();
    assert!(!default.contains("mouseMapping"), "no key until the person chooses");
    let chosen = ViewPrefs { mouse_mapping: Some("fusion".into()), ..ViewPrefs::default() };
    let text = chosen.to_json();
    assert!(text.contains("\"mouseMapping\": \"fusion\""), "{text}");
    let (back, notes) = ViewPrefs::from_json(&text).expect("the file reads back");
    assert_eq!(back.mouse_mapping.as_deref(), Some("fusion"));
    assert!(notes.is_empty());
}
