//! #4095: the Drill operation's deep-hole pecking group over MCP: it rides
//! `edit_operation` as a `deep_peck` object (`null` turns it off), a value that
//! makes no chain is refused by name, the group posts as plain moves (no G83),
//! and it rides the project file and comes back.
//! Provenance: our own test over the MCP drill surface; the behaviour is the
//! deep-hole peck of the published HEIDENHAIN manuals, read for behaviour only.
//!
//! Gate map: covers app::mcp (edit_operation), app::operation::types (deep_peck),
//! app::project (deep_peck_dto, deep_peck_version).

use crate::{tmp_dir, write_bored_disc_stl, Client};
use serde_json::json;

fn words(text: &str, word: &str) -> usize {
    text.lines().filter(|l| l.split_whitespace().any(|w| w == word)).count()
}

#[test]
fn the_group_rides_edit_operation_posts_plain_moves_and_round_trips_the_file() {
    let dir = tmp_dir("deep-peck-group");
    let stl = dir.join("disc.stl");
    write_bored_disc_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 30.0, "dy": 30.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0400", "source": "disc", "name": "D1" }));
    c.ok("detect_holes", json!({ "name": "D1" }));
    let group = json!({
        "decrement": 0.5, "min_peck": 1.0, "chip_break_depth": 0.0, "chip_break_retract": 0.2,
        "advance_stop": 0.5, "start_depth": 0.0
    });

    // A value that makes no chain is refused by name, and nothing changes.
    let bad = json!({ "decrement": 0.5, "min_peck": 1.0, "chip_break_depth": 0.0, "chip_break_retract": 0.2, "advance_stop": 0.0, "start_depth": 0.0 });
    let why = c.refused("edit_operation", json!({ "name": "D1", "params": { "cycle": "deep", "peck": 2.0, "deep_peck": bad } }));
    assert!(why.contains("advance stop"), "{why}");
    let why = c.refused("edit_operation", json!({ "name": "D1", "params": { "cycle": "peck", "peck": 2.0, "deep_peck": group } }));
    assert!(why.contains("needs cycle Deep"), "{why}");

    c.ok("edit_operation", json!({ "name": "D1", "params": { "cycle": "deep", "peck": 2.0, "deep_peck": group } }));
    c.ok("generate", json!({ "name": "D1" }));
    let nc = dir.join("deep.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let program = std::fs::read_to_string(&nc).expect("program");
    assert_eq!(words(&program, "G83") + words(&program, "G73") + words(&program, "G81"), 0, "plain moves, no cycle:\n{program}");
    assert!(words(&program, "G01") + words(&program, "G1") >= 3, "the pecks are written:\n{program}");

    // The group changes the cycle away from Deep: refused, the group stays.
    let why = c.refused("edit_operation", json!({ "name": "D1", "params": { "cycle": "drill" } }));
    assert!(why.contains("turn deep-hole pecking off before changing the cycle"), "{why}");

    // File round trip: the group comes back.
    let file = dir.join("deep.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let text = std::fs::read_to_string(&file).expect("file");
    assert!(text.contains("\"deep_peck\""), "the group is written");
    let mut back = Client::new();
    back.ok("open_project", json!({ "path": file.display().to_string() }));
    let job = back.ok("get_job", json!({}));
    let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "D1")).cloned().expect("D1");
    assert_eq!(op["params"]["drill"]["deep_peck"]["decrement"], json!(0.5), "{op}");

    // `null` turns it off and the plain Deep cycle posts G83 again.
    c.ok("edit_operation", json!({ "name": "D1", "params": { "deep_peck": null } }));
    c.ok("generate", json!({ "name": "D1" }));
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let program = std::fs::read_to_string(&nc).expect("program");
    assert!(words(&program, "G83") > 0, "{program}");
    let _ = std::fs::remove_dir_all(&dir);
}
