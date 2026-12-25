//! #3792: `add_tool` says at once when the new tool's speed is outside the
//! mounted machine's spindle range. A tool the user defines keeps its stated
//! speed. The machine check at verify still holds the post, and its problem
//! line names the same fix.
//! #6537: a catalog tool above the machine's spindle limit is added at the
//! limit instead, with its feed scaled to keep the chip load, and `clamp`
//! says so. The post is not held for a speed that CamCraft chose itself.
//! Provenance: our own command and its MCP contract.
//!
//! Gate map: covers app::mcp (add_tool), app::commands::tool (AddTool),
//! app::posting (the machine check's problem line).

use super::Client;
use serde_json::{json, Value};

const MACHINE: &str = "Tormach 770MX (ML)";
const FIX: &str = "set the speed of the tool's row for the material (edit_tool), or the operation's own spindle speed, or apply_cutting_data";

/// The catalog's 3 mm end mill, at `rpm`.
fn end_mill(rpm: f64) -> Value {
    json!({
        "kind": "end_mill", "diameter": 3.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0,
        "nose_radius": 0.0, "width": 0.0, "flute_len": 9.0, "shank_d": 4.0, "shank_len": 40.0,
        "holder_d": 44.0, "holder_len": 35.0, "material_group": "aluminum", "rpm": rpm,
        "feed": 900.0, "tool_material": "carbide", "flutes": 2
    })
}

#[test]
fn add_tool_holds_a_catalog_speed_to_the_mounted_machine_and_says_so() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    let added = c.ok("add_tool", json!({ "catalog": "EM-0300-2FL" }));
    // The catalog row runs 15000 rpm at 900 mm/min: 10000 rpm keeps the chip load at 600.
    assert_eq!(
        added["clamp"],
        json!(format!("EM-0300-2FL: catalog speed 15000 rpm held to the {MACHINE}'s 10000; feed 900 -> 600 mm/min (chip load kept)")),
        "{added}"
    );
    assert_eq!(added["warning"], Value::Null, "the post is not held for it: {added}");
    // The holder note stays its own line.
    assert!(added["note"].as_str().is_some_and(|n| n.contains("BT30 ER20")), "{added}");
    let job = c.ok("get_job", json!({})).to_string();
    assert!(job.contains("10000") && !job.contains("15000"), "the tool runs the clamped speed: {job}");
    // One undo step removes the tool: nothing of the clamp stays behind.
    c.ok("undo", json!({}));
    assert!(!c.ok("get_job", json!({})).to_string().contains("EM-0300-2FL"));
}

#[test]
fn a_user_defined_speed_above_the_machine_keeps_its_value_and_warns() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    let added = c.ok("add_tool", json!({ "name": "Fast", "definition": end_mill(15000.0) }));
    assert_eq!(
        added["warning"],
        json!(format!("Fast runs 15000 rpm, above the {MACHINE}'s 10000 - the post will be held; {FIX}")),
        "{added}"
    );
    assert_eq!(added["clamp"], Value::Null, "a typed speed is never clamped: {added}");
    let job = c.ok("get_job", json!({})).to_string();
    assert!(job.contains("15000"), "the tool keeps its 15000 rpm: {job}");
}

#[test]
fn add_tool_warns_of_a_speed_below_the_mounted_machine() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    let added = c.ok("add_tool", json!({ "name": "Slow", "definition": end_mill(100.0) }));
    assert_eq!(
        added["warning"],
        json!(format!("Slow runs 100 rpm, below the {MACHINE}'s 250 - the post will be held; {FIX}")),
        "{added}"
    );
}

#[test]
fn add_tool_does_not_warn_inside_the_range_or_without_a_machine() {
    // No machine: no range to read.
    let mut bare = Client::new();
    let added = bare.ok("add_tool", json!({ "catalog": "EM-0300-2FL" }));
    assert_eq!(added["warning"], Value::Null, "{added}");
    assert_eq!(added["clamp"], Value::Null, "no machine, no limit to clamp to: {added}");
    // Inside the range, and on each limit: no warning.
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    let added = c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    assert_eq!(added["warning"], Value::Null, "{added}");
    assert_eq!(added["clamp"], Value::Null, "inside the range nothing moves: {added}");
    for (name, rpm) in [("AtMax", 10000.0), ("AtMin", 250.0)] {
        let added = c.ok("add_tool", json!({ "name": name, "definition": end_mill(rpm) }));
        assert_eq!(added["warning"], Value::Null, "{added}");
    }
}

#[test]
fn a_catalog_tool_clamped_at_the_add_does_not_hold_the_post() {
    let catalog_rpm = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t.rpm).unwrap_or(0.0);
    assert!(catalog_rpm > 10000.0, "the catalog tool starts above the limit, so the test is not vacuous: {catalog_rpm}");
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 10.0 } }));
    let added = c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    assert!(added["clamp"].is_string(), "{added}");
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "Face1" }));
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({}));
    assert_eq!(ver["gate"]["ok"], json!(true), "the machine check passes: {ver}");
}

#[test]
fn a_material_change_does_not_raise_the_clamped_speed_again() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    let added = c.ok("add_tool", json!({ "catalog": "EM-0300-2FL" }));
    assert!(added["clamp"].is_string(), "{added}");
    c.ok("set_work_material", json!({ "material": camcraft_app::tools::WorkMaterial::ALL[0].word() }));
    let job = c.ok("get_job", json!({})).to_string();
    assert!(job.contains("10000") && !job.contains("15000"), "the material change kept the clamped speed: {job}");
    // And a catalog tool added after the material is stated: its row seed is clamped too.
    let late = c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    assert!(late["warning"].is_null(), "{late}");
    let job = c.ok("get_job", json!({})).to_string();
    assert!(!job.contains("12000") && !job.contains("15000"), "no tool runs above the limit: {job}");
}

#[test]
fn verify_still_holds_the_post_and_names_the_fix() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "name": "EM-0400-2FL", "definition": end_mill(12000.0) }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "Face1" }));
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({}));
    assert_eq!(ver["gate"]["ok"], json!(false), "the machine check holds the program: {ver}");
    let text = ver.to_string();
    assert!(
        text.contains(&format!("Face1: tool EM-0400-2FL runs 12000 rpm, above the machine's 10000 - {FIX}")),
        "{text}"
    );
}
