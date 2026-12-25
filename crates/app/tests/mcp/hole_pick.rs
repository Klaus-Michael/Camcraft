//! #6098: `add_picked_hole` / `remove_picked_hole` - one hole in or out
//! of a Drill or Thread hole list by a point on its round wall or round
//! edge, on the public STEP part `testdata/models/Milling-test.step`. The
//! picked hole is the recognised hole exactly (centre, axis, diameter from
//! recognition, never from the point); a point on no hole is refused by
//! name; each pick is one undo step; and a committed example project
//! generates and posts the same program after a pick and its undo.
//!
//! Gate map: covers app::mcp::hole_pick_tools, app::operation::hole_pick.

use super::{tmp_dir, Client};
use serde_json::{json, Value};

const STEP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/models/Milling-test.step");
/// #6098: a public STEP part with two round Z-axis holes.
const FIG8: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/models/fig8.step");
/// The committed hole-work example plate: seven round holes.
const PLATE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/catalog/2d/hole-work/model/hole-work.obj");

fn milling_test(kind: &str, detect: bool) -> (Client, String) {
    part(STEP, kind, detect)
}

fn part(path: &str, kind: &str, detect: bool) -> (Client, String) {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let model = c.ok("import_model", json!({ "path": path }))["model"].as_str().expect("the model's name").to_owned();
    let tool = if kind == "thread" { "TMS-0600-P050-150" } else { "DR-0400" };
    c.ok("add_tool", json!({ "catalog": tool }));
    c.ok("add_operation", json!({ "kind": kind, "tool": tool, "source": model, "name": "H1" }));
    if detect {
        c.ok("detect_holes", json!({ "name": "H1" }));
    }
    (c, model)
}

fn holes(c: &mut Client, key: &str) -> Vec<Value> {
    let job = c.ok("get_job", json!({}));
    let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "H1")).cloned().expect("H1");
    op["params"][key]["holes"].as_array().cloned().unwrap_or_default()
}

fn num(v: &Value, k: &str) -> f64 {
    v[k].as_f64().expect("a number")
}

/// A point on the hole's wall, half way down, on its +X side.
fn wall_point(h: &Value) -> Value {
    let (x, y) = (h["xy"][0].as_f64().expect("x"), h["xy"][1].as_f64().expect("y"));
    json!([x + num(h, "radius"), y, 0.5 * (num(h, "entry_z") + num(h, "floor_z"))])
}

/// A point on the hole's round edge at its mouth, on its -Y side.
fn rim_point(h: &Value) -> Value {
    let (x, y) = (h["xy"][0].as_f64().expect("x"), h["xy"][1].as_f64().expect("y"));
    json!([x, y - num(h, "radius"), num(h, "entry_z")])
}

fn sorted(mut v: Vec<Value>) -> Vec<String> {
    let mut s: Vec<String> = v.drain(..).map(|h| h.to_string()).collect();
    s.sort();
    s
}

#[test]
fn a_detected_list_drops_one_picked_hole_and_takes_it_back_in_one_undo_step_each() {
    let (mut c, model) = milling_test("drill", true);
    let all = holes(&mut c, "drill");
    assert!(!all.is_empty(), "Milling-test.step has holes to pick");
    let first = all[0].clone();

    let out = c.ok("remove_picked_hole", json!({ "name": "H1", "at": wall_point(&first), "model": model }));
    assert_eq!(out["added"], json!(false), "{out}");
    assert_eq!(out["hole"]["number"], json!(1), "{out}");
    assert_eq!(out["holes"], json!(all.len() - 1), "{out}");
    assert_eq!(holes(&mut c, "drill"), all[1..].to_vec(), "only the picked hole left the list");

    let why = c.refused("remove_picked_hole", json!({ "name": "H1", "at": wall_point(&first) }));
    assert!(why.contains("no hole of the list"), "{why}");

    let back = c.ok("add_picked_hole", json!({ "name": "H1", "at": rim_point(&first), "model": model }));
    assert_eq!(back["added"], json!(true), "{back}");
    assert_eq!(back["hole"]["axis"], json!([0.0, 0.0, 1.0]), "{back}");
    assert_eq!(sorted(holes(&mut c, "drill")), sorted(all.clone()), "the picked hole is the detected hole exactly");

    let twice = c.refused("add_picked_hole", json!({ "name": "H1", "at": wall_point(&first) }));
    assert!(twice.contains("already in the list"), "{twice}");

    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    assert_eq!(holes(&mut c, "drill"), all, "two undos restore the detected list");
}

#[test]
fn an_empty_drill_and_thread_list_takes_one_and_several_picked_holes() {
    for (path, kind, key) in [
        (STEP, "drill", "drill"),
        (STEP, "thread", "thread"),
        (PLATE, "drill", "drill"),
        (PLATE, "thread", "thread"),
        (FIG8, "drill", "drill"),
        (FIG8, "thread", "thread"),
    ] {
        let (mut d, _) = part(path, "drill", true);
        let all = holes(&mut d, "drill");
        assert!(path == STEP || all.len() > 1, "{path}: the part has several holes");
        let (mut c, model) = part(path, kind, false);
        assert!(holes(&mut c, key).is_empty(), "{kind}: no hole before a pick");
        for (i, h) in all.iter().enumerate() {
            let out = c.ok("add_picked_hole", json!({ "name": "H1", "at": wall_point(h), "model": model }));
            assert_eq!(out["hole"]["number"], json!(i + 1), "{kind}: {out}");
            assert_eq!(out["hole"]["diameter"].as_f64(), Some(2.0 * num(h, "radius")), "{kind}: the diameter is the recognised one");
        }
        assert_eq!(holes(&mut c, key), all, "{kind}: the picked list is the detected list");
    }
}

#[test]
fn a_pick_on_no_hole_or_on_another_model_is_refused_by_name_and_changes_nothing() {
    let (mut c, model) = milling_test("drill", true);
    let all = holes(&mut c, "drill");
    let h = &all[0];
    let centre = json!([h["xy"][0], h["xy"][1], num(h, "floor_z")]);
    let why = c.refused("add_picked_hole", json!({ "name": "H1", "at": centre, "model": model }));
    assert!(why.contains("on no round Z-axis hole"), "{why}");
    let far = json!([1.0e4, 1.0e4, 0.0]);
    let why = c.refused("add_picked_hole", json!({ "name": "H1", "at": far }));
    assert!(why.contains("on no round Z-axis hole"), "{why}");
    let why = c.refused("add_picked_hole", json!({ "name": "H1", "at": wall_point(h), "model": "no such model" }));
    assert!(why.contains("not the source"), "{why}");
    let why = c.refused("add_picked_hole", json!({ "name": "H1", "at": [0.0, f64::MAX, 0.0] }));
    assert!(why.contains("no round") || why.contains("finite"), "{why}");
    assert_eq!(holes(&mut c, "drill"), all, "a refusal changes nothing");
}

/// A committed example (`examples/catalog/2d/hole-work`) loads with its
/// hole lists as saved, and a removed picked hole plus its undo posts the
/// very program it posted before.
#[test]
fn the_hole_work_example_posts_the_same_program_after_a_pick_and_its_undo() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/catalog/2d/hole-work/hole-work.camproj");
    let dir = tmp_dir("hole-pick-example");
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("open_project", json!({ "path": path, "read_only": true }));
    let post = |c: &mut Client, tag: &str| -> String {
        c.ok("generate", json!({}));
        let nc = dir.join(format!("{tag}.nc"));
        c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        std::fs::read_to_string(&nc).expect("the program is written")
    };
    let before = post(&mut c, "before");
    let before_job = c.ok("get_job", json!({}));
    let params = |job: &Value| -> Vec<Value> { job["operations"].as_array().map(|o| o.iter().map(|o| o["params"].clone()).collect()).unwrap_or_default() };
    let op = before_job["operations"].as_array().and_then(|o| o.iter().find(|o| o["params"]["drill"]["holes"].as_array().is_some_and(|h| h.len() > 1))).cloned().expect("a Drill with several holes");
    let name = op["name"].as_str().expect("a name").to_owned();
    let h = op["params"]["drill"]["holes"][0].clone();
    let out = c.ok("remove_picked_hole", json!({ "name": name, "at": wall_point(&h) }));
    assert_eq!(out["added"], json!(false), "{out}");
    c.ok("undo", json!({}));
    assert_eq!(params(&c.ok("get_job", json!({}))), params(&before_job), "the undo restores the saved parameters");
    assert_eq!(post(&mut c, "after"), before, "the same program after a pick and its undo");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_remove_on_an_unlisted_hole_and_a_pick_on_a_non_hole_kind_are_refused_by_name() {
    let (mut d, _) = milling_test("drill", true);
    let h = holes(&mut d, "drill")[0].clone();
    let (mut c, model) = milling_test("drill", false);
    let why = c.refused("remove_picked_hole", json!({ "name": "H1", "at": wall_point(&h), "model": model }));
    assert!(why.contains("on no hole of the list") && why.contains("nothing to remove"), "{why}");
    assert!(holes(&mut c, "drill").is_empty(), "nothing changed");

    c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    c.ok("add_operation", json!({ "kind": "pocket", "tool": "EM-1000-4FL", "source": model, "name": "P1" }));
    let why = c.refused("add_picked_hole", json!({ "name": "P1", "at": wall_point(&h) }));
    assert!(why.contains("only Drill, Bore and Thread keep a hole list"), "{why}");
}

/// A recognised hole whose listed twin no longer holds the click (its
/// heights were edited) is still found in the list by centre and radius:
/// refused as already listed, never listed twice.
#[test]
fn a_recognised_hole_already_listed_under_other_heights_is_not_added_twice() {
    let (mut c, model) = part(PLATE, "drill", true);
    let mut all = holes(&mut c, "drill");
    let first = all[0].clone();
    all[0]["entry_z"] = json!(100.0);
    all[0]["floor_z"] = json!(99.0);
    c.ok("edit_operation", json!({ "name": "H1", "params": { "holes": all } }));
    let why = c.refused("add_picked_hole", json!({ "name": "H1", "at": wall_point(&first), "model": model }));
    assert!(why.contains("already in the list as number 1"), "{why}");
    assert_eq!(holes(&mut c, "drill"), all, "nothing changed");
}

/// An external Thread lists bosses: a pick on a boss's round wall adds that
/// recognised boss (its diameter from recognition), and a second pick takes
/// it out.
#[test]
fn an_external_thread_picks_a_boss_in_and_out() {
    let dir = tmp_dir("hole-pick-boss");
    let stl = dir.join("boss.stl");
    // A 20 mm base disc 5 tall with an 8 mm boss up to Z15.
    let m = super::common::bore::revolve(&[(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (4.0, 5.0), (4.0, 15.0), (0.0, 15.0)]);
    let mut s = String::from("solid boss\n");
    for t in m.facets.iter() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid boss\n");
    std::fs::write(&stl, s).expect("write stl");
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let model = c.ok("import_model", json!({ "path": stl.display().to_string() }))["model"].as_str().expect("model").to_owned();
    c.ok("add_tool", json!({ "catalog": "TMS-0600-P050-150" }));
    c.ok("add_operation", json!({ "kind": "thread", "tool": "TMS-0600-P050-150", "source": model, "name": "H1", "params": { "external": true } }));
    let out = c.ok("add_picked_hole", json!({ "name": "H1", "at": [4.0, 0.0, 10.0], "model": model }));
    assert_eq!(out["added"], json!(true), "{out}");
    let d = out["hole"]["diameter"].as_f64().expect("diameter");
    assert!((d - 8.0).abs() < 0.2, "the boss's recognised diameter: {out}");
    let out = c.ok("remove_picked_hole", json!({ "name": "H1", "at": [0.0, -4.0, 15.0] }));
    assert_eq!(out["added"], json!(false), "{out}");
    assert!(holes(&mut c, "thread").is_empty(), "the boss came out");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The cut order's start and exit points keep their holes: a pick that
/// would take a point's hole out (also the last hole) is refused by name
/// and changes nothing; another hole still comes out.
#[test]
fn a_hole_under_the_start_or_exit_point_is_not_removed_by_a_pick() {
    let (mut c, model) = part(PLATE, "drill", true);
    let all = holes(&mut c, "drill");
    let xy = |h: &Value| json!([h["xy"][0], h["xy"][1]]);
    c.ok("edit_operation", json!({ "name": "H1", "params": { "picks": { "start": [xy(&all[1])], "exit": [xy(&all[2])] } } }));
    for (i, word) in [(1, "start point"), (2, "exit point")] {
        let why = c.refused("remove_picked_hole", json!({ "name": "H1", "at": wall_point(&all[i]), "model": model }));
        assert!(why.contains(&format!("hole {} is the", i + 1)) && why.contains(word), "{why}");
    }
    assert_eq!(holes(&mut c, "drill"), all, "a refusal changes nothing");
    let out = c.ok("remove_picked_hole", json!({ "name": "H1", "at": wall_point(&all[0]) }));
    assert_eq!(out["added"], json!(false), "{out}");

    let (mut one, model) = milling_test("drill", true);
    let h = holes(&mut one, "drill")[0].clone();
    one.ok("edit_operation", json!({ "name": "H1", "params": { "picks": { "start": [xy(&h)] } } }));
    let why = one.refused("remove_picked_hole", json!({ "name": "H1", "at": wall_point(&h), "model": model }));
    assert!(why.contains("hole 1 is the first hole"), "the last hole under the start point: {why}");
    assert_eq!(holes(&mut one, "drill"), vec![h], "it stays listed");
}

#[test]
fn picking_a_model_hole_on_a_stock_source_switches_source_and_undoes() {
    let (mut c, model) = milling_test("drill", true);
    let h = holes(&mut c, "drill")[0].clone();
    c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 100.0, "dz": 20.0 } }));
    c.ok("add_operation", json!({ "name": "HStock", "tool": "DR-0400", "kind": "drill" }));
    let op_src = |c: &mut Client| {
        c.ok("get_job", json!({}))["operations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["name"] == "HStock")
            .unwrap()["source"]
            .clone()
    };
    assert_eq!(op_src(&mut c), json!("stock"));

    let out = c.ok("add_picked_hole", json!({ "name": "HStock", "at": wall_point(&h), "model": model }));
    assert_eq!(out["added"], json!(true), "{out}");
    assert_eq!(out["holes"], json!(1), "{out}");
    assert_eq!(out["source"], json!(model), "{out}");
    assert_eq!(op_src(&mut c), json!({ "model": model }));

    c.ok("undo", json!({}));
    assert_eq!(op_src(&mut c), json!("stock"), "undo restores Stock source");
    let after_undo = c.ok("get_job", json!({}))["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "HStock")
        .unwrap()["params"]["drill"]["holes"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(after_undo, 0, "undo empties the hole list");
}

/// #7652 audit: a pick on a hole of a fixture never makes the fixture the
/// source of a Stock operation; it is refused as a fixture source is.
#[test]
fn a_pick_on_a_fixture_hole_on_a_stock_source_is_refused_and_keeps_stock() {
    let (mut c, model) = part(FIG8, "drill", true);
    let h = holes(&mut c, "drill")[0].clone();
    c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 100.0, "dz": 20.0 } }));
    c.ok("add_operation", json!({ "name": "HStock", "tool": "DR-0400", "kind": "drill" }));
    c.ok("add_fixture", json!({ "model": model }));
    let why = c.refused("add_picked_hole", json!({ "name": "HStock", "at": wall_point(&h), "model": model }));
    assert!(why.contains("is not the source of this operation"), "a fixture's hole is refused: {why}");
    let job = c.ok("get_job", json!({}));
    let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "HStock")).cloned().expect("HStock");
    assert_eq!(op["source"], json!("stock"), "the source stays Stock");
    assert_eq!(op["params"]["drill"]["holes"].as_array().map_or(0, Vec::len), 0, "no hole is added");
}

/// #8412: The two far holes of the interface plate sit outside its blank
/// after a quarter turn if the old list is used. Keep the chosen subset.
#[test]
fn picked_holes_follow_a_turn_in_the_same_undo_step() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/models/plate/interface_plate_y.step");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": path, "name": "plate" }));
    c.ok("add_setup", json!({}));
    c.ok("load_machine", json!({ "builtin": "Fehlmann Picomax 55 (iTNC 530)" }));
    c.ok("fit_stock", json!({ "margin": 2 }));
    c.ok("add_tool", json!({ "catalog": "DR-0800" }));
    c.ok("add_operation", json!({ "kind": "Drill", "tool": "DR-0800", "source": "plate", "name": "H1" }));
    for x in [6.0, 38.0] {
        c.ok("add_picked_hole", json!({ "name": "H1", "at": [x + 4.0, 151.0, 7.5] }));
    }
    let before = holes(&mut c, "drill");
    assert_eq!(before.len(), 2);
    c.ok("turn_part", json!({ "deg": [0, 0, 90], "pivot": "part_centre" }));
    let turned = holes(&mut c, "drill");
    assert_eq!(turned.len(), 2);
    // Plate centre (22, 89.5). (6, 151) -> (-39.5, 73.5).
    for (h, y) in turned.iter().zip([73.5, 105.5]) {
        assert!((h["xy"][0].as_f64().unwrap() + 39.5).abs() < 1e-5, "drill after turn: {h}");
        assert!((h["xy"][1].as_f64().unwrap() - y).abs() < 1e-5, "drill after turn: {h}");
    }
    c.ok("undo", json!({}));
    assert_eq!(holes(&mut c, "drill"), before);
    c.ok("redo", json!({}));
    assert_eq!(holes(&mut c, "drill"), turned);
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let nc = dir.path().join("turned.h");
    c.ok("generate", json!({}));
    c.ok("post", json!({ "output": nc, "post": "Heidenhain Klartext" }));
    let program = std::fs::read_to_string(nc).unwrap();
    for point in ["L X-39.5 Y+73.5", "L X-39.5 Y+105.5"] {
        assert!(program.contains(point), "missing {point}: {program}");
    }
    assert!(!program.contains("Y+151"), "stale place: {program}");
}
