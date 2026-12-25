//! Rotary Guided over MCP (#6462): `list_operation_types` lists the
//! kind, `add_operation` creates it as `rotary_guided`, `edit_operation`
//! edits its numbers (the axial window included) through the generic
//! params door and refuses an inverted window by its key, `set_operation_geometry` takes the guide's edge chains
//! and refuses a face by name, and `generate` and `post` run with no
//! special case - the twisted bar on the microARC's A, through the
//! PathPilot post.
//!
//! Gate map: covers app::mcp (list, add, edit, pick, kind_door, generate,
//! post), app::project (the rotary_guided DTO and its tangential lead
//! key, #6762), app::operation.

use serde_json::{Value, json};

use super::common::twisted_bar::{self, hand_change};
use super::{Client, tmp_dir};

// set_fixture_fixed: a rotary job whose block stands still beside the work.
#[path = "fixture_fixed.rs"]
mod fixture_fixed;

/// The twisted bar (laid on X) as ASCII STL.
fn write_bar_stl(path: &std::path::Path) {
    let mut s = String::from("solid bar\n");
    for t in twisted_bar::bar(0, hand_change) {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid bar\n");
    std::fs::write(path, s).expect("write stl");
}

/// Whether a listed point stands on corner 0's helix.
fn on_corner(p: &Value) -> bool {
    let q: Vec<f64> = p.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let [x, y, z] = q[..] else { return false };
    let d = (z.atan2(y) - hand_change(x)).rem_euclid(std::f64::consts::TAU);
    d.min(std::f64::consts::TAU - d) < 1e-3 && (y.hypot(z) - twisted_bar::CORNER_R).abs() < 1e-3
}

#[test]
fn rotary_guided_lists_creates_edits_picks_generates_and_posts() {
    let dir = tmp_dir("rotary-guided");
    let stl = dir.join("bar.stl");
    write_bar_stl(&stl);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX + microARC 4" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("fit_stock", json!({ "margin": 0.0 }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    let kinds = c.ok("list_operation_types", json!({})).to_string();
    assert!(kinds.contains("Rotary Guided"), "the kind lists: {kinds}");
    let add = c.ok("add_operation", json!({ "kind": "rotary_guided", "tool": "BN-0600", "name": "G1", "source": "bar" }));
    assert_eq!(add["operation"], json!("G1"));
    let edit = c.ok("edit_operation", json!({ "name": "G1", "params": {
        "stepover": 2.0, "tolerance": 0.1, "axial_window": [-10.0, 10.0],
    } }));
    let text = edit["params"].to_string();
    for want in ["\"stepover\":2.0", "\"axial_window\":[-10.0,10.0]"] {
        assert!(text.contains(want), "the answer shows {want}: {text}");
    }
    // An inverted window is refused by its key, not only by the kind.
    let why = c.refused("edit_operation", json!({ "name": "G1", "params": { "axial_window": [10.0, -10.0] } }));
    assert!(why.contains("axial_window") && why.contains("From must come before To"), "{why}");
    // The guide: corner 0's chains, picked as edges.
    let f = c.ok("list_features", json!({ "model": "bar", "kinds": ["chains", "faces"], "limit": 500 }));
    let picks: Vec<Value> = f["chains"]
        .as_array()
        .expect("chains")
        .iter()
        .filter(|ch| on_corner(&ch["start"]) && on_corner(&ch["end"]))
        .map(|ch| json!({ "model": "bar", "id": ch["id"] }))
        .collect();
    assert!(!picks.is_empty(), "corner 0 lists as chains: {f}");
    let face = f["faces"][0]["id"].clone();
    let why = c.refused("set_operation_geometry", json!({ "operation": "G1", "picks": [{ "model": "bar", "id": face }] }));
    assert!(why.contains("is not an edge chain") && why.contains("Rotary Guided"), "{why}");
    c.ok("set_operation_geometry", json!({ "operation": "G1", "picks": picks }));
    c.ok("generate", json!({ "name": "G1" }));
    // #5455: the bar is centred on the A line, so the WCS origin is on it.
    c.ok("add_setup", json!({ "name": "Setup1" }));
    c.ok("set_setup_wcs_from_pivot", json!({ "setup": "Setup1", "wcs_from_pivot": [0.0, 0.0, 0.0] }));
    let nc = dir.join("job.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" }));
    let program = std::fs::read_to_string(&nc).expect("the posted program");
    assert!(program.contains("ROTARY GUIDED"), "the section names the kind");
    assert!(program.lines().any(|l| l.starts_with("G93 G1") && l.contains(" A")), "the passes turn A in inverse time");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #3218 / #3339: Rotary Guided has no `picks` field, but an empty `picks`
/// object and the legacy start-point clear stay the no-ops that they are on
/// main; an unknown key inside `picks` is still named.
#[test]
fn rotary_guided_takes_an_empty_picks_patch_and_the_legacy_clear() {
    let dir = tmp_dir("rotary-guided-picks");
    let stl = dir.join("bar.stl");
    write_bar_stl(&stl);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX + microARC 4" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("fit_stock", json!({ "margin": 0.0 }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    c.ok("add_operation", json!({ "kind": "rotary_guided", "tool": "BN-0600", "name": "G1", "source": "bar" }));
    c.ok("edit_operation", json!({ "name": "G1", "params": { "picks": {} } }));
    c.ok("edit_operation", json!({ "name": "G1", "params": { "approach": { "start_point": null } } }));
    let why = c.refused("edit_operation", json!({ "name": "G1", "params": { "picks": { "zzz": [] } } }));
    assert!(why.contains("unknown field picks.zzz"), "{why}");
    let _ = std::fs::remove_dir_all(dir);
}

/// #6762 part 2: the tangential lead over MCP - `add_operation` takes it
/// in its params patch as the file key, `edit_operation` refuses a radius
/// not above 0 by name, and `null` turns it off (the key leaves the op).
#[test]
fn rotary_guided_takes_the_tangential_lead_and_null_turns_it_off() {
    let dir = tmp_dir("rotary-guided-lead");
    let stl = dir.join("bar.stl");
    write_bar_stl(&stl);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX + microARC 4" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("fit_stock", json!({ "margin": 0.0 }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    let lead = json!({ "tangential": { "radius": 1.5 } });
    c.ok("add_operation", json!({ "kind": "rotary_guided", "tool": "BN-0600", "name": "G1", "source": "bar", "params": { "pass_lead": lead } }));
    let text = c.ok("edit_operation", json!({ "name": "G1", "params": { "stepover": 2.0 } }))["params"].to_string();
    assert!(text.contains("\"pass_lead\":{\"tangential\":{\"radius\":1.5}}"), "the lead rides the op: {text}");
    let why = c.refused("edit_operation", json!({ "name": "G1", "params": { "pass_lead": { "tangential": { "radius": 0.0 } } } }));
    assert!(why.contains("tangential lead radius"), "{why}");
    let text = c.ok("edit_operation", json!({ "name": "G1", "params": { "pass_lead": null } }))["params"].to_string();
    assert!(!text.contains("pass_lead"), "null turns the lead off: {text}");
    let _ = std::fs::remove_dir_all(dir);
}

/// #7471: Rotary Guided lists `stepdown` and `max_passes`, takes them in
/// the add patch and the edit patch, refuses a stepdown that is not above
/// 0, a cap below 1 and a cap with no stepdown by name before anything
/// lands (the generate arm's ladder is pinned in `rotary_guided_stepdown`).
#[test]
fn rotary_guided_takes_the_radial_stepdown_and_refuses_no_depth() {
    let dir = tmp_dir("rotary-guided-stepdown");
    let stl = dir.join("bar.stl");
    write_bar_stl(&stl);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX + microARC 4" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("fit_stock", json!({ "margin": 0.0 }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    let one = c.ok("list_operation_types", json!({ "kind": "rotary_guided" })).to_string();
    assert!(one.contains("stepdown") && one.contains("max_passes"), "rotary_guided lists the ladder: {one}");
    let add = c.ok("add_operation", json!({ "kind": "rotary_guided", "tool": "BN-0600", "name": "SD", "source": "bar",
        "params": { "stepdown": 1.5, "max_passes": 4 } }));
    assert_eq!(add["operation"], json!("SD"), "{add}");
    let edit = c.ok("edit_operation", json!({ "name": "SD", "params": { "stepdown": 0.75 } }));
    let params = edit["params"].to_string();
    assert!(params.contains("\"stepdown\":0.75") && params.contains("\"max_passes\":4"), "{edit}");
    for (patch, why) in [
        (json!({ "stepdown": -0.5 }), "stepdown must be greater than 0"),
        (json!({ "stepdown": 0.0 }), "stepdown must be greater than 0"),
        (json!({ "max_passes": 0 }), "max_passes must be 1 or more"),
    ] {
        let edit = c.refused("edit_operation", json!({ "name": "SD", "params": patch }));
        assert!(edit.contains(why), "edit: {edit}");
        let add = c.refused("add_operation", json!({ "kind": "rotary_guided", "tool": "BN-0600", "source": "bar", "params": patch }));
        assert!(add.contains(why), "add: {add}");
    }
    // A cap with no stepdown caps nothing: refused, never kept silent.
    let add = c.refused("add_operation", json!({ "kind": "rotary_guided", "tool": "BN-0600", "source": "bar",
        "params": { "max_passes": 3 } }));
    assert!(add.contains("max_passes caps the stepdown's levels"), "add: {add}");
    let _ = std::fs::remove_dir_all(dir);
}
