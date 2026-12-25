//! Warnings for a record that `onCommand` swallowed (#7820).
//! Provenance: our own post-engine contract. No vendor text.

/// The start of the warning the engine adds for each swallowed record.
const PREFIX: &str = "onCommand returned false for ";

/// True for a warning the engine added, false for a `WARN` record or a
/// `message()` of the post. A refusal lists each other warning, so the
/// reason the post gave is not lost (#7820).
pub fn is_swallowed_warning(text: &str) -> bool {
    text.starts_with(PREFIX)
}

/// The warning for a swallowed move named `command`.
pub fn move_warning(command: &str) -> String {
    format!("{PREFIX}{command}: the move was not written, so the program is incomplete")
}

/// The warning for a swallowed drilling cycle.
pub fn cycle_warning() -> String {
    format!("{PREFIX}Drilling: the cycle was not written, so the program is incomplete")
}
