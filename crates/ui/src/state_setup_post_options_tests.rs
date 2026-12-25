//! #6300 slice D: the Post dialog footer says a word; the reason of a
//! refused post or of refused settings is a row of the Issues card.
//! Provenance: our own tests over our own dialog state.
//! Gate map: covers ui::state_setup_post_options.

use super::*;
use crate::egui_app::post_dialog::PostDialogState;

fn footer(state: &State) -> String {
    state.post_dialog.as_ref().and_then(|d| d.error.clone()).expect("the dialog footer has a word")
}

#[test]
fn a_refused_post_is_a_word_in_the_footer_and_the_reason_is_in_the_card() {
    let mut state = State::new();
    state.post_dialog = Some(PostDialogState::open(&state));
    let path = std::env::temp_dir().join("camcraft-6300d-never-written.nc");
    state.apply_post_dialog(PostSettingsEdit::default(), Some(path.clone()), None, None);
    let word = footer(&state);
    let reason = state.post_refusal.as_ref().map(|r| r.reason.clone()).expect("the post is refused");
    assert!(word.contains("see Issues") && !word.contains(&reason), "{word}");
    assert!(!path.exists(), "a refused post writes nothing");
    assert!(crate::egui_app::issues_card::rows::collect(&state).iter().any(|r| r.cause.contains(&crate::egui_app::post_refusal::words::shop_text(&reason))), "the reason is a row of the card");
}

#[test]
fn refused_post_settings_are_a_word_in_the_footer_and_a_row_in_the_card() {
    let mut state = State::new();
    state.post_dialog = Some(PostDialogState::open(&state));
    let edit = PostSettingsEdit {
        setup: Some("NoSuchSetup6300".into()),
        post_options: Some(camcraft_app::schema::PostOptions::default()),
        ..PostSettingsEdit::default()
    };
    state.apply_post_dialog(edit, None, None, None);
    let word = footer(&state);
    let reason = state.issues_view.reasons.get("Post settings").unwrap_or_default().to_owned();
    assert!(reason.contains("NoSuchSetup6300"), "the reason is in the Issues store: {reason:?}");
    assert!(word.contains("see Issues") && !word.contains("NoSuchSetup6300"), "{word}");
    assert!(!state.status.contains("NoSuchSetup6300"), "{}", *state.status);
}

#[test]
fn a_refused_folder_post_is_a_word_in_the_footer_and_the_reason_is_in_the_card() {
    let mut state = State::new();
    state.post_dialog = Some(PostDialogState::open(&state));
    let dir = std::env::temp_dir().join("camcraft-6300d-never-written-folder");
    state.apply_post_dialog(PostSettingsEdit::default(), None, Some(dir.clone()), None);
    let word = footer(&state);
    let reason = state.post_refusal.as_ref().map(|r| r.reason.clone()).expect("the post is refused");
    assert!(word.contains("see Issues") && !word.contains(&reason), "{word}");
    assert!(!state.status.contains(&reason), "{}", *state.status);
    assert!(crate::egui_app::issues_card::rows::collect(&state).iter().any(|r| r.cause.contains(&crate::egui_app::post_refusal::words::shop_text(&reason))), "the reason is a row of the card");
}

#[test]
fn valid_post_settings_clear_the_row_also_for_an_empty_edit() {
    let mut state = State::new();
    state.post_dialog = Some(PostDialogState::open(&state));
    state.fail("Post settings", "post settings not applied", "old reason");
    state.apply_post_dialog(PostSettingsEdit::default(), None, None, None);
    assert!(state.issues_view.reasons.get("Post settings").is_none(), "the area worked: its row goes");
}
