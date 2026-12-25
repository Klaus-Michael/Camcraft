//! #659 (SolidCraft look, PR 4): the 1366x768 layout keeps the ribbon's
//! group captions and the 2D Pocket page's first section header in view
//! at the SolidCraft type sizes. Coarse layout only: a text is painted,
//! not elided, and inside its clip rect - no position, size or colour.
//! Gate map: covers ui::egui_app::panes::ribbon_layout, ui::egui_app::painted,
//! ui::egui_app::op_page and ui::egui_app::feeds_page.
//! Provenance: our own layout tests (#1953) and the PR 4 screenshots.

use egui::accesskit::Role;

use super::*;

type H = Harness<'static, ShellUi>;

/// The common laptop screen the PR 4 screenshots showed the two faults on.
fn laptop() -> H {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    h
}

/// Each painted text of the last frame: its rect, its clip rect and
/// whether egui elided it.
fn texts(h: &H) -> Vec<(String, egui::Rect, egui::Rect, bool)> {
    fn walk(
        shape: &egui::Shape,
        clip: egui::Rect,
        out: &mut Vec<(String, egui::Rect, egui::Rect, bool)>,
    ) {
        match shape {
            egui::Shape::Text(t) => out.push((
                t.galley.text().to_owned(),
                t.visual_bounding_rect(),
                clip,
                t.galley.elided,
            )),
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

/// `want` is painted whole: present, not elided, inside its clip rect.
fn assert_whole(h: &H, want: &str, what: &str) {
    let all = texts(h);
    let Some((_, rect, clip, elided)) = all.iter().find(|(t, ..)| t == want) else {
        panic!(
            "{what}: no painted {want:?}; painted: {:?}",
            all.iter().map(|(t, ..)| t.as_str()).collect::<Vec<_>>()
        );
    };
    assert!(!elided, "{what}: {want:?} is elided");
    // #5962 slice 3: the kit caption keeps the letter spacing after its last
    // capital, so its box may pass the clip by one point.
    assert!(
        clip.expand(1.5).contains_rect(*rect),
        "{what}: {want:?} at {rect:?} is clipped by {clip:?}"
    );
}

/// The milling ribbon paints every group caption that it painted before
/// the SolidCraft faces came, the single-door DRILLING group included.
#[test]
fn layout_shell_ribbon_captions_at_1366() {
    let _g = snapshot_guard();
    let mut h = laptop();
    // #5500: the 2D tab's groups, their names whole under the buttons.
    panes::select_tab(&mut h.state_mut().state, crate::ribbon_tabs::WorkTab::Ops(camcraft_app::operation::Section::Mill2D));
    h.run_steps(2);
    for caption in ["Create", "Toolpath", "Inspect", "Output"] {
        assert_whole(&h, caption, "ribbon at 1366x768");
    }
    // The group label names its group: Create stands under the kinds.
    let face = h.get_by_role_and_label(Role::Button, "Face").rect();
    let pocket = h.get_by_role_and_label(Role::Button, "Pocket").rect();
    let all = texts(&h);
    let (_, cap, ..) = all
        .iter()
        .find(|(t, ..)| t == "Create")
        .expect("Create painted");
    assert!(
        cap.top() >= face.bottom() - 1.0 && cap.center().x > face.left() && cap.center().x > pocket.left(),
        "Create {cap:?} stands under the kinds from {face:?}"
    );
}

/// A new 2D Pocket on the seeded part carries the pocket-fit note under
/// its Geometry tab. The note must not push the Boundary header out of
/// the visible part of the Properties pane.
#[test]
fn layout_page_operation_pocket_at_1366() {
    let _g = snapshot_guard();
    let mut h = laptop();
    panes::select_tab(
        &mut h.state_mut().state,
        crate::ribbon_tabs::WorkTab::Ops(camcraft_app::operation::Section::Mill2D),
    );
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Pocket").click();
    h.run_steps(4);
    let all = texts(&h);
    assert!(
        all.iter().any(|(t, ..)| t.contains("has no position inside the pocket")),
        "the fixture shows the pocket-fit note"
    );
    for anchor in ["SELECTION", "BOUNDARY"] {
        assert_whole(&h, anchor, "2D Pocket page at 1366x768");
    }
}

/// #6632: the Feeds tab's Suggested, Spindle and Feed read-outs are the
/// numbers that Apply writes, so each is painted whole inside the
/// Properties pane at the default pane width: it wraps, it is not cut at
/// the pane's right edge. The window is tall, so no row is under the fold.
#[test]
fn layout_page_feeds_suggestion_at_1366() {
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 2000.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    // A stated material, so the page has a suggestion to show.
    let steel = Some(camcraft_app::tools::WorkMaterial::MildSteel);
    h.state_mut().state.pending.push_back(crate::state::CommandKind::SetWorkMaterial(steel));
    h.run_steps(3);
    h.get_by_label("Tool and cutting data").click();
    // A wrapped read-out grows its row on the next frame.
    h.run_steps(4);
    let all = texts(&h);
    let readouts: Vec<_> = all
        .iter()
        .filter(|(t, ..)| t.starts_with("Vc ") || t.contains(" -> "))
        .collect();
    assert!(
        readouts.len() >= 3,
        "the seeded op shows the Suggested, Spindle and Feed read-outs; painted: {:?}",
        all.iter().map(|(t, ..)| t.as_str()).collect::<Vec<_>>()
    );
    for (text, rect, clip, elided) in readouts {
        assert!(!elided, "{text:?} is elided");
        assert!(clip.expand(0.5).contains_rect(*rect), "{text:?} at {rect:?} is cut by {clip:?}");
    }
}
