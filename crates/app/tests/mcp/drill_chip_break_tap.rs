//! #3482: the drill's `chip_break_tap` cycle word - a rigid tap that backs
//! out of its thread between pecks. The word rides `edit_operation`,
//! generation, the post and the project file. The Fanuc post writes the
//! peck as Q on G84 after M29 S; a post that does not declare
//! `tapChipBreak` refuses the tap by name and writes no file.
//! Provenance: our own tests over the MCP drill surface; the peck rigid
//! tapping cycle is the Fanuc operator's manual (B-64604EN-2), read for
//! behaviour only.

use super::super::{tmp_dir, write_bored_disc_stl, Client};
use serde_json::json;

fn g84(text: &str) -> Vec<&str> {
    text.lines().map(str::trim).filter(|l| l.split_whitespace().any(|w| w == "G84")).collect()
}

#[test]
fn the_chip_break_tap_word_posts_q_on_fanuc_and_is_refused_by_name_elsewhere() {
    let dir = tmp_dir("drill-chip-break-tap");
    let stl = dir.join("disc.stl");
    write_bored_disc_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 30.0, "dy": 30.0, "dz": 10.0 } }));
    // The tap drill opens the hole to its floor; the tap stops 2 mm above it.
    c.ok("add_tool", json!({ "catalog": "DR-0500" }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0500", "source": "disc", "name": "D1" }));
    c.ok("detect_holes", json!({ "name": "D1" }));
    c.ok("add_tool", json!({ "catalog": "TAP-M6" }));
    c.ok("add_operation", json!({
        "kind": "drill", "tool": "TAP-M6", "source": "disc", "name": "T1",
        "params": { "bottom_z": { "reference": "top_of_model", "offset": -4.0 } }
    }));
    c.ok("detect_holes", json!({ "name": "T1" }));
    c.ok("generate", json!({ "name": "D1" }));
    c.ok("set_post_options", json!({ "script_options": { "rigidTapM29": true } }));

    // Auto with a tap is the plain rigid tap, with or without a peck in the field.
    c.ok("edit_operation", json!({ "name": "T1", "params": { "peck": 2.0 } }));
    c.ok("generate", json!({ "name": "T1" }));
    let plain_nc = dir.join("plain.nc");
    c.ok("post", json!({ "output": plain_nc.display().to_string(), "post": "Fanuc" }));
    let plain = std::fs::read_to_string(&plain_nc).expect("plain program");
    let blocks = g84(&plain);
    assert_eq!(blocks.len(), 1, "{plain}");
    assert!(!blocks[0].split_whitespace().any(|w| w.starts_with('Q')), "a plain tap has no Q: {plain}");

    // The chip-break tap with no stated peck is refused at generation, by name.
    c.ok("edit_operation", json!({ "name": "T1", "params": { "cycle": "chip_break_tap", "peck": 0.0 } }));
    let why = c.refused("generate", json!({ "name": "T1" }));
    assert!(why.contains("chip-break tap") && why.contains("state the peck depth"), "{why}");

    c.ok("edit_operation", json!({ "name": "T1", "params": { "peck": 2.0 } }));
    c.ok("generate", json!({ "name": "T1" }));
    let peck_nc = dir.join("peck.nc");
    c.ok("post", json!({ "output": peck_nc.display().to_string(), "post": "Fanuc" }));
    let peck = std::fs::read_to_string(&peck_nc).expect("chip-break program");
    let blocks = g84(&peck);
    assert_eq!(blocks.len(), 1, "{peck}");
    assert!(blocks[0].split_whitespace().any(|w| w == "Q2."), "the peck is Q on G84: {peck}");
    let lines: Vec<&str> = peck.lines().map(str::trim).collect();
    let at = lines.iter().position(|l| *l == blocks[0]).expect("the G84 line");
    assert!(lines[at - 1].starts_with("M29 S"), "rigid mode is stated before the peck cycle: {peck}");
    assert!(!lines.iter().any(|l| l.split_whitespace().any(|w| w == "G01")), "the pecks are the cycle's, not moves: {peck}");

    // A post that does not declare the capability refuses the tap and writes no file.
    for post in ["Haas", "LinuxCNC", "Heidenhain"] {
        let out = dir.join(format!("{post}.nc"));
        let why = c.refused("post", json!({ "output": out.display().to_string(), "post": post }));
        assert!(why.contains("T1") && why.contains("chip-break tap") && why.contains("tapChipBreak"), "{post}: {why}");
        assert!(!out.exists(), "{post}: a refused post writes no file");
    }

    let file = dir.join("tap.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let mut back = Client::new();
    back.ok("open_project", json!({ "path": file.display().to_string() }));
    let job = back.ok("get_job", json!({}));
    let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "T1")).cloned().expect("T1");
    assert_eq!(op["params"]["drill"]["cycle"], json!("chip_break_tap"), "{op}");
    assert_eq!(op["params"]["drill"]["peck"], json!(2.0), "{op}");
    let _ = std::fs::remove_dir_all(&dir);
}
