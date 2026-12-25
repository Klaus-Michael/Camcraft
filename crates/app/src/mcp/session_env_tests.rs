//! The MCP `Env` holds one `Session` (#7219): each MCP change moves the
//! session revision, a refusal does not, and a result of an older
//! revision is refused. The live seam lends the window's history to the
//! session and gets it back with the moved revision.
//! Provenance: our own pinning tests, no external code.

use super::tools;
use crate::script::Env;
use serde_json::json;

#[test]
fn an_mcp_change_moves_the_env_session_revision() {
    let mut env = Env::fresh();
    let r0 = env.session.revision();
    tools::call(&mut env, "set_units", &json!({ "unit": "inch" }), true).expect("set inch");
    let r1 = env.session.revision();
    assert_ne!(r0, r1, "a command through MCP moves the session revision");
    assert!(env.session.check(r0).is_err(), "a result of the old revision is refused");
    assert!(env.session.check(r1).is_ok());

    tools::call(&mut env, "set_units", &json!({ "unit": "inch" }), true).expect_err("same unit is refused");
    assert_eq!(env.session.revision(), r1, "a refusal leaves the revision");

    tools::call(&mut env, "undo", &json!({}), true).expect("undo");
    let r2 = env.session.revision();
    assert_ne!(r2, r1, "undo moves the revision");
    assert_ne!(r2, r0, "each revision is unique, also after undo");

    tools::call(&mut env, "new_document", &json!({}), true).expect("new document");
    assert_ne!(env.session.revision(), r2, "a new document moves the revision");
    assert!(env.session.path().is_none() && env.session.stamp().is_none());
}

#[test]
fn the_live_seam_gives_the_history_back_with_the_moved_revision() {
    let world = crate::world::new_world();
    let mut history = crate::commands::History::default();
    let r0 = history.revision();
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "set_units", "arguments": { "unit": "inch" } } })
    .to_string();
    let answer = super::live::answer_live(&world, &mut history, None, &line);
    assert!(answer.reply.is_some_and(|r| !r.contains("isError\":true")), "set_units ran on the live seam");
    assert_ne!(history.revision(), r0, "the lent history comes back with the moved revision");
    assert!(history.can_undo(), "the step is on the window's own history");
}
