//! #1883: the Waterjet Profile through headless MCP - a waterjet .mch
//! mounted, a nozzle tool, the op added with tabs, edited, undone,
//! redone and generated.
//! Gate map (#1883): covers app::mcp::tools, app::mcp::edit,
//! app::mcp::setup_tools, app::project (waterjet_dto).
//! Gate map (#3983, `mcp_waterjet/picks.rs`): covers app::mcp (edit,
//! job kind list), app::operation (pick_kinds, waterjet_op).
//! Provenance: our own MCP tests; the holed plate follows mcp_plasma.rs.

mod pocket_support;
// #5107: the sheet lead plan on the waterjet profile.
#[path = "mcp_waterjet/lead_plan.rs"]
mod lead_plan;
// #3983: the start and exit picks on the waterjet profile.
#[path = "mcp_waterjet/picks.rs"]
mod picks;

use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::mcp::Server;
use serde_json::{json, Value};
use std::path::PathBuf;

const WATERJET: &str = r#"{"general":{"model":"Waterjet test","kind":"waterjet"},"kinematics":{"default":{"parts":[{"name":"X","type":"linear","travel":{"min":-100,"max":360}},{"name":"Y","type":"linear","travel":{"min":-150,"max":150}},{"name":"Z","type":"linear","travel":{"min":-20,"max":60}},{"name":"nozzle","type":"head"}]}},"controller":{"synced_configuration":{"parts":{"X":{"coordinate":0,"max_normal_speed":1000},"Y":{"coordinate":1,"max_normal_speed":700},"Z":{"coordinate":2,"max_normal_speed":500}}}}}"#;

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let reply = self
            .server
            .handle(&json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } }))
            .expect("a request gets a response");
        let result = &reply["result"];
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        let err = result["isError"] == json!(true);
        (err, if err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() })
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn params(&mut self) -> Value {
        let job = self.ok("get_job", json!({}));
        job["operations"].as_array().and_then(|ops| ops.iter().find(|o| o["name"] == json!("Jet1"))).expect("Jet1")["params"]
            ["waterjet_profile"]
            .clone()
    }
}

fn tmp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!("camcraft-mcp-waterjet-1883-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("temp directory");
    path
}

/// A 40 x 40 x 5 mm plate with a 10 x 10 mm through hole.
fn holed_plate() -> Mesh {
    let ring = |h: f64, z: f64| [Point3::new(-h, -h, z), Point3::new(h, -h, z), Point3::new(h, h, z), Point3::new(-h, h, z)];
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let mut facets = Vec::new();
    for (z, up) in [(5.0, true), (0.0, false)] {
        let (outer, inner) = (ring(20.0, z), ring(5.0, z));
        for i in 0..4 {
            let j = (i + 1) % 4;
            facets.extend(if up { quad(outer[i], outer[j], inner[j], inner[i]) } else { quad(outer[i], inner[i], inner[j], outer[j]) });
        }
    }
    for (radius, outward) in [(20.0, true), (5.0, false)] {
        let (lo, hi) = (ring(radius, 0.0), ring(radius, 5.0));
        for i in 0..4 {
            let j = (i + 1) % 4;
            facets.extend(if outward { quad(lo[i], lo[j], hi[j], hi[i]) } else { quad(lo[i], hi[i], hi[j], lo[j]) });
        }
    }
    Mesh::from_facets(facets)
}

#[test]
fn waterjet_profile_is_added_edited_undone_redone_and_generated_over_mcp() {
    let dir = tmp_dir();
    let mch = dir.join("wj.mch");
    std::fs::write(&mch, WATERJET).expect("write mch");
    let stl = dir.join("plate.stl");
    pocket_support::write_stl(&holed_plate(), &stl);
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("load_machine", json!({ "path": mch }));
    // A nozzle from a full definition: the torch's shape, the waterjet kind.
    c.ok("add_tool", json!({ "catalog": "PT-KERF-150", "name": "T0" }));
    let mut def = c.ok("get_job", json!({}))["tools"][0]["definition"].clone();
    def["kind"] = json!("waterjet");
    def["diameter"] = json!(0.8);
    c.ok("add_tool", json!({ "name": "Nozzle", "definition": def }));
    c.ok("import_model", json!({ "path": stl, "name": "plate" }));
    let added = c.ok("add_operation", json!({
        "kind": "Waterjet Profile", "name": "Jet1", "tool": "Nozzle", "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "feed": 250.0,
            "tabs": { "count": 1, "width": 2.0, "at": [[20.0, 0.0]] } }
    }));
    assert_eq!(added["kind"], json!("Waterjet Profile"), "{added}");
    let before = c.params();
    assert_eq!(before["tabs"]["count"], json!(1), "{before}");
    let edited = c.ok("edit_operation", json!({ "name": "Jet1", "params": { "pierce_time": 2.5 } }));
    assert_eq!(edited["params"]["waterjet_profile"]["pierce_time"], json!(2.5), "{edited}");
    c.ok("undo", json!({}));
    assert_eq!(c.params(), before);
    c.ok("redo", json!({}));
    assert_eq!(c.params()["pierce_time"], json!(2.5));
    let generated = c.ok("generate", json!({ "name": "Jet1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #4584: the corner loops and the overcut are plain keys of the
/// operation's params over MCP - set, read back, undone, generated, and
/// refused by name when a number is out of range.
#[test]
fn corner_loops_and_the_overcut_are_edited_undone_and_generated_over_mcp() {
    let dir = std::env::temp_dir().join(format!("camcraft-mcp-waterjet-4584-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp directory");
    let mch = dir.join("wj.mch");
    std::fs::write(&mch, WATERJET).expect("write mch");
    let stl = dir.join("plate.stl");
    pocket_support::write_stl(&holed_plate(), &stl);
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("load_machine", json!({ "path": mch }));
    c.ok("add_tool", json!({ "catalog": "PT-KERF-150", "name": "T0" }));
    let mut def = c.ok("get_job", json!({}))["tools"][0]["definition"].clone();
    def["kind"] = json!("waterjet");
    def["diameter"] = json!(0.8);
    c.ok("add_tool", json!({ "name": "Nozzle", "definition": def }));
    c.ok("import_model", json!({ "path": stl, "name": "plate" }));
    c.ok("add_operation", json!({
        "kind": "Waterjet Profile", "name": "Jet1", "tool": "Nozzle", "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "feed": 250.0 }
    }));
    let before = c.params();
    assert!(before.get("corner_loops").is_none() && before.get("overcut").is_none(), "{before}");
    let loops = json!({ "min_angle": 60.0, "size": 3.0, "shape": "triangle" });
    let edited = c.ok("edit_operation", json!({ "name": "Jet1", "params": { "corner_loops": loops, "overcut": 2.0 } }));
    assert_eq!(edited["params"]["waterjet_profile"]["corner_loops"], loops, "{edited}");
    assert_eq!(edited["params"]["waterjet_profile"]["overcut"], json!(2.0), "{edited}");
    c.ok("undo", json!({}));
    assert_eq!(c.params(), before);
    c.ok("redo", json!({}));
    assert_eq!(c.params()["corner_loops"]["shape"], json!("triangle"));
    let (err, why) = c.call("edit_operation", json!({ "name": "Jet1", "params": { "overcut": -1.0 } }));
    assert!(err && why.to_string().contains("the overcut must be zero or more"), "{why}");
    assert_eq!(c.params()["overcut"], json!(2.0), "the refusal changes nothing");
    let generated = c.ok("generate", json!({ "name": "Jet1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    c.ok("edit_operation", json!({ "name": "Jet1", "params": { "corner_loops": null, "overcut": 0.0 } }));
    assert_eq!(c.params(), before, "null and 0 remove the two keys");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #5052: the path rules over MCP - the plasma profile's keys, listed,
/// set through the undoable params patch, refused by name (a bad factor,
/// a THC lock the jet has not got), generated, in the op's stamp, and
/// kept by the project file only when set.
#[test]
fn waterjet_mcp_sets_path_rules_undoably_saves_and_regenerates() {
    let dir = std::env::temp_dir().join(format!("camcraft-mcp-waterjet-5052-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp directory");
    let mch = dir.join("wj.mch");
    std::fs::write(&mch, WATERJET).expect("write mch");
    let stl = dir.join("plate.stl");
    pocket_support::write_stl(&holed_plate(), &stl);
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("load_machine", json!({ "path": mch }));
    c.ok("add_tool", json!({ "catalog": "PT-KERF-150", "name": "T0" }));
    let mut def = c.ok("get_job", json!({}))["tools"][0]["definition"].clone();
    def["kind"] = json!("waterjet");
    def["diameter"] = json!(0.8);
    c.ok("add_tool", json!({ "name": "Nozzle", "definition": def }));
    c.ok("import_model", json!({ "path": stl, "name": "plate" }));
    c.ok("add_operation", json!({
        "kind": "Waterjet Profile", "name": "Jet1", "tool": "Nozzle", "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "feed": 250.0 }
    }));
    let kinds = c.ok("list_operation_types", json!({})).to_string();
    for field in ["corner_rule", "cut_end_rule", "lead_in_rule", "action_points", "small_hole_thc_lock"] {
        assert!(kinds.contains(field), "list_operation_types names {field}");
    }
    let plain = dir.join("plain.camproj");
    c.ok("save_project", json!({ "path": plain }));
    assert!(!std::fs::read_to_string(&plain).expect("saved").contains("corner_rule"), "no rule, no key");
    let before = c.params();
    let rules = json!({
        "corner_rule": { "angle": 100.0, "feed": 0.5, "before": 1.0, "after": 1.0 },
        "action_points": [{ "x": 0.0, "y": -20.0, "length": 5.0, "feed": 0.4 }]
    });
    c.ok("edit_operation", json!({ "name": "Jet1", "params": rules }));
    assert_eq!(c.params()["corner_rule"]["feed"], json!(0.5));
    assert_eq!(c.params()["action_points"][0]["feed"], json!(0.4));
    c.ok("undo", json!({}));
    assert_eq!(c.params(), before, "one undo step clears the rules");
    c.ok("redo", json!({}));
    let set = c.params();
    for (bad, words) in [
        (json!({ "corner_rule": { "angle": 100.0, "feed": 1.5, "before": 1.0, "after": 1.0 } }), "corner feed factor"),
        (json!({ "corner_rule": { "angle": 100.0, "feed": 0.5, "before": 1.0, "after": 1.0, "thc_lock": true } }), "THC"),
    ] {
        let (err, why) = c.call("edit_operation", json!({ "name": "Jet1", "params": bad }));
        assert!(err && why.to_string().contains("waterjet profile") && why.to_string().contains(words), "{why}");
        assert_eq!(c.params(), set, "a refused edit changes nothing");
    }
    let generated = c.ok("generate", json!({ "name": "Jet1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    assert!(generated.to_string().contains("waterjet: path rules - "), "{generated}");
    let status = |c: &mut Client| c.ok("get_job", json!({}))["operations"][0]["status"].clone();
    assert_eq!(status(&mut c), json!("ok"));
    c.ok("edit_operation", json!({ "name": "Jet1", "params": { "corner_rule": { "angle": 100.0, "feed": 0.4, "before": 1.0, "after": 1.0 } } }));
    assert_eq!(status(&mut c), json!("stale"), "a rule edit stales the cut");
    c.ok("undo", json!({}));
    assert_eq!(status(&mut c), json!("ok"));
    let file = dir.join("rules.camproj");
    c.ok("save_project", json!({ "path": file }));
    assert!(std::fs::read_to_string(&file).expect("saved").contains("\"corner_rule\""), "the file keeps the rules");
    let mut d = Client { server: Server::new(), next: 1 };
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(d.params(), c.params(), "the rules round-trip the project file");
    let _ = std::fs::remove_dir_all(&dir);
}
