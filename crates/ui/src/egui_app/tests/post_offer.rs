//! M13.5 B: the Post node's post offer (moved out of `egui_app/tests.rs`
//! by the 400-line law; a pure move).
//!
//! Provenance: our own frame tests over the shipping shell.

use super::*;

// ------------------------------------------------ M13.5 B: the post offer

/// The Post node's post offer (M13.5 B; on the setup's Post node since
/// #441): a lathe mounted over a
/// document holding a mill post gets one warning line naming the
/// registry's lathe post, never a switch on the mount itself; the
/// button queues the same `SelectPost` the combo queues, so the post
/// follows and undo puts the mill post back - at which point the
/// offer stands again, and a document that already serves its
/// machine shows no banner at all.
#[test]
fn a_lathe_over_a_mill_post_offers_the_lathe_post_and_rides_undo() {
    use camcraft_app::posting;
    use camcraft_app::schema::PostRef;
    let mut harness = shell_harness();
    // #441: the post group lives on the setup's Post node, not the
    // Stock page.
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    harness.run_steps(2);
    crate::actions::target(
        &mut harness.state_mut().state,
        UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Post),
    );
    harness.run();
    assert!(
        harness.query_by_label_contains("the current post serves").is_none(),
        "a mill document with its mill post is served - no offer"
    );
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::LoadBuiltinMachine("Lathe".to_owned()));
    harness.run();
    harness.run();
    assert_eq!(
        posting::post_of(&harness.state().state.world),
        PostRef::Builtin,
        "the mount never re-points the post by itself"
    );
    let line = "the current post serves a mill; switch to Fanuc Lathe?";
    assert!(
        harness.query_by_label_contains(line).is_some(),
        "the offer names the lathe post (status: {})",
        harness.state().state.status
    );
    // Bring the button into the scroll area's view before the press,
    // as the pane's other deep rows are pressed.
    harness.get_by_label("Switch post").scroll_to_me();
    harness.run();
    harness.get_by_label("Switch post").click();
    harness.run();
    harness.run();
    assert_eq!(
        posting::post_of(&harness.state().state.world),
        PostRef::Named("Fanuc Lathe".to_owned()),
        "the action switches the post through SelectPost (status: {})",
        harness.state().state.status
    );
    assert!(
        harness.query_by_label_contains("the current post serves").is_none(),
        "a served machine retires the offer"
    );
    harness.state_mut().state.pending.push_back(CommandKind::Undo);
    harness.run();
    harness.run();
    assert_eq!(
        posting::post_of(&harness.state().state.world),
        PostRef::Builtin,
        "undo restores the mill post (status: {})",
        harness.state().state.status
    );
    assert!(
        harness.query_by_label_contains(line).is_some(),
        "and the offer stands again over the mounted lathe"
    );
}
