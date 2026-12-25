//! #4583: the plasma path rules and action points over MCP - the params
//! patch sets them through the undoable edit, a bad number is refused by
//! name and changes nothing, the generated path carries the THC spans,
//! the project file keeps the rules and the cached spans, and the post
//! writes the user's THC blocks.

use super::*;

fn rules() -> Value {
    json!({
        "feed": 2500.0,
        "corner_rule": { "angle": 100.0, "feed": 0.5, "before": 1.0, "after": 1.0, "thc_lock": true },
        "small_hole_thc_lock": true,
        "action_points": [{ "x": 0.0, "y": -20.0, "length": 5.0, "thc_lock": true }]
    })
}

#[test]
fn plasma_mcp_sets_path_rules_undoably_and_refuses_bad_numbers_by_name() {
    let dir = tmp_dir("rules-edit");
    let mut c = plasma_job(&dir);
    let kinds = c.ok("list_operation_types", json!({})).to_string();
    for field in ["corner_rule", "cut_end_rule", "lead_in_rule", "action_points", "small_hole_thc_lock"] {
        assert!(kinds.contains(field), "list_operation_types names {field}");
    }
    let before = c.params();
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": rules() }));
    let p = c.params();
    assert_eq!(p["corner_rule"]["feed"], json!(0.5));
    assert_eq!(p["action_points"][0]["feed"], json!(1.0), "an action point's feed defaults to 1");
    c.ok("undo", json!({}));
    assert_eq!(c.params(), before, "one undo step clears the rules");
    let job = c.ok("get_job", json!({}));
    let bad = json!({ "corner_rule": { "angle": 100.0, "feed": 1.5, "before": 1.0, "after": 1.0 } });
    let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": bad }));
    assert!(why.contains("corner feed factor"), "{why}");
    let bad = json!({ "action_points": [{ "x": 0.0, "y": -20.0, "length": 5.0, "signal": "mark" }] });
    let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": bad }));
    assert!(why.contains("signal name"), "{why}");
    assert_eq!(c.ok("get_job", json!({})), job, "a refused edit changes nothing");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

#[test]
fn plasma_mcp_path_rules_generate_save_reopen_and_post_their_thc_blocks() {
    let dir = tmp_dir("rules-post");
    let mut c = plasma_job(&dir);
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": rules() }));
    let generated = c.ok("generate", json!({ "name": "Plasma1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    assert!(generated.to_string().contains("path rules - 8 corner(s) found"), "{generated}");
    // The rules are in the op's stamp: a changed rule makes the path stale.
    let status = |c: &mut Client| c.ok("get_job", json!({}))["operations"][0]["status"].clone();
    assert_eq!(status(&mut c), json!("ok"));
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "corner_rule": { "angle": 100.0, "feed": 0.4, "before": 1.0, "after": 1.0, "thc_lock": true } } }));
    assert_eq!(status(&mut c), json!("stale"), "a rule edit stales the cut");
    c.ok("undo", json!({}));
    assert_eq!(status(&mut c), json!("ok"));
    let file = dir.join("rules.camproj");
    c.ok("save_project", json!({ "path": file }));
    let saved = std::fs::read_to_string(&file).expect("saved");
    assert!(saved.contains("\"corner_rule\"") && saved.contains("\"signals\""), "the file keeps the rules and the spans");
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(d.params(), c.params(), "the rules round-trip the project file");
    d.ok("select_post", json!({ "post": POST }));
    d.ok("set_post_options", json!({ "script_options": { "thcOffCode": "M64 P2", "thcOnCode": "M65 P2" } }));
    let out = dir.join("rules.nc");
    let posted = d.ok("post", json!({ "post": POST, "output": out }));
    assert!(posted["lines"].as_u64().is_some_and(|n| n > 0), "{posted}");
    let nc = std::fs::read_to_string(&out).expect("posted file");
    let (offs, ons) = (nc.lines().filter(|l| l.starts_with("M64 P2")).count(), nc.lines().filter(|l| l.starts_with("M65 P2")).count());
    // The small hole's whole-cut lock swallows its 4 corner locks: one
    // span. The outline: 4 corner spans and the action point's span.
    assert_eq!((offs, ons), (6, 6), "a lock and a release per span: {nc}");
    // Without the blocks the post refuses by name and writes no file.
    let mut e = Client::new();
    e.ok("open_project", json!({ "path": file }));
    let refused = dir.join("refused.nc");
    let why = e.refused("post", json!({ "post": POST, "output": refused }));
    assert!(why.contains("thcOffCode and thcOnCode"), "{why}");
    assert!(!refused.exists());
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

#[test]
fn plasma_mcp_sets_the_corner_dwell_caches_it_and_posts_g4_at_each_dwell() {
    // #5053: the dwell rides the corner rule's key, is refused by name
    // when the records cannot state it, and survives save and reopen in
    // the rule and in the cached path.
    let dir = tmp_dir("rules-dwell");
    let mut c = plasma_job(&dir);
    let corner = |dwell: Value| json!({ "feed": 2500.0, "corner_rule": { "angle": 100.0, "feed": 0.5, "before": 1.0, "after": 1.0, "dwell": dwell } });
    let job = c.ok("get_job", json!({}));
    for bad in [json!(-1.0), json!(0.0), json!(61.0)] {
        let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": corner(bad) }));
        assert!(why.contains("corner dwell must lie from 0.001 to 60 s"), "{why}");
    }
    assert_eq!(c.ok("get_job", json!({})), job, "a refused dwell changes nothing");
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": corner(json!(0.5)) }));
    assert_eq!(c.params()["corner_rule"]["dwell"], json!(0.5));
    let generated = c.ok("generate", json!({ "name": "Plasma1" }));
    assert!(generated.to_string().contains("the torch dwells at"), "{generated}");
    let file = dir.join("dwell.camproj");
    c.ok("save_project", json!({ "path": file }));
    let saved = std::fs::read_to_string(&file).expect("saved");
    assert!(saved.contains("\"dwell\": 0.5") && saved.contains("\"dwells\""), "the file keeps the dwell and the cached dwells");
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(d.params(), c.params(), "the dwell round-trips the project file");
    assert_eq!(d.ok("get_job", json!({}))["operations"][0]["status"], json!("ok"), "the cached dwells load whole");
    d.ok("select_post", json!({ "post": POST }));
    let out = dir.join("dwell.nc");
    d.ok("post", json!({ "post": POST, "output": out }));
    let nc = std::fs::read_to_string(&out).expect("posted file");
    let dwells = nc.lines().filter(|l| *l == "G4 P0.5").count();
    assert!(dwells >= 4 && dwells == nc.matches("G4 ").count(), "a G4 P0.5 at each ruled corner: {nc}");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}
