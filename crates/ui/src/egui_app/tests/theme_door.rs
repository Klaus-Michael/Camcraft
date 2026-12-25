//! #441: the Stock page shows stock only - Machine and Post are edited on
//! their own setup nodes, and the user's theme is in Settings.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;
use crate::state::SetupPage;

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
