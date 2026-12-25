//! #1514: operation picking is a mode. A viewport click changes the open
//! operation's geometry only while its Geometry tab shows (or a pick row is
//! armed); on every other tab the selection is locked - the click changes
//! nothing and does not fall through to a model select that would swap the
//! dialog. The Geometry tab, and a tab whose pick row is armed, says
//! "Picking on". A tab with no pick control says nothing about picking
//! (#7628). The change itself stays an undoable command; the lock is ephemeral.
//! Provenance: our own pick-mode law test over our own shell; no vendor
//! material consulted.

use super::*;
use crate::interact::Mods;
use camcraft_app::operation::GeoSel;

const OFF: &str = "Picking off - selection locked";
const ON: &str = "Picking on - clicks edit the selection";

fn picks(h: &Harness<'static, ShellUi>) -> Vec<GeoSel> {
    let st = &h.state().state;
    let op = model::find_by_name(&st.world, "Contour1").expect("seed has Contour1");
    match model::operation_of(&st.world, &op).map(|o| o.src) {
        Some(SrcRef::Selection(items)) => items,
        _ => Vec::new(),
    }
}

/// Contour1 open in Face mode, and a pixel over a face it does not hold.
fn open_with_other_face() -> (Harness<'static, ShellUi>, egui::Pos2, GeoSel) {
    let mut h = shell_harness();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run();
    h.state_mut().state.geo_pick = GeoPick::Face;
    h.run();
    let held = picks(&h);
    let sh = h.state();
    let ([x0, y0], [x1, y1]) = sh.state.viewport_rect;
    let (w, hgt) = (x1 - x0, y1 - y0);
    for q in [[60.0, 30.0, 15.0], [30.0, 0.0, 15.0], [0.0, 30.0, 15.0], [30.0, 60.0, 15.0], [30.0, 30.0, 30.0]] {
        let Some(uv) = interact::project_uv(&sh.state.cam.mvp(f64::from(w / hgt)), q) else { continue };
        let p = egui::pos2(x0 + uv[0] * w, y0 + uv[1] * hgt);
        let ask = crate::feature_click::ask(&sh.state, Mods::default());
        if let Some((found, Some(feature))) = crate::feature_click::feature_at(&sh.state, [p.x, p.y], ask) {
            let g = GeoSel { entity: found.entity, feature };
            if !held.contains(&g) {
                return (h, p, g);
            }
        }
    }
    panic!("no visible face other than Contour1's picks: {held:?}");
}

/// #5502: open only the section `sec` (the Contour page folds the rest).
fn show_only(h: &mut Harness<'static, ShellUi>, sec: usize) {
    let st = &mut h.state_mut().state;
    let kind = st.op_ui.params.kind();
    st.op_groups.show_only(kind, sec);
    st.op_tab = sec;
}

fn painted_has(h: &Harness<'static, ShellUi>, want: &str) -> bool {
    h.query_all_by_label(want).next().is_some()
}

/// #5890: Face mode says in view, not only in a tooltip, what a plain and a
/// double click take; the other modes do not show that line.
#[test]
fn face_mode_shows_the_one_face_and_tangent_faces_hint_in_view() {
    let hint = "Click: one face · Double-click: tangent faces";
    let (mut h, _, _) = open_with_other_face();
    assert!(painted_has(&h, hint), "Face mode paints the hint line");
    h.state_mut().state.geo_pick = GeoPick::Edge;
    h.run_steps(2);
    assert!(!painted_has(&h, hint), "Edge mode keeps its own hint");
}

#[test]
fn a_viewport_click_on_another_tab_leaves_the_selection_and_the_dialog_alone() {
    let (mut h, p, _) = open_with_other_face();
    let before = picks(&h);
    show_only(&mut h, 1); // Heights
    h.run_steps(2);
    assert!(interact::op_pick_locked(&h.state().state), "Heights locks the selection");
    click_viewport(&mut h, p);
    assert_eq!(picks(&h), before, "the locked click changed no geometry");
    let st = &h.state().state;
    assert_eq!(st.op_ui.name, "Contour1", "and did not swap the open dialog");
    assert!(st.pending.is_empty(), "no command queued, no Select");
    // Model mode: the same click must not fall through to a model select.
    h.state_mut().state.geo_pick = GeoPick::Model;
    h.run_steps(2);
    click_viewport(&mut h, p);
    assert_eq!(h.state().state.op_ui.name, "Contour1", "no model select closes the dialog");
    assert_eq!(picks(&h), before);
}

#[test]
fn the_same_click_on_the_geometry_tab_changes_the_picks_and_undo_restores_them() {
    let (mut h, p, face) = open_with_other_face();
    let before = picks(&h);
    assert_eq!(h.state().state.op_tab, 0, "the Geometry tab shows");
    assert!(!interact::op_pick_locked(&h.state().state));
    click_viewport(&mut h, p);
    assert_eq!(picks(&h), vec![face], "the click replaced the pick");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    assert_eq!(picks(&h), before, "undo restores the earlier selection");
}

#[test]
fn an_armed_boundary_row_unlocks_picking_off_the_geometry_tab() {
    let (mut h, _, _) = open_with_other_face();
    show_only(&mut h, 1);
    h.run_steps(2);
    assert!(interact::op_pick_locked(&h.state().state));
    h.state_mut().state.boundary_pick = Some(crate::state::BoundaryPick::Open);
    assert!(!interact::op_pick_locked(&h.state().state), "an armed pick row is picking on");
}

/// Each exemption starts with a fresh locked shell. Do not run a frame
/// after arming a setup draft: hidden setup rows correctly pause it.
fn locked_harness() -> Harness<'static, ShellUi> {
    let (mut h, _, _) = open_with_other_face();
    show_only(&mut h, 1); // Heights, not Geometry
    h.run_steps(2);
    assert!(interact::op_pick_locked(&h.state().state));
    h
}

#[test]
fn an_armed_locate_draft_unlocks_picking_off_the_geometry_tab() {
    let mut h = locked_harness();
    let st = &mut h.state_mut().state;
    st.locate_pick = Some(crate::locate_pick::LocateDraft::default());
    assert!(!interact::op_pick_locked(st), "the locate draft alone unlocks picking");
    st.locate_pick = None;
    assert!(interact::op_pick_locked(st));
}

#[test]
fn an_armed_points_draft_unlocks_picking_off_the_geometry_tab() {
    let mut h = locked_harness();
    let st = &mut h.state_mut().state;
    crate::points_pick::arm(st, "Setup1");
    assert!(!interact::op_pick_locked(st), "the points draft alone unlocks picking");
    crate::points_pick::disarm(st);
    assert!(interact::op_pick_locked(st));
}

#[test]
fn an_armed_wcs_circle_unlocks_picking_off_the_geometry_tab() {
    let mut h = locked_harness();
    let st = &mut h.state_mut().state;
    st.wcs_ui.pick_circle = true;
    assert!(!interact::op_pick_locked(st), "the WCS circle pick alone unlocks picking");
    st.wcs_ui.pick_circle = false;
    assert!(interact::op_pick_locked(st));
}

#[test]
fn a_collecting_wcs_draft_unlocks_picking_off_the_geometry_tab() {
    let mut h = locked_harness();
    let st = &mut h.state_mut().state;
    crate::wcs_pick::arm(st, "Setup1");
    assert!(!interact::op_pick_locked(st), "the WCS draft alone unlocks picking");
    crate::wcs_pick::pause(st);
    assert!(st.wcs_pick.is_some(), "a paused draft still exists");
    assert!(interact::op_pick_locked(st), "a paused WCS draft does not unlock picking");
}

#[test]
fn a_collecting_plane_draft_unlocks_picking_off_the_geometry_tab() {
    let mut h = locked_harness();
    let st = &mut h.state_mut().state;
    crate::plane_pick::arm(st, "Setup1");
    assert!(!interact::op_pick_locked(st), "the plane draft alone unlocks picking");
    crate::plane_pick::pause(st);
    assert!(st.plane_pick.is_some(), "a paused draft still exists");
    assert!(interact::op_pick_locked(st), "a paused plane draft does not unlock picking");
}

#[test]
fn a_collecting_axis_draft_unlocks_picking_off_the_geometry_tab() {
    let mut h = locked_harness();
    let st = &mut h.state_mut().state;
    crate::axis_pick::arm(st, "Setup1", camcraft_app::pick::InPlaneAxis::Y);
    assert!(!interact::op_pick_locked(st), "the axis draft alone unlocks picking");
    crate::axis_pick::disarm(st);
    assert!(st.axis_pick.is_some(), "a disarmed draft still exists");
    assert!(interact::op_pick_locked(st), "a disarmed axis draft does not unlock picking");
}

#[test]
fn an_armed_start_exit_pick_unlocks_picking_off_the_geometry_tab() {
    let mut h = locked_harness();
    let st = &mut h.state_mut().state;
    let kind = st.op_ui.params.kind();
    st.op_groups.show_only(kind, super::super::op_tabs::SEC_LEADS); // #5502
    st.op_tab = super::super::op_tabs::SEC_LEADS;
    assert!(interact::op_pick_locked(st));
    crate::start_exit_pick::arm(st, crate::start_exit_pick::StartExitRole::Start);
    assert!(crate::start_exit_pick::collecting(st));
    assert!(!interact::op_pick_locked(st), "the Start/Exit pick alone unlocks picking");
    crate::start_exit_pick::disarm(st);
    assert!(interact::op_pick_locked(st));
}

#[test]
fn a_modified_box_drag_is_disarmed_while_picking_is_locked() {
    for mode in [GeoPick::Edge, GeoPick::Face] {
        for mods in [Modifiers::COMMAND, Modifiers::SHIFT] {
            let mut h = locked_harness();
            h.state_mut().state.geo_pick = mode;
            h.run();
            let before = picks(&h);
            press_and_drag(&mut h, mods);
            assert!(interact::op_pick_locked(&h.state().state));
            assert_eq!(h.state().state.pick_box, None, "a locked drag must not start a pick box: {mode:?}, {mods:?}");
            release_drag(&mut h, mods);
            assert_eq!(h.state().state.pick_box, None);
            assert_eq!(picks(&h), before, "the locked drag changes no geometry");
            assert_eq!(h.state().state.op_ui.name, "Contour1", "the dialog stays open");
            assert!(h.state().state.pending.is_empty(), "the drag leaves no selection command");
            // Positive control: the same mode and modifier arm on Geometry.
            show_only(&mut h, 0);
            assert!(crate::box_pick::armed(&h.state().state, mods.into()));
        }
    }
}

#[test]
fn the_dialog_says_whether_picking_is_on_or_off() {
    let (mut h, _, _) = open_with_other_face();
    assert!(painted_has(&h, ON), "Geometry tab: picking on");
    assert!(!painted_has(&h, OFF));
    // #7628: Heights, Passes and Feeds have no pick control, so they draw
    // no picking line. The selection stays locked.
    for (sec, name) in [
        (super::super::op_tabs::SEC_HEIGHTS, "Heights"),
        (super::super::op_tabs::SEC_PASSES, "Passes"),
        (super::super::op_tabs::SEC_FEEDS, "Feeds"),
    ] {
        show_only(&mut h, sec);
        h.run_steps(2);
        assert!(interact::op_pick_locked(&h.state().state), "{name} still locks the selection");
        assert!(!painted_has(&h, OFF), "{name} has no pick control, so no picking line");
        assert!(!painted_has(&h, ON), "{name} does not say picking is on");
    }
}

#[test]
fn an_armed_boundary_row_keeps_the_picking_on_line() {
    let (mut h, _, _) = open_with_other_face();
    show_only(&mut h, super::super::op_tabs::SEC_HEIGHTS);
    h.run_steps(2);
    assert!(!painted_has(&h, ON), "Heights starts with no picking line");
    h.state_mut().state.boundary_pick = Some(crate::state::BoundaryPick::Open);
    h.run_steps(2);
    assert!(!interact::op_pick_locked(&h.state().state), "an armed pick row unlocks picking");
    assert!(painted_has(&h, ON), "an armed pick row keeps the picking-on line");
    assert!(!painted_has(&h, OFF));
}

/// The live viewport's inner box corners: a quarter in from each side.
fn drag_ends(h: &Harness<'static, ShellUi>) -> (egui::Pos2, egui::Pos2) {
    // Use the live viewport bounds, not fixed screen coordinates.
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    let a = egui::pos2(x0 + (x1 - x0) * 0.25, y0 + (y1 - y0) * 0.25);
    let b = egui::pos2(x0 + (x1 - x0) * 0.75, y0 + (y1 - y0) * 0.75);
    (a, b)
}

fn button(pos: egui::Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers }
}

/// Press the left button with `mods` and drag across the viewport, not released.
fn press_and_drag(h: &mut Harness<'static, ShellUi>, mods: Modifiers) {
    let (a, b) = drag_ends(h);
    h.input_mut().events.push(Event::ModifiersChanged(mods));
    h.input_mut().events.push(Event::PointerMoved(a));
    h.run();
    h.input_mut().events.push(button(a, true, mods));
    h.run();
    h.input_mut().events.push(Event::PointerMoved(a + (b - a) * 0.5));
    h.run();
    h.input_mut().events.push(Event::PointerMoved(b));
    h.run();
}

fn release_drag(h: &mut Harness<'static, ShellUi>, mods: Modifiers) {
    let (_, b) = drag_ends(h);
    h.input_mut().events.push(button(b, false, mods));
    h.run_steps(2);
}

/// #5866: with the Leads tab's Start/Exit pick collecting, a Ctrl/Shift
/// box drag in Edge or Face mode belongs to that pick, not to the box
/// select: no pick box, no `SetOperationGeometry`, the machining geometry
/// stays and the Start/Exit pick stays armed.
#[test]
fn a_start_exit_pick_owns_a_modified_box_drag() {
    for mode in [GeoPick::Edge, GeoPick::Face] {
        for mods in [Modifiers::COMMAND, Modifiers::SHIFT] {
            let (mut h, _, _) = open_with_other_face();
            h.state_mut().state.geo_pick = mode;
            show_only(&mut h, super::super::op_tabs::SEC_LEADS);
            let role = crate::start_exit_pick::StartExitRole::Start;
            crate::start_exit_pick::arm(&mut h.state_mut().state, role);
            h.run_steps(2);
            assert!(crate::start_exit_pick::collecting(&h.state().state), "Start/Exit collects on Leads");
            let before = picks(&h);
            press_and_drag(&mut h, mods);
            assert_eq!(h.state().state.pick_box, None, "Start/Exit owns the drag: {mode:?}, {mods:?}");
            release_drag(&mut h, mods);
            let geometry_cmd = h.state().state.pending.iter()
                .any(|c| matches!(c, crate::state::CommandKind::SetOperationGeometry { .. }));
            assert!(!geometry_cmd, "no geometry command queued: {mode:?}, {mods:?}");
            assert_eq!(picks(&h), before, "the machining geometry stays: {mode:?}, {mods:?}");
            assert!(h.state().state.op_ui.start_exit_pick.is_some(), "the Start/Exit pick stays armed");
        }
    }
}

/// #5866 control: the same drag with no collector armed, on the Geometry
/// tab, is the ordinary box select and does add to the operation geometry.
#[test]
fn an_ordinary_modified_box_drag_adds_operation_geometry() {
    for mode in [GeoPick::Edge, GeoPick::Face] {
        let (mut h, _, _) = open_with_other_face();
        h.state_mut().state.geo_pick = mode;
        h.run();
        let before = picks(&h);
        press_and_drag(&mut h, Modifiers::COMMAND);
        assert!(h.state().state.pick_box.is_some(), "the ordinary drag draws a pick box: {mode:?}");
        release_drag(&mut h, Modifiers::COMMAND);
        let after = picks(&h);
        assert!(after.len() > before.len(), "the box adds geometry: {mode:?} {before:?} -> {after:?}");
        assert!(before.iter().all(|g| after.contains(g)), "the box only adds: {mode:?}");
    }
}

/// #5866: before/after evidence. The shell at 1366x768, dark and light,
/// with the Leads tab's Start/Exit pick armed and a Ctrl+drag held in the
/// viewport in Edge mode: before the fix the pick box is drawn, after it
/// the drag is the camera's. Opt-in: an ignored test that writes PNGs only
/// when `CAMCRAFT_5866_SHOTS_OUT` names a folder; asserts nothing.
/// Provenance: our own test, specced from the egui_kittest vendored
/// sources; no HSMWorks material involved.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_5866_SHOTS_OUT"]
fn render_pick_routing_evidence_5866() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_5866_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let mods = Modifiers::COMMAND;
    for theme in ["dark", "light"] {
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        h.run_steps(3);
        crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
        h.run();
        h.state_mut().state.geo_pick = GeoPick::Edge;
        show_only(&mut h, super::super::op_tabs::SEC_LEADS);
        crate::start_exit_pick::arm(&mut h.state_mut().state, crate::start_exit_pick::StartExitRole::Start);
        h.run_steps(3);
        let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
        let a = egui::pos2(x0 + (x1 - x0) * 0.25, y0 + (y1 - y0) * 0.25);
        let b = egui::pos2(x0 + (x1 - x0) * 0.75, y0 + (y1 - y0) * 0.75);
        let btn = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: mods };
        h.input_mut().events.push(Event::ModifiersChanged(mods));
        h.input_mut().events.push(Event::PointerMoved(a));
        h.run();
        h.input_mut().events.push(btn(a, true));
        h.run();
        h.input_mut().events.push(Event::PointerMoved(a + (b - a) * 0.5));
        h.run();
        h.input_mut().events.push(Event::PointerMoved(b));
        h.run_steps(2);
        let tag = std::env::var("CAMCRAFT_5866_SHOTS_TAG").unwrap_or_else(|_| "after".to_owned());
        h.render().expect("render").save(out.join(format!("{tag}_{theme}_1366.png"))).expect("save image");
    }
}
