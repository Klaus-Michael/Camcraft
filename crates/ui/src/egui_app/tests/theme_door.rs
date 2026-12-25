//! #441: the Stock page shows stock only - Machine and Post are edited on
//! their own setup nodes, and the document's theme moved to a Theme door
//! on the ribbon, right of the View door, whose picks ride the history.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;
use crate::state::SetupPage;
use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::ColorVision;

mod theme_menu;

#[test]
fn the_stock_page_has_no_machine_post_or_theme_controls() {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    assert!(harness.query_by_label("Fit to Models").is_some(), "the stock page is on screen");
    let post = camcraft_app::posting::post_label(&harness.state().state.world);
    let pane = harness
        .state()
        .dock
        .body_of(&Tab::Properties)
        .expect("the properties leaf");
    for gone in ["Library", "Colour vision", "Theme", post.as_str()] {
        assert!(
            harness.query_all_by_label(gone).all(|n| !pane.contains(n.rect().center())),
            "the stock page still shows '{gone}'"
        );
    }
}

#[test]
fn the_theme_door_sits_right_of_panels() {
    let plan = panes::ribbon_plan(camcraft_app::machine::Kind::Mill, &[]);
    let view = plan.iter().find(|g| g.title == "View").expect("the View group");
    assert_eq!(view.cells.as_slice(), &[Cmd::View, Cmd::Theme]);
    let mut harness = shell_harness();
    harness.run();
    let panels = harness.get_by_role_and_label(egui::accesskit::Role::Button, "Panels").rect();
    let theme = harness.get_by_role_and_label(egui::accesskit::Role::Button, "Theme").rect();
    assert!(theme.left() >= panels.right(), "Theme stands right of Panels");
}

#[test]
fn the_theme_door_switches_the_theme_and_undo_leaves_it() {
    // #605: the pick lands through the frame-edge sync, which writes the
    // ONE process-wide live table (`theme::current()`); the structural
    // and snapshot tests assert on that table, so this test shares their
    // lock or a parallel run flips their look mid-frame.
    let _g = snapshot_guard();
    let mut harness = shell_harness();
    harness.run();
    assert_eq!(theme_of(&harness.state().state.session_prefs), ThemeRef::Dark);
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Theme").click();
    harness.run_steps(2);
    assert!(harness.state().state.ribbon_theme_open, "pressing the door opens its list");
    assert!(
        super::menu_acts::run_until(&mut harness, |h| h.query_by_role_and_label(egui::accesskit::Role::Button, "Browse\u{2026}").is_some()),
        "the list offers Browse for any theme file"
    );
    harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Light").click();
    harness.run_steps(2);
    assert!(!harness.state().state.ribbon_theme_open, "a choice closes the list");
    assert_eq!(theme_of(&harness.state().state.session_prefs), ThemeRef::Named("light".into()));
    // #877: the theme is the user's preference, not a document edit, so
    // Ctrl+Z does not take it back.
    harness.state_mut().state.pending.push_back(CommandKind::Undo);
    harness.run_steps(3);
    assert_eq!(theme_of(&harness.state().state.session_prefs), ThemeRef::Named("light".into()), "undo leaves the theme");
    // Leave the house look for whatever frame follows.
    harness.state_mut().state.pending.push_back(CommandKind::SelectTheme(ThemeRef::Dark));
    harness.run_steps(3);
    assert_eq!(theme_of(&harness.state().state.session_prefs), ThemeRef::Dark);
}

#[test]
fn the_theme_door_carries_the_colour_vision_modes() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Theme").click();
    assert!(super::menu_acts::run_until(&mut harness, |h| h.query_by_role_and_label(egui::accesskit::Role::CheckBox, "Deuteranopia").is_some()));
    harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Deuteranopia").click();
    harness.run_steps(2);
    assert_eq!(color_vision_of(&harness.state().state.session_prefs), ColorVision::Deutan);
    harness.state_mut().state.pending.push_back(CommandKind::Undo);
    harness.run_steps(3);
    assert_eq!(color_vision_of(&harness.state().state.session_prefs), ColorVision::Deutan, "undo leaves the mode (#877)");
}

/// #5964: the door's list stays short - the kit's themes are in the
/// Settings window's full list, one "More themes..." row away; the
/// colour-vision rows stay on screen.
#[test]
fn the_theme_door_opens_the_full_list_for_the_kit_themes() {
    let mut harness = shell_harness();
    harness.run();
    let state = &harness.state().state;
    // Alone, no earlier test installed the kit (#6694); `install` is idempotent.
    super::super::theme_files::install();
    let kit = super::super::theme_files::kit_themes();
    assert!(!kit.is_empty(), "the kit's themes are installed");
    let full = state.theme_options();
    let short = state.theme_door_options();
    assert_eq!(full.len(), short.len() + kit.len());
    for k in kit {
        assert!(full.iter().any(|(label, _)| *label == k.name), "{} is in the full list", k.id);
        assert!(short.iter().all(|(label, _)| *label != k.name), "{} is not in the door", k.id);
    }
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Theme").click();
    assert!(super::menu_acts::run_until(&mut harness, |h| h.query_by_role_and_label(egui::accesskit::Role::CheckBox, "Tritanopia").is_some()));
    // #6191: the last row (the last colour-vision mode) and the door to
    // the full list stay reachable in the 1280x720 window, scroll allowed.
    let screen = harness.ctx.content_rect();
    super::fit_rule::assert_reachable(&mut harness, "Theme door", screen, &["Tritanopia", "More themes\u{2026}"]);
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "More themes\u{2026}").click();
    harness.run_steps(2);
    assert!(harness.state().state.settings.open, "the row opens the Settings window");
    assert!(!harness.state().state.ribbon_theme_open, "and closes the door");
}

#[test]
fn machine_and_post_stay_editable_on_their_setup_nodes() {
    let mut harness = shell_harness();
    harness.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    harness.run_steps(2);
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    harness.run_steps(2);
    assert!(harness.query_by_label("Change...").is_some(), "the machine node carries the machine library");
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    harness.run_steps(2);
    let post = camcraft_app::posting::post_label(&harness.state().state.world);
    assert!(harness.query_by_label(&post).is_some(), "the post node carries the post choice");
}
