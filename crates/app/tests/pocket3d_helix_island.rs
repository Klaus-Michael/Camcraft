//! Issue #8419: a 3D Pocket Adaptive with a helix entry over a single
//! rectangular island must post. On the baseline the operation is
//! refused - "entry refused: a crossing microlift has no proved rapid
//! landing; use another entry or pocket strategy", after a partial
//! path. The issue's expected behaviour: the generator falls back to a
//! full retract for that one crossing return instead of refusing the
//! operation. The part is the issue's own reproduction: a 24 x 20 x 2
//! base with one rectangular island (x 4..19, y 3..17) standing to
//! z 3.25, a D3.175 flat end mill, adaptive strategy, helix entry,
//! leave 0.5, stepdown 1.5, optimal load 0.3 - the issue's script
//! parameters verbatim, through the same MCP doors the issue's script
//! used (the machine mount, the post, the work material, import,
//! setup, fit stock, WCS, tool, operation, generate, post). The
//! machine matters: the issue's script mounts
//! `assets/machines/grbl-3axis.mch`, whose spindle takes 1000..24000
//! and holds the tool's 24000 rpm inside range; judged without a
//! mount the default machine (VMC 3-AXIS, 12000 max) blocks the post
//! on the tool speed - a fixture artefact, not the issue.
//!
//! Gate map (#8419, #8563): covers app::operation (generate), app::mcp
//! (job, stock_fit, setup, tools), motion::machining2d (microlift,
//! approach), motion::machining3d (hsm, ladder, pocket3d).
//! Issue #8563 pins the 3-D microlift fallback descent feed on the
//! posted NC file: straight-down G1 plunges must not exceed F300.
//! Provenance: our own fixture from the issue #8419 reproduction; no
//! vendor material consulted.

mod common;
mod pocket_support;

use common::solid_part::{cap, rect, walls};
use pocket_support::write_stl;
use serde_json::{json, Value};

use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::mcp::Server;

/// The issue's part: a 24 x 20 x 2 base (z 0..2) with one rectangular
/// island (x 4..19, y 3..17) standing to z 3.25. Watertight, wound
/// outward - the same solid as the issue's 1 mm-grid heightfield.
fn island_base() -> Mesh {
    let plate = rect(0.0, 0.0, 24.0, 20.0);
    let island = rect(4.0, 3.0, 19.0, 17.0);
    let mut f: Vec<Triangle> = Vec::new();
    cap(&plate, None, 0.0, false, &mut f);
    walls(&plate, 0.0, 2.0, true, &mut f);
    cap(&plate, Some(&island), 2.0, true, &mut f);
    walls(&island, 2.0, 3.25, true, &mut f);
    cap(&island, None, 3.25, true, &mut f);
    Mesh::from_facets(f)
}

/// One tools/call: (isError, body). The body is the structured content
/// on success and the refusal text on an error - the refusal text is
/// what the baseline record must show.
fn call(s: &mut Server, id: &mut i64, name: &str, args: Value) -> (bool, Value) {
    *id += 1;
    let reply = s
        .handle(&json!({ "jsonrpc": "2.0", "id": *id, "method": "tools/call",
            "params": { "name": name, "arguments": args } }))
        .expect("request gets response");
    let res = &reply["result"];
    let is_err = res["isError"] == json!(true);
    let body = if is_err {
        res["content"][0]["text"].clone()
    } else {
        res["structuredContent"].clone()
    };
    (is_err, body)
}

#[test]
fn helix_entry_over_a_single_rectangular_island_posts() {
    let dir = std::env::temp_dir().join(format!("camcraft-8419-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stl = dir.join("part.stl");
    write_stl(&island_base(), &stl);

    // The issue's script, door by door: the part, a declared setup, the
    // stock fitted to the part, the WCS at the stock's min/min/max, the
    // D3.175 flat mill, the operation with the issue's parameters
    // verbatim, and the generate that must post.
    let mut s = Server::new();
    let mut id = 0;
    let _ = s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} }));
    // The issue's script mounts its machine and post first, verbatim:
    // grbl-3axis.mch (spindle 1000..24000, the tool's rpm inside
    // range), the Grbl 1.1 post, hardwood as the work material.
    let mch =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/grbl-3axis.mch");
    let steps: [(&str, Value); 10] = [
        ("load_machine", json!({ "path": mch.display().to_string() })),
        ("select_post", json!({ "post": "Grbl 1.1" })),
        ("set_work_material", json!({ "material": "hardwood" })),
        ("import_model", json!({ "name": "part", "path": stl.display().to_string() })),
        ("add_setup", json!({ "name": "Top" })),
        ("fit_stock", json!({ "sides": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0] })),
        (
            "set_wcs",
            json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }),
        ),
        (
            "add_tool",
            json!({ "name": "cutter", "definition": {
                "kind": "end_mill", "diameter": 3.175, "corner_r": 0.0, "flutes": 2,
                "flute_len": 17.0, "shank_d": 3.175, "shank_len": 10.0, "rpm": 24000.0,
                "feed": 1500.0, "material_group": "wood", "tool_material": "carbide",
                "holder_d": 20.0, "holder_len": 25.0
            } }),
        ),
        (
            "add_operation",
            json!({
                "kind": "pocket3d", "tool": "cutter", "source": "part", "name": "Op",
                "params": { "strategy": "adaptive", "stock_to_leave": 0.5, "stepdown": 1.5,
                            "optimal_load": 0.3, "entry": "helix", "feed": 1500.0,
                            "plunge_feed": 300.0 }
            }),
        ),
        ("generate", json!({ "name": "Op" })),
    ];
    for (name, args) in steps {
        let (err, body) = call(&mut s, &mut id, name, args);
        assert!(
            !err,
            "{name} must succeed - the helix job posts instead of refusing: {body}"
        );
    }

    // The posted path verifies clean: no finding blocks the post.
    let (err, ver) = call(&mut s, &mut id, "verify", json!({}));
    assert!(!err, "verify: {ver}");
    let blocking: Vec<&Value> = ver["findings"]
        .as_array()
        .expect("verify lists its findings")
        .iter()
        .filter(|x| x["blocks_post"] == json!(true))
        .collect();
    assert!(blocking.is_empty(), "the fallback path verifies clean: {blocking:?}");

    // The issue's own outcome: the program posts on the issue's post
    // and writes its NC file.
    let out = dir.join("out.nc");
    let (err, body) = call(
        &mut s,
        &mut id,
        "post",
        json!({ "output": out.display().to_string(), "post": "Grbl 1.1" }),
    );
    assert!(!err, "the posted program writes its NC file: {body}");
    assert!(out.exists(), "the NC file exists at {}", out.display());

    // Issue #8563, #8666: pin the 3-D microlift fallback descent feed in
    // the posted NC file. Every straight-down G1 (same X and Y, lower Z)
    // must run at or below the operation's plunge_feed (300), and at
    // least one descent must match the microlift fallback XY so a future
    // path change cannot silently move this part off the fallback.
    let nc = std::fs::read_to_string(&out).expect("read posted NC file");
    let (descents, fast_plunges) = audit_straight_down_g1_feeds(&nc, 300.0);
    const FALLBACK_XY: [(f64, f64); 2] = [(20.564, 19.844), (2.758, 0.331)];
    const FALLBACK_TOL: f64 = 0.05;
    let reached_fallback = descents.iter().any(|&(x, y)| {
        FALLBACK_XY
            .iter()
            .any(|&(fx, fy)| (x - fx).hypot(y - fy) <= FALLBACK_TOL)
    });
    assert!(
        reached_fallback,
        "part no longer reaches the microlift fallback: expected a straight-down G1 descent \
         within {FALLBACK_TOL} mm of {FALLBACK_XY:?}, found {descents:?}"
    );
    assert!(
        fast_plunges.is_empty(),
        "straight-down G1 plunge exceeded F300 ({} of {} descents): {fast_plunges:#?}",
        fast_plunges.len(),
        descents.len(),
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Strip `(...)` and `;...` comments from one G-code line and yield
/// `(letter, value)` pairs.
fn gcode_words(line: &str) -> Vec<(char, f64)> {
    let mut cleaned = String::with_capacity(line.len());
    let mut in_paren = false;
    for ch in line.chars() {
        match ch {
            '(' => in_paren = true,
            ')' => in_paren = false,
            ';' if !in_paren => break,
            _ if !in_paren => cleaned.push(ch),
            _ => {}
        }
    }
    let bytes = cleaned.as_bytes();
    let mut words = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_alphabetic() {
            let letter = (b as char).to_ascii_uppercase();
            i += 1;
            let start = i;
            if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                i += 1;
            }
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            if i > start
                && let Ok(v) = cleaned[start..i].parse::<f64>()
            {
                words.push((letter, v));
            }
        } else {
            i += 1;
        }
    }
    words
}

/// Scan a posted NC program tracking modal motion (`G0`/`G1`/`G2`/`G3`),
/// modal distance mode (`G90`/`G91`), modal feed (`F`), and XYZ position.
/// Returns `(straight_down_g1_xy, offending_lines)` where
/// `straight_down_g1_xy` holds the `(X, Y)` of each straight-down `G1`
/// descent and `offending_lines` holds those whose modal feed exceeds
/// `max_plunge_feed` (or is unset).
fn audit_straight_down_g1_feeds(nc: &str, max_plunge_feed: f64) -> (Vec<(f64, f64)>, Vec<String>) {
    const EPS: f64 = 1e-6;
    let mut motion: Option<u32> = None;
    let mut absolute = true;
    let mut feed: Option<f64> = None;
    let mut pos: [Option<f64>; 3] = [None, None, None];
    let mut descents = Vec::new();
    let mut fast_plunges = Vec::new();

    for (idx, raw) in nc.lines().enumerate() {
        let mut axis: [Option<f64>; 3] = [None, None, None];
        for (letter, val) in gcode_words(raw) {
            match letter {
                'G' => {
                    let code = val.round() as u32;
                    if (val - f64::from(code)).abs() < EPS {
                        match code {
                            0..=3 => motion = Some(code),
                            90 => absolute = true,
                            91 => absolute = false,
                            _ => {}
                        }
                    }
                }
                'F' => feed = Some(val),
                'X' => axis[0] = Some(val),
                'Y' => axis[1] = Some(val),
                'Z' => axis[2] = Some(val),
                _ => {}
            }
        }
        if axis.iter().all(Option::is_none) {
            continue;
        }
        let next = [
            match (absolute, pos[0], axis[0]) {
                (true, _, Some(v)) => Some(v),
                (false, Some(p), Some(d)) => Some(p + d),
                (_, p, None) => p,
                _ => None,
            },
            match (absolute, pos[1], axis[1]) {
                (true, _, Some(v)) => Some(v),
                (false, Some(p), Some(d)) => Some(p + d),
                (_, p, None) => p,
                _ => None,
            },
            match (absolute, pos[2], axis[2]) {
                (true, _, Some(v)) => Some(v),
                (false, Some(p), Some(d)) => Some(p + d),
                (_, p, None) => p,
                _ => None,
            },
        ];
        if motion == Some(1)
            && let (Some(px), Some(py), Some(pz), Some(nx), Some(ny), Some(nz)) =
                (pos[0], pos[1], pos[2], next[0], next[1], next[2])
            && (nx - px).abs() <= EPS
            && (ny - py).abs() <= EPS
            && nz < pz - EPS
        {
            descents.push((nx, ny));
            if feed.is_none_or(|f| f > max_plunge_feed + EPS) {
                fast_plunges.push(format!(
                    "line {}: ({nx:.3}, {ny:.3}) Z {pz:.3}->{nz:.3} F={feed:?} :: {}",
                    idx + 1,
                    raw.trim()
                ));
            }
        }
        pos = next;
    }
    (descents, fast_plunges)
}
