//! #7413: the tool shape window opens wide enough for its Profile tab -
//! no table heading, point value or note is cut off at the default size,
//! for Draw holder and Draw cutter in Custom - and the user can resize it:
//! the table grows with it, a narrow window puts the points under the
//! controls, the size stops at its minimum, and it stays for the session.
//! It opens clear of the Issues card that its refusal word points to.
//! Coarse layout only: a text is painted whole (not elided, inside its
//! clip), and where one part stands against another.
//! Gate map: covers ui::egui_app::kit_window, ui::egui_app::pages,
//! ui::egui_app::tool_profile_page, ui::egui_app::tool_cutter_page and
//! ui::egui_app::tool_points_grid.
//! Provenance: our own layout tests (#1953); no vendor material.

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::kittest::NodeT;

use super::*;

type H = Harness<'static, ShellUi>;

const TOOL: &str = "EM-0600-4FL";

/// The shape window on the Profile tab, in Custom, with the BT30 ER20
/// library holder in use (the report's view); Draw cutter when `cutter`.
fn profile(cutter: bool) -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
    h.run_steps(2);
    h.state_mut().state.pick_library_holder("BT30 ER20");
    h.state_mut().state.queue_apply_tool_holder();
    h.run_steps(3);
    h.get_by_label("Profile").click();
    h.run_steps(2);
    if cutter {
        h.get_by_label("Draw cutter").click();
        h.run_steps(2);
    }
    h.get_by_label("Custom").click();
    h.run_steps(4);
    h
}

fn window(h: &H) -> Rect {
    let title = format!("Tool shape: {TOOL}");
    h.query_all_by_role(Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some(title.as_str()))
        .map(|n| n.rect())
        .expect("the shape window is open")
}

/// Each painted text of the last frame: its text, rect, clip rect and
/// whether egui elided it.
fn texts(h: &H) -> Vec<(String, Rect, Rect, bool)> {
    fn walk(shape: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect, Rect, bool)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.visual_bounding_rect(), clip, t.galley.elided)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        walk(&s.shape, s.clip_rect, &mut out);
    }
    out
}

/// `want` (or, with `prefix`, a text that starts with it) is painted whole
/// inside the window: not elided, and inside its clip rect.
fn assert_whole(h: &H, want: &str, prefix: bool) {
    let win = window(h);
    let all = texts(h);
    let found: Vec<_> = all
        .iter()
        .filter(|(t, r, ..)| (t == want || prefix && t.starts_with(want)) && win.contains(r.center()))
        .collect();
    assert!(!found.is_empty(), "no painted {want:?} in the shape window {win:?}");
    for (t, r, clip, elided) in found {
        assert!(!elided, "{t:?} is cut off with an ellipsis");
        assert!(clip.expand(1.5).contains_rect(*r), "{t:?} at {r:?} is clipped by {clip:?}");
    }
}

/// The table's headings and every point value of `pts`, then `notes`.
fn assert_table_and_notes_whole(h: &H, pts: &[camcraft_app::spun::SpunPoint], notes: &[(&str, bool)]) {
    use crate::egui_app::tool_profile_page::points::{ARC_HEAD, HEIGHT_HEAD, RADIUS_HEAD, shown};
    assert!(pts.len() >= 2, "the outline has points");
    for head in [HEIGHT_HEAD, RADIUS_HEAD, ARC_HEAD] {
        assert_whole(h, head, false);
    }
    let u = h.state().state.units();
    for p in pts {
        for v in [p.z, p.r, p.arc] {
            assert_whole(h, &shown(v, u), false);
        }
    }
    // The last column: each row's remove button stands in the window.
    let win = window(h);
    for k in 1..=pts.len() {
        let bin = h.get_by_label(&crate::egui_app::tool_profile_page::points::remove_label(k)).rect();
        assert!(win.contains_rect(bin), "point {k}'s remove button {bin:?} leaves the window {win:?}");
    }
    for (note, prefix) in notes {
        assert_whole(h, note, *prefix);
    }
}

#[test]
fn draw_holder_shows_every_heading_value_and_note_whole_at_the_default_size() {
    let h = profile(false);
    let pts = h.state().state.tool_profile_ui.points.clone();
    assert!(pts.len() > 4, "the BT30 ER20 outline is drawn: {pts:?}");
    assert_table_and_notes_whole(
        &h,
        &pts,
        &[
            ("In use: library holder BT30 ER20. Edit a point to make it a drawn outline.", false),
            ("The holder is a turned shape: you edit one half of its outline. Parts that are not round are covered by a larger safe shape, never cut away.", false),
            ("in mm: height from the tip, radius from the axis; arc 0 is a line", false),
            ("holder Ø ", true),
        ],
    );
    // The side view widens with its column: its right-hand labels stand
    // past the table's last column, not at the old 260-point width.
    let gauge = texts(&h).into_iter().find(|(t, ..)| t.starts_with("gauge ")).map(|(_, r, ..)| r).expect("the side view's gauge label");
    let bin = h.get_by_label(&crate::egui_app::tool_profile_page::points::remove_label(1)).rect();
    assert!(gauge.right() > bin.left(), "the side view fills the column: gauge {gauge:?}, last column {bin:?}");
}

#[test]
fn draw_cutter_shows_every_heading_value_and_note_whole_at_the_default_size() {
    let h = profile(true);
    let pts = h.state().state.tool_cutter_ui.points.clone();
    assert_table_and_notes_whole(
        &h,
        &pts,
        &[
            ("in mm: height from the tip, radius from the axis; arc 0 is a line", false),
            ("cutter Ø ", true),
            // The parameter labels were cut ("cutte…", "shan…") at 560 points.
            ("cutter Ø", false),
            ("shank Ø", false),
            ("shank length", false),
        ],
    );
    // The short parameter labels stand on one line, as "flutes" does, not
    // one word to a line ("shank / length").
    let height = |want: &str| texts(&h).into_iter().find(|(t, ..)| t == want).map(|(_, r, ..)| r.height()).expect(want);
    let line = height("flutes");
    for label in ["cutter Ø", "shank Ø", "shank length"] {
        assert!(height(label) < line * 1.5, "{label:?} wraps: {} against one line {line}", height(label));
    }
}

fn pointer(h: &mut H, at: Pos2, pressed: Option<bool>) {
    h.input_mut().events.push(Event::PointerMoved(at));
    if let Some(pressed) = pressed {
        h.input_mut().events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    h.run();
}

/// Drag the window's lower right corner by `by`.
fn drag_corner(h: &mut H, by: Vec2) {
    let a = window(h).right_bottom() - Vec2::splat(2.0);
    pointer(h, a, None);
    pointer(h, a, Some(true));
    pointer(h, a + by * 0.5, None);
    pointer(h, a + by, None);
    pointer(h, a + by, Some(false));
    h.run_steps(3);
}

fn first_bin(h: &H) -> Rect {
    h.get_by_label(&crate::egui_app::tool_profile_page::points::remove_label(1)).rect()
}

#[test]
fn the_window_resizes_the_table_follows_and_the_size_stays_for_the_session() {
    let mut h = profile(false);
    let start = window(&h);
    let bin = first_bin(&h);
    let apply = h.get_by_label("Apply profile").rect();
    assert!(bin.left() > apply.right() && bin.top() < apply.bottom(), "at the default size the table stands beside the controls: {apply:?} / {bin:?}");

    // Wider: the window and the table grow (the last column moves right).
    drag_corner(&mut h, Vec2::new(120.0, 0.0));
    let wide = window(&h);
    assert!((wide.width() - start.width() - 120.0).abs() < 3.0, "the window follows the drag: {start:?} -> {wide:?}");
    assert!(first_bin(&h).right() > bin.right() + 60.0, "the table grows with the window");

    // Far too narrow: the window stops at its minimum width, and the
    // points go under the controls, one column.
    let min = crate::egui_app::tool_profile_page::WINDOW.min;
    drag_corner(&mut h, Vec2::new(-2000.0, 0.0));
    let narrow = window(&h);
    assert!((narrow.width() - min.x).abs() < 3.0, "the window stops at the width {}: {narrow:?}", min.x);
    let apply = h.get_by_label("Apply profile").rect();
    let bin = first_bin(&h);
    assert!(bin.top() > apply.bottom(), "a narrow window puts the points under the controls: {apply:?} / {bin:?}");
    assert!(narrow.contains_rect(bin), "the last column stays in the narrow window: {bin:?}");
    // Far too short: it stops at its minimum height; the body scrolls.
    drag_corner(&mut h, Vec2::new(0.0, -2000.0));
    let small = window(&h);
    assert!((small.size() - min).length() < 3.0, "the window stops at {min:?}: {small:?}");

    // A size the user chose stays when the window closes and opens again.
    drag_corner(&mut h, Vec2::new(200.0, 150.0));
    let chosen = window(&h);
    h.state_mut().state.close_tool_shape_editor();
    h.run_steps(2);
    assert!(h.query_all_by_role(Role::Window).all(|n| n.accesskit_node().label().as_deref() != Some("Tool shape: EM-0600-4FL")));
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
    h.run_steps(3);
    let again = window(&h);
    assert!((again.size() - chosen.size()).length() < 2.0, "the window opens again at {chosen:?}, not {again:?}");
}

/// With a Tool refusal the window's word points to the Issues card, so the
/// window opens clear of it: of the pill (the card folded, as it starts),
/// of the open card with its reason row, and of the card unfolded after the
/// window opened over the pill - on the Body and Profile tabs.
#[test]
fn the_window_opens_clear_of_the_issues_card_it_points_to() {
    const WHY: &str = "tool not updated: pinned-7413";
    for (open_card, unfold_later) in [(false, false), (true, false), (true, true)] {
        let mut h = shell_harness();
        h.run_steps(2);
        h.state_mut().state.refuse(crate::state::ErrorScope::Tool, WHY.to_owned());
        if open_card && !unfold_later {
            h.state_mut().dock.unfold(&Tab::Issues);
        }
        h.run_steps(3);
        crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
        h.run_steps(3);
        if unfold_later {
            h.state_mut().dock.unfold(&Tab::Issues);
            h.run_steps(3);
        }
        for tab in ["Body", "Profile"] {
            h.get_by_label(tab).click();
            h.run_steps(3);
            let win = window(&h);
            let card = h.state().dock.rect_of(&Tab::Issues);
            assert_eq!(card.is_some(), open_card, "the card is open only when unfolded");
            let issues = card.or_else(|| solidcraft_ui_registry::rect_of("viewport_status:row")).expect("the Issues card or its pill is drawn");
            assert!(!win.intersects(issues), "{tab} (unfolded later: {unfold_later}): the window {win:?} covers the Issues surface {issues:?}");
            if open_card {
                // The card's own reason row (the status toast is another slice's).
                let rows: Vec<Rect> = h.query_all_by_label_contains("pinned-7413").map(|n| n.rect()).filter(|r| issues.contains_rect(*r)).collect();
                assert!(!rows.is_empty() && rows.iter().all(|r| !win.intersects(*r)), "{tab}: the card's reason row {rows:?} is under the window {win:?}");
            }
        }
    }
}
