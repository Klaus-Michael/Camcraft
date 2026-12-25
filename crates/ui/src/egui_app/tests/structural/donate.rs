//! Issue #2385: the Donate door remains available in both shells.
//! Provenance: our own behaviour tests over the real shell harness.

use super::*;

use crate::egui_app::donate;

#[test]
fn donate_link_matches_the_published_project_funding_link() {
    assert!(
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md"))
            .contains(donate::DONATION_URL)
    );
    // `FUNDING.yml` holds the Ko-fi page name; GitHub builds the address.
    let page = donate::DONATION_URL
        .strip_prefix("https://ko-fi.com/")
        .expect("the donation link is a Ko-fi page");
    assert!(
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.github/FUNDING.yml"
        ))
        .lines()
        .any(|line| line.trim() == format!("ko_fi: {page}"))
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn donate_browser_failure_is_named_and_recovery_does_not_edit_the_document() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    harness.run_steps(3);
    let before = harness.state().state.history.done_entry_ids();
    let version = harness.state().state.doc_version;
    donate::record_result(&harness.ctx, Err("test launcher failure".into()));
    harness.run();
    let status = &harness.state().state.status;
    assert!(status.starts_with("Donate:"));
    assert!(status.contains("browser") && status.contains("test launcher failure"));
    assert!(
        status.contains(donate::DONATION_URL),
        "the message gives the link for manual use"
    );
    donate::record_result(&harness.ctx, Ok(()));
    harness.run();
    assert!(
        !harness
            .state()
            .state
            .status
            .contains("test launcher failure"),
        "a later success clears the old failure"
    );
    assert_eq!(harness.state().state.history.done_entry_ids(), before);
    assert_eq!(harness.state().state.doc_version, version);
    assert!(harness.state().state.pending.is_empty());
}

#[test]
fn donate_button_is_named_and_enabled_in_both_shells() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    for browser in [false, true] {
        harness.state_mut().state.browser_build = browser;
        harness.run_steps(3);
        let button = harness.get_by_label("Donate");
        assert_eq!(
            button.accesskit_node().role(),
            egui::accesskit::Role::Button
        );
        assert!(
            !button.accesskit_node().is_disabled(),
            "Donate stays enabled in either shell"
        );
    }
}

#[test]
fn donate_in_browser_opens_stripe_in_a_new_tab_without_a_document_edit() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    harness.state_mut().state.browser_build = true;
    harness.run_steps(3);
    let before = harness.state().state.history.done_entry_ids();
    let version = harness.state().state.doc_version;
    harness.get_by_label("Donate").click();
    harness.step();
    let urls: Vec<_> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::OpenUrl(url) => Some(url),
            _ => None,
        })
        .collect();
    assert_eq!(urls.len(), 1, "one click opens one browser tab");
    assert_eq!(urls[0].url, "https://ko-fi.com/camcraft");
    assert!(urls[0].new_tab);
    harness.run();
    assert_eq!(harness.state().state.history.done_entry_ids(), before);
    assert_eq!(harness.state().state.doc_version, version);
    assert!(harness.state().state.pending.is_empty());
}

#[test]
fn layout_donate_top_right() {
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    for width in [1280.0, 900.0] {
        harness.set_size(Vec2::new(width, 720.0));
        harness.run_steps(3);
        let rect = harness.get_by_label("Donate").rect();
        assert!(
            // Flow slice 26: the command search stands right of it.
            rect.left() > width * 0.6,
            "Donate stays in the right part of the bar at {width}"
        );
        // #5232: a pill in the application bar, the window's top row.
        let bar = panes::menu_bar_h(&theme::current());
        assert!(
            rect.top() >= 0.0 && rect.bottom() <= 8.0 + bar + 1.0,
            "Donate stays in the top row at {width}: {rect:?}"
        );
        assert!(
            rect.right() <= width,
            "Donate stays inside the window at {width}"
        );
    }
}

/// #5546: the colour of the painted text `label` inside `within`, and the
/// fill of the one filled rect, no taller than `within`, under it.
fn label_on_fill(h: &Harness<'static, ShellUi>, label: &str, within: egui::Rect) -> (egui::Color32, egui::Color32) {
    fn walk(shape: &egui::Shape, texts: &mut Vec<egui::epaint::TextShape>, rects: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            egui::Shape::Text(s) => texts.push(s.clone()),
            egui::Shape::Rect(r) if r.fill.a() > 0 => rects.push(r.clone()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, texts, rects)),
            _ => {}
        }
    }
    let (mut texts, mut rects) = (Vec::new(), Vec::new());
    h.output().shapes.iter().for_each(|s| walk(&s.shape, &mut texts, &mut rects));
    let room = within.expand(1.0);
    let found: Vec<_> = texts.iter().filter(|s| s.galley.text() == label && room.contains(s.visual_bounding_rect().center())).collect();
    assert_eq!(found.len(), 1, "one painted {label:?} in {within:?}");
    let at = found[0].visual_bounding_rect().center();
    let under: Vec<_> = rects.iter().filter(|r| r.rect.contains(at) && r.rect.height() <= room.height()).collect();
    assert_eq!(under.len(), 1, "one filled rect under {label:?}, found {under:?}");
    let section = found[0].galley.job.sections.first().map_or(found[0].fallback_color, |s| s.format.color);
    let ink = found[0].override_text_color.unwrap_or(if section == egui::Color32::PLACEHOLDER { found[0].fallback_color } else { section });
    (ink, under[0].fill)
}

/// #5546: the Donate pill's label reads 4.5:1 on its fill in the dark and
/// the light theme, at rest and fully hovered (the kit lightens a hovered
/// pill toward its label by 8 %).
#[test]
fn the_donate_pill_label_reads_at_the_body_tier_in_both_themes() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(1366.0, 768.0));
    h.run_steps(3);
    for light in [false, true] {
        if light {
            theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named("light".to_owned()));
            h.run_steps(4);
        }
        let want = if light { theme::Tokens::LIGHT } else { theme::Tokens::DARK };
        assert!(theme::current() == want, "the frame is painted in the {} theme", if light { "light" } else { "dark" });
        for hovered in [false, true] {
            if hovered {
                h.get_by_label("Donate").hover();
                h.run_steps(12);
            }
            let pill = h.get_by_label("Donate").rect();
            let (ink, fill) = label_on_fill(&h, "Donate", pill);
            let r = crate::egui_app::contrast::ratio(ink, fill);
            assert!(r >= crate::egui_app::contrast::BODY, "light {light} hovered {hovered}: {ink:?} on {fill:?} reads {r:.2}:1");
        }
        h.hover_at(egui::Pos2::new(600.0, 400.0));
        h.run_steps(12);
    }
}
