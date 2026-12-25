//! #6123, #5942, #7072: the exact status word of a current operation
//! row, judged against `verify`'s `held_by` and the row's own
//! `skipped` / `lost_coverage` fields. A held operation reads "unsafe"
//! when its verify row counts a blocking warning, else "needs_review";
//! an unheld operation reads "incomplete" when `skipped > 0` or
//! `lost_coverage` is non-empty, else "ok". No test may accept two words.
//! Provenance: the MCP tools of this repo.

use serde_json::{Value, json};

/// The one word that `row` (a generate, verify or get_job row) must carry.
/// When verify does not hold the post (#6123), skipped moves (#5942) or
/// lost-coverage notes (#7072) turn "ok" into "incomplete".
pub fn expected(row: &Value, ver: &Value) -> &'static str {
    let name = row["name"].as_str().unwrap_or_default();
    let held = ver["held_by"].as_array().is_some_and(|h| h.iter().any(|n| n == name));
    let blocking = ver["operations"]
        .as_array()
        .and_then(|ops| ops.iter().find(|o| o["name"] == json!(name)))
        .and_then(|o| o["blocking"].as_u64())
        .unwrap_or(0);
    let incomplete = row["skipped"].as_u64().unwrap_or(0) > 0
        || row["lost_coverage"].as_array().is_some_and(|a| !a.is_empty());
    match (held, blocking, incomplete) {
        (false, _, true) => "incomplete",
        (false, _, false) => "ok",
        (true, 0, _) => "needs_review",
        (true, _, _) => "unsafe",
    }
}

/// Assert the exact word of a current operation row.
pub fn assert_word(row: &Value, ver: &Value) {
    assert_eq!(row["status"], json!(expected(row, ver)), "status of {row}\nverify: {ver}");
}
