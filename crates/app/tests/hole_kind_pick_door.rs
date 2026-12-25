//! #7627: Drill and Bore refuse a picked flat face at the pick, not first
//! at Generate. The issue's own steps through the MCP server, on the
//! wedge-with-one-hole STEP test model: `set_operation_geometry` with a
//! flat side face on a Drill, and with the flat bottom face on a Bore, is
//! a tool error that names the face, and the operation's source is left
//! as it was.
//!
//! Gate map (#7627): covers app::mcp (pick), app::commands
//! (SetOperationGeometry), app::operation (picks kind door).
//!
//! Provenance: our own test over this repository's MCP tools and its own
//! invented STEP test block; no vendor material.

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = &reply["result"];
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        let is_err = result["isError"] == json!(true);
        let body = if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() };
        (is_err, body)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let (err, body) = self.call(name, args);
        assert!(err, "{name} should have refused, got {body}");
        body.as_str().unwrap_or_default().to_owned()
    }
}

const WEDGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../geometry/tests/slice_shadow_sliver/wedge_hole.step");

/// The id of the first flat face of `model` that looks `facing`.
fn flat_face(c: &mut Client, model: &str, facing: &str) -> String {
    let f = c.ok("list_features", json!({ "model": model, "kinds": ["faces"] }));
    f["faces"]
        .as_array()
        .and_then(|faces| faces.iter().find(|fa| fa["facing"] == json!(facing)))
        .and_then(|fa| fa["id"].as_str())
        .unwrap_or_else(|| panic!("a face looking {facing}: {f}"))
        .to_owned()
}

#[test]
fn drill_and_bore_refuse_a_flat_face_at_the_pick() {
    let mut c = Client { server: Server::new(), next: 1 };
    let imp = c.ok("import_model", json!({ "path": WEDGE }));
    let model = imp["model"].as_str().expect("model name").to_owned();
    c.ok("set_stock", json!({ "box": { "dx": 44.0, "dy": 34.0, "dz": 22.0 } }));
    c.ok("add_tool", json!({ "catalog": "DR-0500" }));
    c.ok("add_tool", json!({ "catalog": "EM-0200-2FL" }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0500", "name": "D1", "source": model }));
    c.ok("add_operation", json!({ "kind": "bore", "tool": "EM-0200-2FL", "name": "B1", "source": model }));

    for (op, label, facing) in [("D1", "Drill", "side"), ("B1", "Bore", "down")] {
        let face = flat_face(&mut c, &model, facing);
        let msg = c.refused("set_operation_geometry", json!({ "operation": op, "picks": [{ "model": model, "id": face }] }));
        assert!(msg.contains("is a flat face"), "{op}: {msg}");
        assert!(msg.contains(&format!("a {label} operation machines holes")), "{op}: {msg}");
        assert!(msg.contains(&format!("of '{model}'")), "{op}: the pick is named: {msg}");
        let g = c.ok("get_operation_geometry", json!({ "operation": op }));
        assert_eq!(g["source"], json!({ "model": model }), "{op}: the refused pick changed nothing: {g}");
    }
}
