//! #2070: the user post store and the read-only preview service, shared
//! by every app caller. A user `.cps` saved through the store is loaded
//! by `select_post` (`SelectPost`) and `set_setup_post` (`SetSetupPost`);
//! a broken one is refused by both, and the store never saves it. The
//! preview states the 1-based line and column of a script error, counts
//! its warnings and writes no file.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map: covers app::post_store, app::post_preview, app::mcp::post_tools, app::posting_readback.

// #5859: the read-back findings of `post` and `get_readback`.
#[path = "readback_findings.rs"]
mod readback_findings;
// #5859 I2: the gate problems of verify name their clause.
#[path = "gate_problem_kinds.rs"]
mod gate_problem_kinds;

use super::Client;
use camcraft_app::post::preview::SAMPLES;
use camcraft_app::post_preview::{self, PreviewRequest};
use camcraft_app::post_store;
use camcraft_app::world::new_world;
use serde_json::{Value, json};

/// A script that writes one line at open, one per linear move, and logs
/// two messages.
const GOOD: &str = "description = \"Store test post\";\nfunction onOpen() { writeln(\"(MINE)\"); message(\"one\"); message(\"two\"); }\nfunction onLinear(x, y, z) { writeln(\"G1\"); }\n";

/// A script with a syntax error on line 3.
const BROKEN: &str = "description = \"x\";\nfunction onOpen() {\n  writeln(\"%\";\n}\n";

/// Every file name in `dir`.
fn files(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|it| it.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn a_saved_user_post_loads_through_select_post_and_set_setup_post_and_a_broken_one_is_refused() {
    let mut c = Client::new();
    c.ok("add_setup", json!({}));
    let dir = tempfile::tempdir().expect("temp dir");

    let (good, replaced) = post_store::save(dir.path(), "mine", GOOD, false).expect("a script that runs is saved");
    assert!(!replaced);
    assert_eq!(good, dir.path().join("mine.cps"));
    let why = post_store::save(dir.path(), "broken.cps", BROKEN, false).expect_err("a broken script is not saved");
    assert!(why.contains("does not run"), "{why}");
    assert_eq!(files(dir.path()), vec!["mine.cps".to_owned()], "the broken script left no file");

    let got = c.ok("select_post", json!({ "post": good }));
    assert_eq!(got["post"], json!(good.display().to_string()), "{got}");
    let got = c.ok("set_setup_post", json!({ "post": good }));
    assert_eq!(got["own_post"], json!(true), "{got}");
    assert_eq!(got["post"], json!(good.display().to_string()), "{got}");

    // The store refuses a broken script, so it is put there by hand: the
    // front door of both commands still refuses it, and nothing changes.
    let broken = dir.path().join("broken.cps");
    std::fs::write(&broken, BROKEN).expect("broken script");
    let why = c.refused("select_post", json!({ "post": broken }));
    assert!(why.contains("does not run"), "{why}");
    let why = c.refused("set_setup_post", json!({ "post": broken }));
    assert!(why.contains("does not run"), "{why}");
    let list = c.ok("list_posts", json!({}));
    assert_eq!(list["selected"], json!(good.display().to_string()), "the document keeps the good post: {list}");
}

#[test]
fn preview_post_gives_the_line_and_column_of_an_error_and_counts_warnings_without_a_file() {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    c.server.set_user_posts_dir(dir.path().to_path_buf());

    let got = c.ok("preview_post", json!({ "source": BROKEN, "sample": "Facing" }));
    assert_eq!(got["ok"], json!(false), "{got}");
    let err = &got["errors"][0];
    assert_eq!(err["line"], json!(3), "the error is on line 3: {err}");
    assert!(err["column"].as_u64().is_some_and(|c| c >= 1), "a 1-based column: {err}");

    let got = c.ok("preview_post", json!({ "source": GOOD, "sample": "Contour" }));
    assert_eq!(got["ok"], json!(true), "{got}");
    assert!(got["program"].as_str().is_some_and(|p| p.starts_with("(MINE)")), "{got}");
    let warnings = got["warnings"].as_array().map(Vec::len).unwrap_or(0);
    assert!(warnings >= 2, "both messages are warnings: {got}");
    assert_eq!(got["warning_count"], json!(warnings), "{got}");
    assert_eq!(got["swallowed"], json!(0), "{got}");
    assert!(files(dir.path()).is_empty(), "a preview writes no file");
}

#[test]
fn the_preview_service_runs_for_an_app_caller_without_the_mcp_tool() {
    let world = &new_world();
    let contour = SAMPLES.iter().find(|s| s.name == "Contour").expect("the Contour sample");
    let req = PreviewRequest { cps: GOOD, sample: Some(contour), ..PreviewRequest::default() };
    let got = post_preview::preview(world, req).expect("a sample preview runs");
    assert!(got.ok(), "{got:?}");
    assert!(got.program.as_deref().is_some_and(|p| p.lines().filter(|l| *l == "G1").count() > 4), "{got:?}");
    assert!(got.warnings.iter().any(|w| w == "one") && got.warnings.iter().any(|w| w == "two"), "{got:?}");

    let req = PreviewRequest { cps: BROKEN, sample: Some(contour), ..PreviewRequest::default() };
    let got = post_preview::preview(world, req).expect("a broken script is an answer, not a refusal");
    assert!(!got.ok() && got.program.is_none(), "{got:?}");
    assert_eq!(got.errors.first().and_then(|e| e.line), Some(3), "{got:?}");

    // A document preview takes the machine of its mount, never a named one.
    let req = PreviewRequest { cps: GOOD, machine: Some(Value::Null), ..PreviewRequest::default() };
    let why = post_preview::preview(world, req).expect_err("a document preview refuses a machine");
    assert!(why.contains("sample only"), "{why}");
}
