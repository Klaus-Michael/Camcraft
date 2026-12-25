//! #4585: holding tabs on the plasma profile over MCP - the params patch
//! sets automatic and manual tabs through the undoable edit, a bad
//! number is refused by name and changes nothing, the generated cut is
//! lit once per stretch between the tabs, the plasma laws read it, the
//! project file keeps the tabs, and the post strikes the torch per
//! stretch.

use super::*;

fn auto_tabs() -> Value {
    json!({ "tabs": { "width": 2.0, "auto": { "count": 4 } } })
}

#[test]
fn plasma_mcp_sets_automatic_tabs_undoably_and_refuses_bad_numbers_by_name() {
    let dir = tmp_dir("tabs-edit");
    let mut c = plasma_job(&dir);
    let kinds = c.ok("list_operation_types", json!({})).to_string();
    assert!(kinds.contains("tabs"), "list_operation_types names the tabs");
    let before = c.params();
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": auto_tabs() }));
    let p = c.params();
    assert_eq!(p["tabs"]["auto"], json!({ "count": 4 }), "{p}");
    assert_eq!(p["tabs"]["width"], json!(2.0), "{p}");
    c.ok("undo", json!({}));
    assert_eq!(c.params(), before, "one undo step clears the tabs");
    let job = c.ok("get_job", json!({}));
    let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "width": 0.0, "auto": { "count": 4 } } } }));
    assert!(why.contains("tab width"), "{why}");
    let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "width": 2.0 } } }));
    assert!(why.contains("tab"), "{why}");
    assert_eq!(c.ok("get_job", json!({})), job, "a refused edit changes nothing");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

#[test]
fn plasma_mcp_tabbed_outline_generates_verifies_saves_reopens_and_posts_a_torch_per_stretch() {
    let dir = tmp_dir("tabs-post");
    let mut c = plasma_job(&dir);
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": auto_tabs() }));
    let generated = c.ok("generate", json!({ "name": "Plasma1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    assert!(generated.to_string().contains("4 tab(s)"), "{generated}");
    let verified = c.ok("verify", json!({}));
    assert_eq!(verified["ok"], json!(true), "{verified}");
    assert_eq!(verified["gate"]["problems"], json!([]));
    let file = dir.join("tabs.camproj");
    c.ok("save_project", json!({ "path": file }));
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(d.params(), c.params(), "the tabs round-trip the project file");
    assert_eq!(d.ok("get_job", json!({}))["operations"][0]["status"], json!("ok"), "the cached tabbed cut loads");
    let out = dir.join("tabs.nc");
    let posted = d.ok("post", json!({ "post": POST, "output": out }));
    assert!(posted["lines"].as_u64().is_some_and(|n| n > 0), "{posted}");
    let nc = std::fs::read_to_string(&out).expect("posted file");
    // The hole is lit once; the outline once per stretch between its 4 tabs.
    assert_eq!(nc.lines().filter(|line| *line == "M200").count(), 5, "{nc}");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

/// #4585 review: one tab leaves one stretch - one torch span for the
/// outline, which does not close on itself. The record marks it held, so
/// the plasma laws read a closed, tabbed cut and the post is not blocked.
#[test]
fn plasma_mcp_outline_held_by_one_tab_verifies_reopens_and_posts() {
    let dir = tmp_dir("tabs-one");
    let mut c = plasma_job(&dir);
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "width": 4.0, "auto": { "count": 1 } } } }));
    let generated = c.ok("generate", json!({ "name": "Plasma1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    assert!(generated.to_string().contains("1 tab(s)"), "{generated}");
    let verified = c.ok("verify", json!({}));
    assert_eq!(verified["ok"], json!(true), "{verified}");
    assert_eq!(verified["gate"]["problems"], json!([]));
    let file = dir.join("one-tab.camproj");
    c.ok("save_project", json!({ "path": file }));
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(d.ok("get_job", json!({}))["operations"][0]["status"], json!("ok"), "the cached one-stretch cut loads");
    let out = dir.join("one-tab.nc");
    d.ok("post", json!({ "post": POST, "output": out }));
    let nc = std::fs::read_to_string(&out).expect("posted file");
    // The hole is lit once; the outline once, for its one stretch.
    assert_eq!(nc.lines().filter(|line| *line == "M200").count(), 2, "{nc}");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

/// #5169: one automatic tab of the 40 mm plate's outline is suppressed
/// by the params patch, in one undo step. The cut keeps three tabs, the
/// project file keeps the suppression, and the post lights the outline
/// once per stretch. A suppression with no automatic tabs is refused when
/// the edit is made; one that names no tab is refused at generation.
#[test]
fn plasma_mcp_suppresses_one_automatic_tab_undoably_and_posts_the_rest() {
    let dir = tmp_dir("tabs-suppress");
    let mut c = plasma_job(&dir);
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": auto_tabs() }));
    let four = c.params();
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "suppress": [[0.0, -20.0]] } } }));
    assert_eq!(c.params()["tabs"]["suppress"], json!([[0.0, -20.0]]), "{}", c.params());
    c.ok("undo", json!({}));
    assert_eq!(c.params(), four, "one undo step clears the suppression");
    c.ok("redo", json!({}));
    let generated = c.ok("generate", json!({ "name": "Plasma1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    assert!(generated.to_string().contains("3 tab(s)"), "{generated}");
    let file = dir.join("suppress.camproj");
    c.ok("save_project", json!({ "path": file }));
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(d.params(), c.params(), "the suppression round-trips the project file");
    let out = dir.join("suppress.nc");
    d.ok("post", json!({ "post": POST, "output": out }));
    let nc = std::fs::read_to_string(&out).expect("posted file");
    // The hole is lit once; the outline once per stretch between its 3 tabs.
    assert_eq!(nc.lines().filter(|line| *line == "M200").count(), 4, "{nc}");
    // No automatic tabs to suppress: refused by name, nothing changes.
    let job = c.ok("get_job", json!({}));
    let manual = json!({ "tabs": { "count": 1, "width": 2.0, "at": [[0.0, 20.0]], "auto": null, "suppress": [[0.0, -20.0]] } });
    let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": manual }));
    assert!(why.contains("no contour asks for automatic tabs"), "{why}");
    assert_eq!(c.ok("get_job", json!({})), job, "a refused edit changes nothing");
    // A suppression far from every automatic tab: the cut is refused.
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "suppress": [[0.0, 0.0]] } } }));
    let generated = c.refused("generate", json!({ "name": "Plasma1" }));
    assert!(generated.contains("suppressed tab 1 at X0.000 Y0.000 names no automatic tab"), "{generated}");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

/// #5169: an empty list clears the suppressions (and the overrides) in one
/// undo step, although the project form leaves out an empty list; an
/// unknown key in the tabs stays refused by name.
#[test]
fn plasma_mcp_clears_the_suppressed_tabs_with_an_empty_list() {
    let dir = tmp_dir("tabs-suppress-clear");
    let mut c = plasma_job(&dir);
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": auto_tabs() }));
    let four = c.params();
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "suppress": [[0.0, -20.0]] } } }));
    let one = c.params();
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "suppress": [] } } }));
    assert_eq!(c.params(), four, "an empty list clears the suppression");
    c.ok("undo", json!({}));
    assert_eq!(c.params(), one, "one undo step brings the suppression back");
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "suppress": [], "overrides": [] } } }));
    assert_eq!(c.params(), four, "{}", c.params());
    let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "suppressed": [] } } }));
    assert!(why.contains("unknown field tabs.suppressed"), "{why}");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

/// #5319: the automatic tabs that `list_sheet_tabs` names.
fn autos(listed: &Value) -> Vec<Value> {
    listed["tabs"].as_array().expect("tab list").iter().filter(|t| t["auto"] == json!(true)).cloned().collect()
}

fn xy(tab: &Value) -> [f64; 2] {
    [tab["xy"][0].as_f64().expect("x"), tab["xy"][1].as_f64().expect("y")]
}

/// #5319: the viewport's tab pick over MCP. A point on the outline clear
/// of every tab places a manual tab; a point within half a tab gap of an
/// automatic tab's middle suppresses it (one undo step), a point just
/// past that reach does not; the cut then holds the tabs left, and a
/// point off every contour is refused by name and changes nothing.
#[test]
fn plasma_mcp_places_and_suppresses_tabs_by_a_point_and_refuses_by_name() {
    let dir = tmp_dir("tabs-pick");
    let mut c = plasma_job(&dir);
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": auto_tabs() }));
    let listed = c.ok("list_sheet_tabs", json!({ "name": "Plasma1" }));
    assert_eq!(autos(&listed).len(), 4, "{listed}");
    let half = listed["half_gap"].as_f64().expect("half gap");
    assert!(half > 1.0 && half < 2.0, "the tab width / 2 + the kerf / 2: {half}");
    // The outline's right edge (x = 20), clear of the mid-edge tab and the corners.
    let placed = c.ok("pick_sheet_tab", json!({ "name": "Plasma1", "at": [20.0, 10.0] }));
    assert_eq!(placed["action"], json!("placed"), "{placed}");
    assert_eq!(c.params()["tabs"]["at"], json!([[20.0, 10.0]]));
    assert_eq!(c.params()["tabs"]["count"], json!(1));
    // The automatic tabs may slide clear of the manual one: read them again.
    let listed = c.ok("list_sheet_tabs", json!({ "name": "Plasma1" }));
    assert_eq!(listed["tabs"].as_array().map(Vec::len), Some(5), "{listed}");
    let target = autos(&listed).into_iter().min_by(|a, b| xy(a)[1].total_cmp(&xy(b)[1])).expect("the bottom tab");
    let [x, y] = xy(&target);
    assert!(y < -20.0 && x.abs() < 5.0, "the bottom edge's tab: {target}");
    let before = c.params();
    // Within reach (0.9 of the half gap, out into the scrap): suppressed.
    let hit = c.ok("pick_sheet_tab", json!({ "name": "Plasma1", "at": [x, y - 0.9 * half] }));
    assert_eq!(hit["action"], json!("suppressed"), "{hit}");
    assert_eq!(c.params()["tabs"]["suppress"], json!([[x, y]]), "the tab's own gap middle is stated");
    c.ok("undo", json!({}));
    assert_eq!(c.params(), before, "one undo step brings the tab back");
    // Just past the reach (1.1 of the half gap): no suppression.
    let (_, past) = c.call("pick_sheet_tab", json!({ "name": "Plasma1", "at": [x, y - 1.1 * half] }));
    assert_ne!(past["action"], json!("suppressed"), "{past}");
    assert_eq!(c.params()["tabs"].get("suppress"), None, "past the reach states no suppression");
    if c.params() != before {
        c.ok("undo", json!({}));
    }
    assert_eq!(c.params(), before);
    let hit = c.ok("pick_sheet_tab", json!({ "name": "Plasma1", "at": [x, y] }));
    assert_eq!(hit["action"], json!("suppressed"), "{hit}");
    assert_eq!(hit["tabs"].as_array().map(Vec::len), Some(4), "{hit}");
    let generated = c.ok("generate", json!({ "name": "Plasma1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    assert!(generated.to_string().contains("4 tab(s)"), "three automatic tabs and the manual one: {generated}");
    assert_eq!(c.ok("verify", json!({}))["ok"], json!(true));
    let job = c.ok("get_job", json!({}));
    let why = c.refused("pick_sheet_tab", json!({ "name": "Plasma1", "at": [200.0, 200.0] }));
    assert!(why.contains("no tab is placed") && why.contains("nearest cut"), "{why}");
    assert_eq!(c.ok("get_job", json!({})), job, "a refused pick changes nothing");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}
