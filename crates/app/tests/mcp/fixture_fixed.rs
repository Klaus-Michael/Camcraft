//! `set_fixture_fixed`: a fixture is marked as standing still while a
//! rotary turns the work, over MCP, with the Fixtures page's command
//! (`SetFixtureFixed`). One undo step, the flag in `get_job` and
//! `get_fixture_findings`, the state it already has a no-op with no undo
//! step, refusals by name - and end to end: on a rotary setup a block
//! beside the work posts when it is fixed, and the same block not fixed
//! is swept about the centre line and refused, as before.
//! Provenance: our own MCP contract over `SetFixtureFixed`; the block and
//! the bar are boxes this test writes.
//!
//! Gate map: covers app::mcp::fixture_fixed_tools, app::mcp::job (get_job),
//! app::commands::fixture (SetFixtureFixed), app::posting (index swing).

use super::super::{tmp_dir, Client};
use serde_json::{json, Value};
use std::path::Path;

/// A box from `lo` to `hi` as ASCII STL, wound outward.
fn write_box(path: &Path, lo: [f64; 3], hi: [f64; 3]) {
    let v = |i: usize| -> [f64; 3] {
        [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut s = String::from("solid box\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for i in tri {
                let p = v(i);
                s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
            }
            s.push_str("  endloop\n endfacet\n");
        }
    }
    s.push_str("endsolid box\n");
    std::fs::write(path, s).expect("write stl");
}

/// The `fixed` flag `get_job` shows on a model row (`Null` when absent).
fn job_fixed(c: &mut Client, name: &str) -> Value {
    let job = c.ok("get_job", json!({}));
    job["models"]
        .as_array()
        .and_then(|ms| ms.iter().find(|m| m["name"] == json!(name)))
        .map(|m| m["fixed"].clone())
        .unwrap_or(Value::Null)
}

/// The `fixed` flag `get_fixture_findings` shows on a fixture.
fn findings_fixed(c: &mut Client, name: &str) -> Value {
    let f = c.ok("get_fixture_findings", json!({}));
    f["workholding"][0]["fixtures"]
        .as_array()
        .and_then(|fs| fs.iter().find(|x| x["name"] == json!(name)))
        .map(|x| x["fixed"].clone())
        .unwrap_or(Value::Null)
}

#[test]
fn a_fixture_is_marked_fixed_and_back_over_mcp_with_undo() {
    let dir = tmp_dir("fixture_fixed");
    write_box(&dir.join("block.stl"), [0.0; 3], [30.0, 20.0, 10.0]);
    write_box(&dir.join("loose.stl"), [50.0, 0.0, 0.0], [60.0, 10.0, 10.0]);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": dir.join("block.stl").display().to_string() }));
    c.ok("import_model", json!({ "path": dir.join("loose.stl").display().to_string() }));
    c.ok("add_fixture", json!({ "model": "block" }));
    assert_eq!(job_fixed(&mut c, "block"), json!(false), "a new fixture turns with the work");
    assert_eq!(job_fixed(&mut c, "loose"), Value::Null, "a model that is no fixture says nothing");

    let r = c.ok("set_fixture_fixed", json!({ "name": "block", "fixed": true }));
    assert_eq!(r, json!({ "fixture": "block", "fixed": true, "changed": true }));
    assert_eq!(job_fixed(&mut c, "block"), json!(true));
    assert_eq!(findings_fixed(&mut c, "block"), json!(true));

    // The state it already has: changed false, and no undo step.
    let same = c.ok("set_fixture_fixed", json!({ "name": "block", "fixed": true }));
    assert_eq!(same["changed"], json!(false), "{same}");

    // One undo takes back exactly the flag (the tag stays); redo sets it again.
    c.ok("undo", json!({}));
    assert_eq!(job_fixed(&mut c, "block"), json!(false), "one undo step");
    c.ok("redo", json!({}));
    assert_eq!(job_fixed(&mut c, "block"), json!(true));
    let back = c.ok("set_fixture_fixed", json!({ "name": "block", "fixed": false }));
    assert_eq!(back["changed"], json!(true), "{back}");
    assert_eq!(job_fixed(&mut c, "block"), json!(false));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn set_fixture_fixed_refuses_by_name_and_changes_nothing() {
    let dir = tmp_dir("fixture_fixed_refuse");
    write_box(&dir.join("block.stl"), [0.0; 3], [30.0, 20.0, 10.0]);
    write_box(&dir.join("loose.stl"), [50.0, 0.0, 0.0], [60.0, 10.0, 10.0]);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": dir.join("block.stl").display().to_string() }));
    c.ok("import_model", json!({ "path": dir.join("loose.stl").display().to_string() }));
    c.ok("add_fixture", json!({ "model": "block" }));
    let m = c.refused("set_fixture_fixed", json!({ "name": "Nope", "fixed": true }));
    assert!(m.contains("Nope"), "{m}");
    let m = c.refused("set_fixture_fixed", json!({ "name": "loose", "fixed": true }));
    assert!(m.contains("'loose' is not a fixture"), "{m}");
    let m = c.refused("set_fixture_fixed", json!({ "name": "Machine/Table", "fixed": true }));
    assert!(m.contains("machine table"), "{m}");
    let m = c.refused("set_fixture_fixed", json!({ "name": "block", "fixed": "yes" }));
    assert!(m.contains("\"fixed\" must be true or false"), "{m}");
    let m = c.refused("set_fixture_fixed", json!({ "name": "block" }));
    assert!(m.contains("\"fixed\" is required"), "{m}");
    assert_eq!(job_fixed(&mut c, "block"), json!(false), "nothing changed");
    // The last undo step is still the tag, not a flag change.
    c.ok("undo", json!({}));
    assert_eq!(job_fixed(&mut c, "block"), Value::Null, "the undo took back the tag");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rotary setup (the microARC), a 3/4 in bar on its A line, a flat
/// cut at A90, and a 400 mm block standing on the table behind the bar.
fn rotary_job(dir: &Path) -> Client {
    const IN: f64 = 25.4;
    let r = 0.375 * IN;
    let stick = 1.5 * IN;
    write_box(&dir.join("block.stl"), [-150.0, -30.0, 200.0], [-110.0, 30.0, 250.0]);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX + microARC 4" }));
    c.ok("set_stock", json!({ "box": { "dx": stick, "dy": 2.0 * r, "dz": 2.0 * r }, "origin": [-stick / 2.0, 0.0, -r] }));
    c.ok("add_setup", json!({ "name": "Setup1" }));
    c.ok("set_setup_wcs_from_pivot", json!({ "setup": "Setup1", "wcs_from_pivot": [0.0, 0.0, 0.0] }));
    c.ok("add_tool", json!({ "name": "T1", "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Flat", "source": "stock" }));
    c.ok("edit_operation", json!({ "name": "Flat", "params": { "tilt": { "a_deg": 90.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] } } }));
    c.ok("import_model", json!({ "path": dir.join("block.stl").display().to_string() }));
    c.ok("add_fixture", json!({ "model": "block" }));
    c.ok("generate", json!({}));
    c
}

#[test]
fn a_fixed_block_beside_a_rotary_posts_and_the_same_block_not_fixed_is_refused() {
    let dir = tmp_dir("fixture_fixed_swing");
    let mut c = rotary_job(&dir);
    let nc = dir.join("out.nc");
    let post = |c: &mut Client| c.call("post", json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" }));

    // As today: not fixed, the block turns with the work, its corners sweep
    // 283 mm about the centre line and the post is refused by name.
    let (err, why) = post(&mut c);
    assert!(err && why.to_string().contains("index turns the work"), "{why}");
    assert!(!nc.exists(), "a refused post writes nothing");

    // Fixed: the block stands where it is, clear of the swinging bar.
    c.ok("set_fixture_fixed", json!({ "name": "block", "fixed": true }));
    let (err, body) = post(&mut c);
    assert!(!err, "the fixed block must post: {body}");
    let g = std::fs::read_to_string(&nc).expect("nc");
    assert!(g.contains("A90"), "the flat is cut at A90:\n{g}");

    // One undo puts the block back in the sweep: refused again.
    c.ok("undo", json!({}));
    let (err, why) = post(&mut c);
    assert!(err && why.to_string().contains("index turns the work"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}
