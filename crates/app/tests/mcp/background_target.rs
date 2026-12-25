//! #4444 S2: a refusal on the stdio lane is recorded only on the operation
//! entity that its run staged. A Delete and its Undo while the worker is
//! held put the same values back on a new entity: the old refusal is not
//! recorded there. #7121: the Delete stops that generate now. Its answer
//! comes before the Undo's, and the worker's refusal is dropped.
//!
//! Provenance: our own tests over our own server; no HSMWorks material.
//!
//! Gate map: covers app::mcp (background).

use super::*;

#[test]
fn a_refusal_for_an_undone_delete_is_not_recorded() {
    let s = Session::start();
    wide_pocket(&s);
    s.call(10, "generate", json!({ "name": "Wide" }));
    s.ok(11, "delete_operation", json!({ "name": "Wide" }));
    let stopped = error_text(&s.next());
    assert!(stopped.starts_with("generate: Wide - stopped: "), "{stopped}");
    s.ok(12, "undo", json!({}));
    s.release();
    let job = s.ok(13, "get_job", json!({}));
    assert_eq!(job["operations"][0]["status"], json!("never"), "{job}");
    s.finish();
}

/// #6876: a refusal is recorded only for the inputs that its run read.
/// An edit while the worker ran leaves the new inputs untried.
#[test]
fn a_refusal_for_inputs_edited_meanwhile_is_not_recorded() {
    let s = Session::start();
    wide_pocket(&s);
    s.call(10, "generate", json!({ "name": "Wide" }));
    s.ok(11, "edit_operation", json!({ "name": "Wide", "params": { "stepover": 2.0 } }));
    s.release();
    error_text(&s.next());
    let job = s.ok(12, "get_job", json!({}));
    assert_eq!(job["operations"][0]["status"], json!("never"), "{job}");
    s.finish();
}
