//! #6884 / NIT 1: the Model page's quarter-turn buttons read the draft and
//! write it back. The builder they used (`quat_from_euler`) returns the
//! identity for a non-finite angle, so a NaN in the draft would have been
//! quietly rewritten into a clean quarter-turn AND queued as a `MoveModel` -
//! a draft and a document step the user never asked for. This is the punch
//! that proves `turn_model` asks the app's law first: the law's words, the
//! draft untouched, nothing queued.
//! Provenance: our own tests over our own page law.
//! Gate map: covers ui::egui_app::pages_model (turn_model).

use super::*;

/// The verb the arm prefixes, and the law's own words.
const VERB: &str = "part not moved:";
const LAW: &str = "rotation angles must be finite";

/// The page's draft, as the buttons read and write it.
fn draft(state: &State) -> [f64; 3] {
    [state.model_ui.roll_deg, state.model_ui.pitch_deg, state.model_ui.yaw_deg]
}

#[test]
fn a_non_finite_draft_turns_nothing_and_queues_nothing() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut state = State::new();
        state.model_ui.roll_deg = 0.0;
        state.model_ui.pitch_deg = bad;
        state.model_ui.yaw_deg = 0.0;
        let before = draft(&state).map(f64::to_bits);
        let queued = state.pending.len();
        turn_model(&mut state, 2, 1.0);
        assert!(state.status.contains(VERB) && state.status.contains(LAW), "{bad}: {}", state.status);
        assert_eq!(draft(&state).map(f64::to_bits), before, "{bad}: the draft keeps what the user typed");
        assert_eq!(state.pending.len(), queued, "{bad}: no command was queued");
    }
}

/// The control: a finite draft still turns, so the test above fails for the
/// guard and not because the button is broken.
#[test]
fn a_finite_draft_still_turns_and_queues() {
    let mut state = State::new();
    state.model_ui.yaw_deg = 30.0;
    let queued = state.pending.len();
    turn_model(&mut state, 2, 1.0);
    assert!(!(state.status.contains(VERB) && state.status.contains(LAW)), "{}", state.status);
    assert_eq!(state.pending.len(), queued + 1, "the turn queued its MoveModel");
    assert!((state.model_ui.yaw_deg - 120.0).abs() < 1e-9, "90 more than the 30 typed: {}", state.model_ui.yaw_deg);
}
