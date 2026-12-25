//! The bottom bar's laws (#1198): the camera buttons, the ribbon size and
//! the combined Move and Rotate handles (#2624).
//! Provenance: our own tests over our own bar.
//! Gate map: covers ui::egui_app::viewport_bar.

use super::*;

#[test]
fn camera_buttons_flip_the_viewer_and_latch_a_tool() {
    // Projection: flips perspective <-> orthographic, the View
    // door's radios' true twin.
    let mut state = State::new();
    let p0 = state.cam.projection;
    act(&mut state, Nav::Projection);
    assert_ne!(state.cam.projection, p0, "the projection must flip");
    assert!(state.status.contains("orthographic"), "{:?}", state.status);
    act(&mut state, Nav::Projection);
    assert_eq!(state.cam.projection, p0, "one more press flips back");
    // The tool buttons latch once on and once off, and say so.
    for (nav, tool, word) in [
        (Nav::Orbit, DragMode::Orbit, "orbit"),
        (Nav::Pan, DragMode::Pan, "pan"),
        (Nav::Zoom, DragMode::Zoom, "zoom"),
    ] {
        let mut state = State::new();
        act(&mut state, nav);
        assert_eq!(state.nav_tool, Some(tool));
        assert!(state.status.contains(word), "{:?}", state.status);
        // Latching a different tool replaces the first.
        act(&mut state, if matches!(nav, Nav::Zoom) { Nav::Orbit } else { Nav::Zoom });
        assert_ne!(state.nav_tool, Some(tool));
        // The second press on the same tool latches off.
        act(&mut state, nav);
        assert_eq!(state.nav_tool, Some(tool));
        act(&mut state, nav);
        assert_eq!(state.nav_tool, None);
        assert_eq!(state.status, NAV_TOOL_CLEAR);
    }
}

/// #2818: the Display button opens and closes the menu and sits next to
/// the wireframe switch. The switch still gives wireframe in one press from
/// each of the four modes, and one more press gives the default mode.
#[test]
fn display_button_toggles_the_menu_and_wire_works_from_each_mode() {
    let mut state = State::new();
    act(&mut state, Nav::Display);
    assert!(state.display_menu_open);
    act(&mut state, Nav::Display);
    assert!(!state.display_menu_open);
    let at = |k: Nav| NAVS.iter().position(|n| *n == k);
    assert_eq!(at(Nav::Display), at(Nav::Wire).map(|i| i + 1));
    for mode in [DisplayMode::ShadedEdges, DisplayMode::Shaded, DisplayMode::ShadedHiddenEdges] {
        state.display = mode;
        act(&mut state, Nav::Wire);
        assert_eq!(state.display, DisplayMode::Wireframe, "from {mode:?}");
        act(&mut state, Nav::Wire);
        assert_eq!(state.display, DisplayMode::ShadedEdges);
    }
    // #2636: the see-through wireframe is a wireframe: one press leaves it.
    state.display = DisplayMode::WireframeSeeThrough;
    act(&mut state, Nav::Wire);
    assert_eq!(state.display, DisplayMode::ShadedEdges);
    assert!(state.pending.is_empty(), "view state, never a command");
}

/// #6191: the pill's exact width, centre and bottom-edge pins left (pixel
/// only); the pill stands in the pane and holds each of its buttons.
#[test]
fn bar_fits_its_buttons() {
    assert_eq!(NAVS.len(), NAV_COUNT, "NAV_COUNT counts every kind");
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 600.0));
    let bar = bar_rect(pane);
    assert!(pane.contains_rect(bar), "the pill {bar:?} stands in the pane {pane:?}");
    let kids = buttons(bar);
    assert_eq!(kids.len(), super::super::viewport_toolbar::default_bar().len());
    assert!(kids.iter().all(|(_, r)| bar.contains(r.min) && bar.contains(r.max)));
}

/// #5892: the pill holds Display and the default toolbar buttons, in the
/// default order, each with an accessible name.
#[test]
fn the_pill_holds_display_and_the_default_toolbar_buttons() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1366.0, 768.0));
    let kinds: Vec<Nav> = buttons(bar_rect(pane)).iter().map(|(k, _)| *k).collect();
    assert_eq!(kinds, super::super::viewport_toolbar::default_bar());
    assert!(kinds.iter().all(|k| !label(*k).is_empty()), "each button has a name");
}

/// #5497: at 1024 x 640 with both panes open the view room is about 450 px:
/// the pill is there and every button is reachable, directly or through the
/// Display menu. On a narrower room the pill shrinks to the Display button,
/// and it never goes away.
#[test]
fn a_narrow_view_keeps_the_pill_and_every_button_reachable() {
    for w in [1366.0_f32, 450.0, 300.0, 200.0, crate::egui_app::viewport_hud::min_width()] {
        let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, 640.0));
        let hud = crate::egui_app::viewport_hud::Hud::new(pane);
        let hud = hud.unwrap_or_else(|| panic!("a {w} px view room has its pill"));
        let d = hud.nav_rect(Nav::Display);
        assert!(d != egui::Rect::ZERO && hud.bar.contains(d.min) && hud.bar.contains(d.max), "{w}: Display is drawn");
        for kind in NAVS {
            let direct = hud.nav_rect(kind) != egui::Rect::ZERO;
            let in_menu = MENU_TOOLS.contains(&kind)
                || (is_compact(pane) && super::super::viewport_toolbar::DEFAULT.contains(&kind))
                // A button off the bar is one the person can put there.
                || super::super::viewport_toolbar::CATALOGUE.contains(&kind)
                || matches!(kind, Nav::Axes | Nav::Projection);
            assert!(direct || in_menu, "{kind:?} is out of reach at {w} px");
        }
        assert_eq!(is_compact(pane), w < FULL_W + 48.0);
    }
}

/// #5497: every toggle that left the pill is a row of the Display menu and
/// keeps its effect (the row calls the button's own `act`).
#[test]
fn every_old_toggle_is_still_in_the_display_menu() {
    for kind in MENU_TOOLS {
        assert!(!PILL_NAVS.contains(&kind), "{kind:?} is not in the pill");
        assert!(!label(kind).is_empty() && !tooltip(kind, &State::new()).is_empty());
        let mut state = State::new();
        assert!(!is_active(&state, kind));
        act(&mut state, kind);
        assert!(is_active(&state, kind), "{kind:?} turns on");
    }
}

#[test]
fn move_gizmo_shows_arrows_and_rings_together() {
    let mut state = State::new();
    act(&mut state, Nav::Rotate);
    assert!(state.rotate_handles && !state.move_handles);
    assert_eq!(state.status, rotate_label(true));
    act(&mut state, Nav::Move);
    assert!(state.move_handles && state.rotate_handles, "Move shows arrows and rings together");
    act(&mut state, Nav::Rotate);
    assert!(state.move_handles && state.rotate_handles, "Rotate keeps both handle sets while Move is on");
    assert!(state.handle_bar.turn_value, "Rotate selects the angle editor while Move is on");
    act(&mut state, Nav::Move);
    assert!(!state.move_handles && !state.rotate_handles, "Move off clears both handle sets");
    act(&mut state, Nav::Rotate);
    assert!(state.rotate_handles && !state.move_handles, "Rotate on puts Move off");
    act(&mut state, Nav::Rotate);
    assert!(!state.rotate_handles && !state.move_handles);
    assert_eq!(state.status, rotate_label(false));
    assert!(state.pending.is_empty(), "a mode is view state, never a command");
    // Rotate sits right after Move in the bar.
    let at = |k: Nav| NAVS.iter().position(|n| *n == k);
    assert_eq!(at(Nav::Rotate), at(Nav::Move).map(|i| i + 1));
}

#[test]
fn move_glyph_shows_a_part_body_while_pan_shows_only_arrows() {
    let has_body = |nav| {
        let ctx = egui::Context::default();
        let state = State::new();
        let rect = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(NAV_PX, NAV_PX));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            draw(ui, rect.expand(6.0), &[(nav, rect)], &state, None);
        });
        let body = out.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(r)
                if r.stroke.width > 1.0
                    && r.rect.width() < NAV_PX * 0.65
                    && r.rect.height() < NAV_PX * 0.65)
        });
        out.textures_delta.clear();
        body
    };
    assert!(has_body(Nav::Move), "Move shows the part that its handles move");
    assert!(!has_body(Nav::Pan), "Pan remains a camera navigation glyph");
}

/// Render actual hover text, rather than checking a table that draw might not use.
fn hover_text(kind: Nav, supplied_hover: bool, outside: bool) -> String {
    fn collect(shape: &egui::Shape, text: &mut String) {
        match shape {
            egui::Shape::Text(t) => {
                text.push_str(t.galley.text());
                text.push('\n');
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, text);
                }
            }
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let state = State::new();
    let pane = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
    let bar = bar_rect(pane);
    let nav = buttons(bar);
    let target = nav.iter().find(|(button, _)| *button == kind).unwrap().1.center();
    let pointer = if outside { pane.center() } else { target };
    let mut text = String::new();
    for frame in 0..5 {
        let input = egui::RawInput {
            screen_rect: Some(pane),
            time: Some(f64::from(frame)),
            events: vec![egui::Event::PointerMoved(pointer)],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            draw(ui, bar, &nav, &state, supplied_hover.then_some(pointer));
        });
        text.clear();
        for shape in &output.shapes {
            collect(&shape.shape, &mut text);
        }
        output.textures_delta.clear();
    }
    text
}

#[test]
fn every_bottom_toolbar_button_explains_its_action_on_hover() {
    let expected = [
        (Nav::Frame, "Frame all", "Fit the whole document in the view."),
        (Nav::Iso, "Isometric view", "Look at the model from an isometric angle."),
        (Nav::Wire, "Wireframe", "Switch between shaded edges and wireframe."),
        (Nav::Display, "Display", "Open or close the menu of display modes and graphics."),
        (Nav::Paths, "Toolpaths", "Show or hide all cached toolpaths."),
        (Nav::Axes, "World axes", "Show or hide the world origin axes."),
        (Nav::PickThrough, "Pick through", "Allow selection through the part."),
        (Nav::Move, "Move target", "Show handles to move the selected part or model group."),
        (Nav::Rotate, "Rotate target", "Show rings to rotate the selected part or model group."),
        (Nav::Projection, "Projection", "Switch between perspective and orthographic views."),
        (Nav::Orbit, "Orbit", "Mouse drag turns the camera around the model."),
        (Nav::Pan, "Pan", "Mouse drag moves the view sideways."),
        (Nav::Zoom, "Zoom", "Mouse drag moves the camera closer or farther."),
        (Nav::Front, "Front view", "Look at the model from the front."),
        (Nav::Back, "Back view", "Look at the model from the back."),
        (Nav::Left, "Left view", "Look at the model from the left."),
        (Nav::Right, "Right view", "Look at the model from the right."),
        (Nav::Top, "Top view", "Look down at the model from above."),
        (Nav::Bottom, "Bottom view", "Look up at the model from below."),
        (Nav::Generate, "Generate", "Generate the selected operation's toolpath"),
        (Nav::Simulate, "Simulate", "Simulate the tool moves"),
        (Nav::Post, "Post", "Post the NC program"),
    ];
    assert_eq!(expected.len(), NAVS.len());
    let mut missing = Vec::new();
    for (kind, name, action) in expected {
        if !super::super::viewport_toolbar::default_bar().contains(&kind) {
            assert!(tooltip(kind, &State::new()).contains(action), "{kind:?} menu row tooltip");
            continue;
        }
        let text = hover_text(kind, true, false);
        if !text.contains(name) || !text.contains(action) {
            missing.push(format!("{kind:?}: expected {name:?} and {action:?}; painted: {text:?}"));
        }
    }
    assert!(missing.is_empty(), "missing tooltips:\n{}", missing.join("\n"));
}

#[test]
fn bottom_toolbar_does_not_show_tooltips_outside_or_when_hover_is_suppressed() {
    // The bar paints the Display button's word in each frame; that is no
    // tooltip.
    let quiet = |text: String| text.trim() == DISPLAY_WORD;
    for kind in super::super::viewport_toolbar::default_bar() {
        assert!(quiet(hover_text(kind, true, true)), "{kind:?}: pointer outside toolbar");
        assert!(quiet(hover_text(kind, false, false)), "{kind:?}: hover suppressed during drag");
    }
}

#[test]
fn expanded_bar_contains_controls_without_touching_buttons() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 600.0));
    let base = bar_rect(pane);
    assert_eq!(panel_rect(pane, false), base);
    let panel = panel_rect(pane, true);
    assert!(panel.contains(base.min) && panel.contains(base.max));
    assert!(panel.min.y < base.min.y, "expanded bar grows upward");
    let ctrl = controls_rect(panel);
    assert!(panel.contains(ctrl.min) && panel.contains(ctrl.max));
    for (_, btn) in buttons(base) {
        assert!(!ctrl.intersects(btn), "controls {ctrl:?} must not intersect nav button {btn:?}");
    }
    let ctx = egui::Context::default();
    let mut state = State::new();
    state.move_handles = true;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        controls::draw(ui, &mut state, ctrl);
    });
    out.textures_delta.clear();
}

#[test]
fn expanded_controls_remain_inside_a_narrow_viewport() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(420.0, 420.0));
    let panel = panel_rect(pane, true);
    let controls = controls_rect(panel);
    assert!(pane.contains(panel.min) && pane.contains(panel.max));
    assert!(pane.contains(controls.min) && pane.contains(controls.max));
    let mut state = State::new();
    state.move_handles = true;
    state.rotate_handles = true;
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        controls::draw(ui, &mut state, controls);
    });
    assert!(
        output
            .shapes
            .iter()
            .any(|shape| matches!(&shape.shape, egui::Shape::Text(_))),
        "the axis and snap controls still paint in the narrow strip"
    );
    output.textures_delta.clear();
}

#[test]
fn typed_move_and_turn_respect_units_and_refuse_bad_input() {
    let mut state = State::new();
    let mesh = camcraft_app::geometry::cube(
        camcraft_app::geometry::Point3::new(0.0, 0.0, 0.0),
        camcraft_app::geometry::Point3::new(20.0, 20.0, 20.0),
    );
    state.history.execute(&state.world, camcraft_app::commands::ImportModel::from_mesh("part", mesh));
    state.pending.push_back(crate::state::CommandKind::Select(Some("part".into())));
    state.drain_actions();
    state.pending.push_back(crate::state::CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    state.drain_actions();
    state.history.mark_clean();
    // Typing 0.5 in inch mode moves 12.7 mm exactly along Z.
    state.handle_bar.axis = 2;
    state.handle_bar.move_draft = "0.5".into();
    controls::apply_move_text(&mut state);
    state.drain_actions();
    let e = camcraft_app::model::find_by_name(&state.world, "part").expect("part");
    let pos = camcraft_app::model::transform_of(&state.world, &e).unwrap_or_default().pos;
    assert!((pos.z - 12.7).abs() < 1e-12, "0.5 in = 12.7 mm, got {}", pos.z);
    assert!(state.history.is_dirty());
    // Zero and non-finite inputs queue nothing.
    state.history.mark_clean();
    state.handle_bar.move_draft = "0".into();
    controls::apply_move_text(&mut state);
    state.handle_bar.rotate_draft = "NaN".into();
    controls::apply_turn_text(&mut state);
    state.drain_actions();
    assert!(!state.history.is_dirty());
    assert!(state.status.contains("part not turned"), "{}", state.status);
}

#[path = "viewport_bar_tooltip_tests.rs"]
mod tooltip_tests;


/// #5231: the ribbon has revD's card corners (radius 8, not round ends), at
/// rest and when the Move / Rotate controls row extends it; each button
/// stays inside the corner curve.
#[test]
fn the_ribbon_has_revd_card_corners_at_rest_and_extended() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 600.0));
    let bar = bar_rect(pane);
    let r = pill_radius();
    assert!((r - 8.0).abs() < 1e-6, "revD's card radius");
    assert!(r < bar.height() * 0.5, "not round ends");
    for (_, b) in buttons(bar) {
        assert!(bar.contains_rect(b), "button {b:?} is inside the ribbon");
    }
    assert!(bar.max.y <= pane.max.y - HINT_ROW, "the pill leaves the hint line its row");
}

/// #5231: the Display button is wide, carries the word "Display" and keeps
/// its place; the buttons after it shift right and the row stays inside the
/// ribbon.
#[test]
fn the_display_button_is_wide_and_the_row_stays_in_the_ribbon() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 600.0));
    let bar = bar_rect(pane);
    let row = buttons(bar);
    let (_, d) = row.iter().find(|(k, _)| *k == Nav::Display).expect("the Display button");
    assert!((d.width() - DISPLAY_W).abs() < 1e-6, "the Display button has room for its word");
    assert_eq!(DISPLAY_WORD, "Display");
    for pair in row.windows(2) {
        assert!(pair[0].1.max.x + NAV_GAP - 1e-4 <= pair[1].1.min.x, "buttons do not overlap: {pair:?}");
    }
    let last = row.last().expect("buttons").1;
    assert!((bar.max.x - PAD - last.max.x).abs() < 1e-3, "the last button ends at the ribbon's padding");
}
