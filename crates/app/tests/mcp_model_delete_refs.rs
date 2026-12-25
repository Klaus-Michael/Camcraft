//! #5860: the MCP `delete_model` and the GUI deletes share one reference
//! check (`DeleteEntity::unreferenced`). These pins hold the MCP side as it
//! was before the move: the exact refusal of each reference kind, nothing
//! changed by a refusal, and a free model that still deletes in one step.
//! Provenance: our MCP contract over our own command layer (#2444, #5860).
//! Gate map: covers app::mcp::model_tools, app::commands::delete_entity.

use camcraft_app::mcp::Server;
use serde_json::{json, Value};

struct Client(Server, i64);

impl Client {
    /// A session with the tetrahedron "part" imported.
    fn imported(tag: &str) -> Self {
        let mut c = Client(Server::new(), 0);
        let path = std::env::temp_dir().join(format!("camcraft-delete-refs-{tag}-{}.obj", std::process::id()));
        std::fs::write(&path, "v 0 0 0\nv 10 0 0\nv 0 10 0\nv 0 0 10\nf 1 3 2\nf 1 2 4\nf 2 3 4\nf 3 1 4\n").expect("OBJ");
        c.ok("import_model", json!({ "path": path, "name": "part" }));
        std::fs::remove_file(path).expect("remove fixture file");
        c
    }
    fn call(&mut self, name: &str, args: Value) -> Value {
        self.1 += 1;
        let req = json!({ "jsonrpc": "2.0", "id": self.1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        self.0.handle(&req).expect("response")["result"].clone()
    }
    fn ok(&mut self, name: &str, args: Value) -> Value {
        let r = self.call(name, args);
        assert_eq!(r["isError"], false, "{name}: {r}");
        r["structuredContent"].clone()
    }
    /// A Face operation "F1" on `source` ("part" or "stock").
    fn face(&mut self, source: &str) {
        self.ok("set_stock", json!({ "box": { "dx": 30, "dy": 30, "dz": 20 } }));
        self.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
        self.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "F1", "source": source }));
    }
    fn pick(&mut self) -> Value {
        let f = self.ok("list_features", json!({ "model": "part" }));
        json!({ "model": "part", "id": f["faces"][0]["id"] })
    }
    /// `delete_model part` is refused with exactly `want`, and the job
    /// (undo and redo state included) is as it was.
    fn refused(&mut self, want: &str) {
        let before = self.ok("get_job", json!({}));
        let r = self.call("delete_model", json!({ "name": "part" }));
        assert_eq!(r["isError"], true, "{r}");
        assert_eq!(r["content"][0]["text"], format!("delete_model: {want}"));
        assert_eq!(self.ok("get_job", json!({})), before, "a refusal changes nothing, history included");
    }
}

const BY_F1: &str = "model 'part' is used by operation 'F1' - remove its model references first; nothing deleted";

#[test]
fn an_operation_source_is_named_in_the_refusal() {
    let mut c = Client::imported("source");
    c.face("part");
    c.refused(BY_F1);
}

#[test]
fn a_selection_pick_and_an_area_pick_are_named_in_the_refusal() {
    let mut c = Client::imported("selection");
    c.face("stock");
    let pick = c.pick();
    c.ok("set_operation_geometry", json!({ "operation": "F1", "picks": [pick] }));
    c.refused(BY_F1);

    let mut c = Client::imported("area");
    c.face("stock");
    let pick = c.pick();
    c.ok("set_operation_area", json!({ "operation": "F1", "area": { "extra": [{ "mode": "include", "picks": [pick] }] } }));
    c.refused(BY_F1);
}

#[test]
fn a_from_model_stock_is_named_in_the_refusal() {
    let mut c = Client::imported("stock");
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.refused("model 'part' is used by stock 'Stock' - change that stock's source first; nothing deleted");
}

#[test]
fn a_model_that_nothing_uses_deletes_in_one_undo_step() {
    let mut c = Client::imported("free");
    c.face("stock");
    let before = c.ok("get_job", json!({}));
    assert_eq!(c.ok("delete_model", json!({ "name": "part" }))["deleted"], "part");
    assert!(c.ok("get_job", json!({}))["models"].as_array().expect("models").is_empty());
    c.ok("undo", json!({}));
    let mut after = c.ok("get_job", json!({}));
    after["can_redo"] = before["can_redo"].clone();
    assert_eq!(after, before, "one undo restores the model and the operation that never used it");
}

#[test]
fn the_reference_is_released_and_the_same_delete_then_runs() {
    let mut c = Client::imported("released");
    c.face("part");
    c.refused(BY_F1);
    c.ok("delete_operation", json!({ "name": "F1" }));
    assert_eq!(c.ok("delete_model", json!({ "name": "part" }))["deleted"], "part");
}
