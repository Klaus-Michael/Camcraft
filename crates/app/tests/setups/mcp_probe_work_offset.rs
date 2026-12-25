//! #6645: `set_setup_probe_work_offset` over MCP - enables/disables the
//! setup's leading Probe work-offset op, generates and posts clean G10 L2/L20,
//! stays synced across `set_work_offset`, leaves user-made probes alone,
//! and refuses bad inputs by name.
//!
//! Provenance: our own MCP setup tests over `setup_probe_tools`.

use super::{tmp_dir, Client};
use camcraft_app::posting::builtin_post_text;
use serde_json::json;

#[test]
fn set_setup_probe_work_offset_mcp_roundtrip_post_and_sync() {
    let dir = tmp_dir("probe-wcs");
    let mut c = Client::new();
    let names: Vec<String> = c.request("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .map(|t| t.iter().filter_map(|t| t["name"].as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    assert!(names.iter().any(|n| n == "set_setup_probe_work_offset"), "{names:?}");

    c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 60.0, "dz": 13.0 } }));
    c.ok("add_tool", json!({ "catalog": "PRB-0400" }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_setup", json!({}));
    c.ok("set_work_offset", json!({ "index": 3 }));
    c.ok(
        "add_operation",
        json!({
            "kind": "Face",
            "tool": "EM-0400-2FL",
            "params": {
                "clearance_z": { "reference": "top_of_stock", "offset": 25.0 },
                "cut_z": { "reference": "top_of_stock", "offset": -0.5 }
            }
        }),
    );

    let on = c.ok("set_setup_probe_work_offset", json!({ "enabled": true }));
    assert_eq!(on["setup"], json!("Setup1"));
    assert_eq!(on["enabled"], json!(true));

    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["key"], json!("ProbeWCS1"), "{job}");
    assert_eq!(job["operations"][0]["params"]["probe"]["target"], json!([0.0, 0.0, 13.0]));
    assert_eq!(job["operations"][0]["params"]["probe"]["set_wcs"], json!(2));
    assert_eq!(job["operations"][1]["key"], json!("Face1"));

    let gen1 = c.ok("generate", json!({}));
    assert_eq!(gen1["generated"].as_array().map(Vec::len), Some(2), "{gen1}");

    let fanuc = builtin_post_text("Fanuc").expect("fanuc");
    let prev1 = c.ok("preview_post", json!({ "source": fanuc }));
    assert_eq!(prev1["ok"], json!(true), "{prev1}");
    let prog1 = prev1["program"].as_str().expect("program");
    assert!(prog1.contains("G56") && prog1.contains("G10 L2 P3"), "{prog1}");

    // Change setup offset to G57 (index 4): ProbeWCS1 updates and regenerates.
    c.ok("set_work_offset", json!({ "index": 4 }));
    let gen2 = c.ok("generate", json!({}));
    assert_eq!(gen2["generated"][0]["key"], json!("ProbeWCS1"), "{gen2}");
    assert_eq!(gen2["generated"][0]["status"], json!("ok"), "{gen2}");

    let nc_fanuc = dir.join("g57_fanuc.nc");
    c.ok("post", json!({ "output": nc_fanuc.display().to_string(), "post": "Fanuc" }));
    let posted_f = std::fs::read_to_string(&nc_fanuc).expect("fanuc nc");
    assert!(posted_f.contains("G57") && posted_f.contains("G10 L2 P4"), "{posted_f}");
    assert!(!posted_f.contains("G10 L2 P3"), "{posted_f}");

    let nc_lc = dir.join("g57_lc.nc");
    c.ok("post", json!({ "output": nc_lc.display().to_string(), "post": "LinuxCNC" }));
    let posted_lc = std::fs::read_to_string(&nc_lc).expect("linuxcnc nc");
    assert!(posted_lc.contains("G57") && posted_lc.contains("G10 L20 P4"), "{posted_lc}");

    // Undo regenerates -> undo set_work_offset restores G56; disable + undo restores probe op.
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["params"]["probe"]["set_wcs"], json!(2), "{job}");

    let off = c.ok("set_setup_probe_work_offset", json!({ "enabled": false }));
    assert_eq!(off["enabled"], json!(false));
    assert_eq!(c.ok("get_job", json!({}))["operations"].as_array().map(Vec::len), Some(1));
    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["operations"][0]["key"], json!("ProbeWCS1"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn set_setup_probe_work_offset_mcp_refusals_and_user_probe() {
    let mut c = Client::new();

    // M6: missing or non-boolean `enabled`, unknown arg, unknown setup, no setup.
    let err = c.refused("set_setup_probe_work_offset", json!({}));
    assert!(err.contains("\"enabled\" is required"), "{err}");
    let err = c.refused("set_setup_probe_work_offset", json!({ "enabled": "yes" }));
    assert!(err.contains("\"enabled\" is required"), "{err}");
    let err = c.refused("set_setup_probe_work_offset", json!({ "enabled": true, "bogus": 1 }));
    assert!(err.contains("unknown argument"), "{err}");
    let err = c.refused("set_setup_probe_work_offset", json!({ "setup": "Nope", "enabled": true }));
    assert!(err.contains("no setup named 'Nope'"), "{err}");
    let err = c.refused("set_setup_probe_work_offset", json!({ "enabled": true }));
    assert!(err.contains("no setup in document"), "{err}");

    c.ok("add_setup", json!({}));
    let err = c.refused("set_setup_probe_work_offset", json!({ "enabled": true }));
    assert!(err.contains("no probe tool in library"), "{err}");

    c.ok("add_tool", json!({ "catalog": "PRB-0400" }));
    let err = c.refused("set_setup_probe_work_offset", json!({ "enabled": true }));
    assert!(err.contains("no stock"), "{err}");

    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));

    // A user-created probe with set_wcs: 0 does not block enabling and is not deleted by disabling.
    c.ok(
        "add_operation",
        json!({
            "kind": "Probe",
            "tool": "PRB-0400",
            "name": "MyProbe",
            "params": { "target": [0.0, 0.0, 20.0], "set_wcs": 0 }
        }),
    );
    let err = c.refused("set_setup_probe_work_offset", json!({ "enabled": false }));
    assert!(err.contains("has no work-offset probe operation"), "{err}");
    c.ok("set_setup_probe_work_offset", json!({ "enabled": true }));
    let err = c.refused("set_setup_probe_work_offset", json!({ "enabled": true }));
    assert!(err.contains("already has a work-offset probe operation"), "{err}");

    c.ok("set_setup_probe_work_offset", json!({ "enabled": false }));
    let ops = c.ok("get_job", json!({}))["operations"].as_array().cloned().unwrap_or_default();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0]["key"], json!("MyProbe"));
}
