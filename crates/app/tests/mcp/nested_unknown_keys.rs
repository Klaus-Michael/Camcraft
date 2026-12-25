//! #4783: an unknown key in a nested object of a tool's arguments is
//! refused by name and changes nothing (a cutting row of `edit_tool`, a
//! chain override of a Contour patch, the pattern objects of
//! `add_hole_pattern`, `set_stock`'s `angles_deg`), and a `post` that is
//! refused leaves the between-setups choice as it was. #3218: an empty
//! list of a known field (a Drill's `cross`, a Laser Profile's
//! `cut_sequence` and `contour_leads`) is not written back, but it is a
//! known key, so `edit_operation` takes it; an unknown key stays refused.
//!
//! Gate map: covers app::mcp::nested_keys (unlisted, in_lists, lost),
//! app::commands::operation::params_patch (nested_keys: kept_empty),
//! app::mcp::tool_edit, app::mcp::hole_pattern_tools,
//! app::mcp::stock_tools, app::mcp::tools (post).

use super::{tmp_dir, write_box_stl, Client};
use serde_json::{json, Value};

fn job(tag: &str) -> Client {
    let dir = tmp_dir(tag);
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    let _ = std::fs::remove_dir_all(&dir);
    c
}

fn tool_def(c: &mut Client) -> Value {
    let job = c.ok("get_job", json!({}));
    job["tools"].as_array().and_then(|t| t.iter().find(|t| t["name"] == json!("EM-0400-2FL"))).cloned().expect("the tool is listed")
}

#[test]
fn a_cutting_row_with_an_unknown_key_is_refused_by_name() {
    let mut c = job("4783-row");
    let before = tool_def(&mut c);
    let row = json!({ "material": "mild_steel", "rpm": 4000.0, "feed": 800.0, "step_over": 1.5 });
    let why = c.refused("edit_tool", json!({ "name": "EM-0400-2FL", "patch": { "cutting_data": [row] } }));
    assert!(why.contains("cutting_data[0].step_over"), "{why}");
    assert_eq!(tool_def(&mut c), before, "a refused patch changes nothing");

    // The known spelling, and a row that only states the required keys, land.
    let row = json!({ "material": "mild_steel", "rpm": 4000.0, "feed": 800.0, "stepover": 1.5 });
    let ok = c.ok("edit_tool", json!({ "name": "EM-0400-2FL", "patch": { "cutting_data": [row] } }));
    let rows = ok["definition"]["cutting_data"].as_array().cloned().unwrap_or_default();
    assert!(rows.iter().any(|r| r["material"] == json!("mild_steel") && r["stepover"] == json!(1.5)), "{ok}");
}

#[test]
fn a_chain_override_with_an_unknown_key_is_refused_by_name() {
    let dir = tmp_dir("4783-chain");
    let dxf = dir.join("profile.dxf");
    std::fs::write(&dxf, "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
        0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nrim\n90\n4\n70\n1\n\
        10\n0\n20\n0\n10\n40\n20\n0\n10\n40\n20\n40\n10\n0\n20\n40\n0\nENDSEC\n0\nEOF\n").expect("write synthetic profile");
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("import_dxf", json!({ "path": dxf.display().to_string() }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    let features = c.ok("list_features", json!({ "model": "profile" }));
    let feature = features["chains"].as_array().expect("profile chains").iter()
        .find(|chain| chain["closed"] == json!(true)).expect("closed profile chain")["id"]
        .as_str().expect("chain feature id");
    let chain = feature.strip_prefix("sketch_chain:").expect("sketch chain feature");
    let add = |c: &mut Client, over: Value| {
        c.call("add_operation", json!({ "kind": "Contour", "tool": "EM-0400-2FL", "source": "profile", "params": { "chain_overrides": [over] } }))
    };
    let (err, why) = add(&mut c, json!({ "entity": "profile", "chain": chain, "sid": "inside" }));
    assert!(err, "the wrong key name must be refused, got {why}");
    assert!(why.as_str().is_some_and(|w| w.contains("chain_overrides[0].sid")), "{why}");
    let ops = c.ok("get_job", json!({}))["operations"].as_array().map_or(0, Vec::len);
    assert_eq!(ops, 0, "a refused add makes no operation");

    // The real keys land, and a key at its unwritten default (`reverse`
    // false is not written back) is a known key, not an unknown one.
    let (err, body) = add(&mut c, json!({ "entity": "profile", "chain": chain, "side": "inside", "reverse": false }));
    assert!(!err, "{body}");
    let name = body["operation"].as_str().expect("named").to_owned();
    let patch = json!({ "chain_overrides": [{ "entity": "profile", "chain": chain, "revers": true }] });
    let why = c.refused("edit_operation", json!({ "name": name, "params": patch }));
    assert!(why.contains("chain_overrides[0].revers"), "{why}");
    std::fs::remove_dir_all(dir).expect("remove profile fixture");
}

fn pattern_refusal(c: &mut Client, pattern: Value) -> String {
    let why = c.refused("add_hole_pattern", json!({ "kind": "Drill", "tool": "DR-0600", "pattern": pattern, "diameter": 6.0, "depth": 5.0 }));
    let ops = c.ok("get_job", json!({}))["operations"].as_array().map_or(0, Vec::len);
    assert_eq!(ops, 0, "a refused pattern makes no operation");
    why
}

#[test]
fn a_hole_pattern_object_with_an_unknown_key_is_refused_by_name() {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 80.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "DR-0600" }));

    // A 45 degree start under a wrong key name must not drill at 0 degrees.
    let why = pattern_refusal(&mut c, json!({ "circle": { "center": [0.0, 0.0], "diameter": 50.0, "count": 4, "start_angle_deg": 45.0 } }));
    assert!(why.contains("pattern.circle.start_angle_deg") && why.contains("span, start_angle"), "{why}");
    let why = pattern_refusal(&mut c, json!({ "line": { "start": [0.0, 0.0], "pitch": 10.0, "count": 3, "angle_deg": 30.0 } }));
    assert!(why.contains("pattern.line.angle_deg"), "{why}");
    let why = pattern_refusal(&mut c, json!({ "grid": { "start": [0.0, 0.0], "pitch_x": 10.0, "pitchy": 10.0, "count_x": 2, "count_y": 2 } }));
    assert!(why.contains("pattern.grid.pitchy"), "{why}");
    let spot = json!({ "tool": "DR-0600", "depth": 1.0, "dept": 2.0 });
    let why = c.refused("add_hole_pattern", json!({ "kind": "Drill", "tool": "DR-0600", "pattern": { "points": [[0.0, 0.0]] }, "diameter": 6.0, "depth": 5.0, "spot": spot }));
    assert!(why.contains("spot.dept"), "{why}");

    // Each documented key is still taken.
    c.ok("add_hole_pattern", json!({
        "kind": "Drill", "tool": "DR-0600", "name": "Arc",
        "pattern": { "circle": { "center": [0.0, 0.0], "diameter": 50.0, "count": 3, "start_angle": 45.0, "span": 90.0 } },
        "diameter": 6.0, "depth": 5.0
    }));
}

#[test]
fn stock_angles_with_an_unknown_key_are_refused_by_name() {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let cyl = json!({ "diameter": 40.0, "height": 100.0 });
    c.ok("set_stock", json!({ "cylinder": cyl }));
    let before = c.ok("get_job", json!({}));

    // A turn under a wrong key name must not land as "Along Z".
    let why = c.refused("set_stock", json!({ "cylinder": cyl, "angles_deg": { "yaw_deg": 90.0 } }));
    assert!(why.contains("angles_deg.yaw_deg") && why.contains("pitch, roll, yaw"), "{why}");
    let why = c.refused("set_stock", json!({ "cylinder": cyl, "angles_deg": [0.0, 90.0, 0.0] }));
    assert!(why.contains("angles_deg"), "{why}");
    // A box or cylinder key that the reader does not know is not dropped.
    let why = c.refused("set_stock", json!({ "cylinder": { "diameter": 40.0, "height": 100.0, "lenght": 120.0 } }));
    assert!(why.contains("lenght"), "{why}");
    assert_eq!(c.ok("get_job", json!({})), before, "a refused stock changes nothing");

    let ok = c.ok("set_stock", json!({ "cylinder": cyl, "angles_deg": { "pitch": 90.0 } }));
    assert_ne!(ok["axis"], json!("Along Z"), "the stated turn lands: {ok}");
}

#[test]
fn a_refused_post_leaves_the_between_setups_choice_as_it_was() {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("add_setup", json!({ "name": "S1" }));
    c.ok("add_setup", json!({ "name": "S2" }));
    let before = c.ok("get_post_options", json!({}))["options"]["between_setups"].clone();
    let other = if before == json!("optional-stop") { "stop" } else { "optional-stop" };
    let job = c.ok("get_job", json!({}));

    let dir = tmp_dir("4783-post");
    let nc = dir.join("out.nc");
    // Nothing is generated, so the post is refused.
    let why = c.refused("post", json!({ "output": nc.display().to_string(), "post": "Fanuc", "between_setups": other }));
    assert!(!why.contains("between_setups"), "refused for the program, not for the word: {why}");
    assert!(!nc.exists(), "a refused post writes no program");
    let _ = std::fs::remove_dir_all(&dir);

    let after = c.ok("get_post_options", json!({}))["options"]["between_setups"].clone();
    assert_eq!(after, before, "a refused post changes no post option");
    // The document and both history stacks are as they were.
    assert_eq!(c.ok("get_job", json!({})), job, "a refused post leaves no undo or redo step");
    c.refused("redo", json!({}));
}

fn op_params(c: &mut Client, kind: &str) -> Value {
    c.ok("get_job", json!({}))["operations"][0]["params"][kind].clone()
}

/// The project file does not write an empty list, so `get_job` has no key.
fn gone(v: &Value) -> bool {
    v.is_null()
}

#[test]
fn a_drill_takes_an_empty_cross_list_and_an_unknown_key_stays_refused() {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 80.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "DR-0600" }));
    c.ok("add_hole_pattern", json!({ "kind": "Drill", "tool": "DR-0600", "name": "D",
        "pattern": { "points": [[0.0, 0.0], [10.0, 0.0]] }, "diameter": 6.0, "depth": 5.0 }));
    c.ok("edit_operation", json!({ "name": "D", "params": { "cross": [] } }));
    let after = op_params(&mut c, "drill")["cross"].clone();
    assert!(gone(&after), "no cross holes: {after}");

    let why = c.refused("edit_operation", json!({ "name": "D", "params": { "crosss": [] } }));
    assert!(why.contains("unknown field crosss"), "{why}");
    let why = c.refused("edit_operation", json!({ "name": "D", "params": { "label": "" } }));
    assert!(why.contains("unknown field label"), "{why}");
}

#[test]
fn a_laser_profile_takes_an_empty_cut_sequence_and_empty_leads() {
    let dir = tmp_dir("3218-laser");
    let mch = dir.join("laser.mch");
    std::fs::write(&mch, super::laser_profile::LASER).expect("write mch");
    let stl = dir.join("plate.stl");
    std::fs::write(&stl, super::laser_profile::holed_plate_stl()).expect("write stl");
    let mut c = Client::new();
    c.ok("load_machine", json!({ "path": mch }));
    c.ok("add_tool", json!({ "catalog": "LZ-KERF-020", "name": "Beam" }));
    c.ok("import_model", json!({ "path": stl, "name": "plate" }));
    c.ok("add_operation", json!({ "kind": "Laser Profile", "name": "L", "tool": "Beam", "source": "plate",
        "params": { "clearance_z": 10.0, "top_z": 3.0, "bottom_z": 0.0, "feed": 1200.0 } }));

    c.ok("edit_operation", json!({ "name": "L", "params": { "cut_sequence": [], "contour_leads": [] } }));
    let after = op_params(&mut c, "laser_profile");
    assert!(gone(&after["cut_sequence"]) && gone(&after["contour_leads"]), "{after}");

    let why = c.refused("edit_operation", json!({ "name": "L", "params": { "cut_sequense": [] } }));
    assert!(why.contains("unknown field cut_sequense"), "{why}");
    let _ = std::fs::remove_dir_all(dir);
}

// Moved from `mcp.rs` unchanged (#7479 review, the 400-line law).
#[test]
fn a_nested_patch_typo_is_refused_by_its_path() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "EM-0400-2FL" }));
    // One level down: `ofset` would have been dropped by serde and the
    // edit reported done while clearance stayed at +25.
    let msg = c.refused("edit_operation", json!({ "name": "Face1", "params": { "clearance_z": { "ofset": 50.0 } } }));
    assert!(msg.contains("unknown field clearance_z.ofset"), "{msg}");
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["params"]["face"]["clearance_z"]["offset"], json!(25.0), "{job}");
    // The same typo on add_operation, and the right spelling lands.
    let msg = c.refused("add_operation", json!({ "kind": "face", "tool": "EM-0400-2FL", "params": { "cut_z": { "referense": "fixed" } } }));
    assert!(msg.contains("unknown field cut_z.referense"), "{msg}");
    let edit = c.ok("edit_operation", json!({ "name": "Face1", "params": { "clearance_z": { "offset": 50.0 } } }));
    assert_eq!(edit["params"]["face"]["clearance_z"]["offset"], json!(50.0), "{edit}");
}
