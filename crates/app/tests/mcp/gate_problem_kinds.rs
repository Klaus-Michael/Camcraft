//! #5859 I2: each problem of the program gate is a verify finding that
//! keeps `kind: "post_gate"` and names its clause in `gate_kind`; the
//! message is the gate's text, and the refused post gives the same text.
//! Provenance: our own MCP contract; the job is made here.

use super::Client;
use serde_json::{json, Value};

#[test]
fn each_gate_problem_of_verify_names_its_clause_and_keeps_post_gate() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX (ML)" }));
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 10.0 } }));
    let tool = json!({
        "kind": "end_mill", "diameter": 3.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0,
        "nose_radius": 0.0, "width": 0.0, "flute_len": 9.0, "shank_d": 4.0, "shank_len": 40.0,
        "holder_d": 44.0, "holder_len": 35.0, "material_group": "aluminum", "rpm": 12000.0,
        "feed": 900.0, "tool_material": "carbide", "flutes": 2
    });
    c.ok("add_tool", json!({ "name": "EM; 12000", "definition": tool }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM; 12000", "name": "Face1" }));
    c.ok("generate", json!({}));

    let ver = c.ok("verify", json!({}));
    let problems: Vec<Value> = ver["gate"]["problems"].as_array().cloned().unwrap_or_default();
    assert!(!problems.is_empty(), "the machine check holds the program: {ver}");
    assert_eq!(ver["gate"]["problem_kinds"].as_array().map(Vec::len), Some(problems.len()), "{ver}");
    let gate: Vec<&Value> = ver["findings"].as_array().expect("findings").iter().filter(|f| f["kind"] == "post_gate").collect();
    assert_eq!(gate.len(), problems.len(), "one finding for each problem: {ver}");
    for (i, f) in gate.iter().enumerate() {
        assert_eq!(f["message"], problems[i], "{f}");
        assert_eq!(f["gate_kind"], ver["gate"]["problem_kinds"][i], "{f}");
        assert_eq!((&f["op"], &f["move"], &f["blocks_post"]), (&Value::Null, &Value::Null, &json!(true)), "{f}");
    }
    let limits = gate.iter().find(|f| f["gate_kind"] == "machine_limits").expect("the machine clause names itself");
    assert!(limits["message"].as_str().is_some_and(|m| m.contains("EM; 12000 runs 12000 rpm")), "{limits}");

    let texts: Vec<&str> = problems.iter().filter_map(Value::as_str).collect();
    let out = std::env::temp_dir().join(format!("camcraft-mcp-gate-kinds-{}.nc", std::process::id()));
    let why = c.refused("post", json!({ "output": out.display().to_string() }));
    // The tool names itself first ("post: "); the refusal text is the gate's, as before.
    assert!(why.contains(&format!("post blocked - {} (nothing was written", texts.join("; "))), "{why}");
    assert!(!out.exists(), "nothing written");
}
