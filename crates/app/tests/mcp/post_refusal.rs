//! #6239: a refused post says what is true about the file at the target:
//! nothing was written, and a file already there is unchanged. Pinned on the
//! MCP `post` tool (single file and per-operation folder) and on the script
//! verb `cam.post`; the old file is byte for byte as it was.
//! Provenance: our own contract over the all-or-nothing write (#5852).
//!
//! Gate map: covers app::post_refusal_note, app::script::api (v_post),
//! app::mcp::post_tools (post), app::posting_write (write_all).

use crate::Client;
use serde_json::json;

const OLD: &str = "%\nO0001 (OLD)\nM30\n%\n";

/// An empty document has nothing to post, so the post is refused.
#[test]
fn the_mcp_refusal_names_the_path_and_the_old_file_stays() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("job.nc");
    std::fs::write(&target, OLD).expect("old file");
    let why = Client::new().refused("post", json!({ "output": target.display().to_string() }));
    assert!(why.contains("no operations to post"), "the reason stays: {why}");
    assert!(
        why.contains(&format!("nothing was written; a file already at {} is unchanged", target.display())),
        "{why}"
    );
    assert!(!why.contains("earlier post"), "it does not guess where the file came from: {why}");
    assert_eq!(std::fs::read_to_string(&target).expect("read"), OLD, "byte for byte");
    assert_eq!(std::fs::read_dir(dir.path()).expect("list").count(), 1, "no temp file or backup beside it");
}

#[test]
fn the_script_error_says_the_same() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("job.nc");
    std::fs::write(&target, OLD).expect("old file");
    let path = json!(target.display().to_string()).to_string();
    let out = camcraft_app::script::run(&format!("cam.post({{ to: {path} }})"));
    assert!(!out.ok, "the post is refused");
    let text = out.errors.join("\n");
    assert!(text.contains(&format!("a file already at {} is unchanged", target.display())), "{text}");
    assert_eq!(std::fs::read_to_string(&target).expect("read"), OLD);
}

#[test]
fn no_file_at_the_target_is_not_called_a_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("fresh.nc");
    let why = Client::new().refused("post", json!({ "output": target.display().to_string() }));
    assert!(why.contains(&format!("nothing was written to {}", target.display())), "{why}");
    assert!(!why.contains("unchanged"), "{why}");
    assert!(!target.exists(), "a refusal creates no file");
}

/// The per-operation arm: it cannot know which earlier files stand, so it says
/// only that nothing was written - to a folder that is missing, and to one that
/// holds a file of its own.
#[test]
fn the_per_operation_refusal_says_only_that_nothing_was_written() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = Client::new();
    c.ok("set_post_options", json!({ "per_op": true }));
    let missing = dir.path().join("gone");
    let out = format!("{}/", missing.display());
    let why = c.refused("post", json!({ "output": out }));
    assert!(why.contains(&format!("(nothing was written to {out})")), "{why}");
    assert!(!why.contains("earlier") && !why.contains("unchanged"), "{why}");
    assert!(!missing.exists(), "a refusal creates no folder");

    let kept = dir.path().join("program_1.nc");
    std::fs::write(&kept, OLD).expect("a file in the folder");
    let out = format!("{}/", dir.path().display());
    let why = c.refused("post", json!({ "output": out }));
    assert!(why.contains(&format!("(nothing was written to {out})")), "{why}");
    assert!(!why.contains("earlier") && !why.contains("unchanged"), "{why}");
    assert_eq!(std::fs::read_to_string(&kept).expect("read"), OLD, "the file in the folder stays");
}
/// #6879: a post refused under a change takes the change back through the
/// history. The refused post leaves the redo stack as it was, and its entry
/// still re-applies.
#[test]
fn a_refused_post_under_a_change_leaves_the_redo_stack_as_it_was() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("job.nc");
    let mut c = Client::new();
    // One committed command, then an undo: the redo stack holds its entry.
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } }));
    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["can_redo"], json!(true));

    // The document has no operation, so the post is refused. The choice
    // differs from the document default, so the post runs under the
    // undoable change command.
    let why = c.refused(
        "post",
        json!({ "output": target.display().to_string(), "post": "Fanuc", "between_setups": "continue" }),
    );
    assert!(why.contains("no operations to post"), "{why}");
    assert!(!target.exists(), "the refusal writes no file");

    // The change command left no undo step, and the redo entry survived.
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["can_redo"], json!(true), "the redo stack survived the refusal");
    assert_eq!(job["can_undo"], json!(false), "the change command left no undo step");
    c.ok("redo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["can_undo"], json!(true), "the redo entry still re-applies");
}

// #6126: a long warning list of a blocked post, grouped.
#[path = "post_refusal_groups.rs"]
mod groups;

#[path = "post_limits.rs"]
mod limits;
