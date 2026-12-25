//! #8438: a stock corner on a setup that takes the previous setup's stock
//! is a corner of the material that is left, not of the raw block.
//!
//! Measured on main before the fix: after Setup1 faces a 20 mm block to
//! Z18, Setup2's stock point min/min/max stores (0, 0, 20) and the next
//! face at Z17 posts Z-3. The material top is Z18, so the post is Z-1.
//! The contour pin and the named-refusal pin are in stock_corner_left_cmd.rs.
//!
//! Gate map (#8438): covers app::mcp::setup_tools (set_wcs), app::held_stock
//! (rough, Held::whole), app::stock_corner, app::posting (preview). The
//! command pins cover set_wcs, setup_origin,
//! hole_pattern_op and vcarve. The page grid and the Issues row are pinned
//! in ui::stock_corner_cache.
//! Lane shape (M4.4): the face pin runs in seconds; the flipped pin posts
//! one program.
//!
//! Before, measured on main 8384d13 (still the bug at 535755d4, this
//! branch's base): set_wcs stores (0, 0, 20) and the second face posts
//! Z-3. This file was not executed against that unmodified tree.

use std::path::PathBuf;

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

fn fanuc() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/posts/fanuc.cps")
        .display()
        .to_string()
}

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        let mut c = Self {
            server: Server::new(),
            next: 1,
        };
        c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
        c
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.server.handle(&msg).expect("a request gets a response")
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let reply = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let result = &reply["result"];
        assert!(
            result.is_object(),
            "tools/call answers with a result: {reply}"
        );
        let is_err = result["isError"] == json!(true);
        let body = if is_err {
            result["content"][0]["text"].clone()
        } else {
            result["structuredContent"].clone()
        };
        (is_err, body)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

}

fn near(got: &Value, want: [f64; 3]) -> bool {
    let Some(a) = got.as_array() else {
        return false;
    };
    a.len() == 3
        && a.iter()
            .zip(want)
            .all(|(v, w)| v.as_f64().is_some_and(|n| (n - w).abs() < 1e-6))
}

/// The issue's steps: face to Z18, Setup2 takes that stock, stock point
/// min/min/max, then a face at Z17. The posted cut is Z-1, not Z-3.
#[test]
fn a_faced_setup_stores_the_material_top_and_posts_from_it() {
    let mut c = Client::new();
    c.ok(
        "finish_setup_guide",
        json!({
            "name": "S1",
            "stock": { "size": [100.0, 60.0, 20.0], "position": [50.0, 30.0, 0.0] },
            "origin": [0.0, 0.0, 20.0],
        }),
    );
    c.ok("add_tool", json!({ "catalog": "EM-0800-4FL" }));
    c.ok(
        "add_operation",
        json!({ "kind": "Face", "tool": "EM-0800-4FL", "params": { "cut_z": 18.0 } }),
    );
    c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
    c.ok(
        "set_setup_stock_source",
        json!({ "setup": "S2", "source": "from_previous" }),
    );
    c.ok("generate", json!({}));
    let incoming = c.ok("get_setup_incoming_stock", json!({ "setup": "S2" }));
    assert_eq!(incoming["min"][2], json!(0.0), "floor stays: {incoming}");
    assert!(
        (incoming["max"][2].as_f64().unwrap_or(0.0) - 18.0).abs() < 1e-6,
        "the material top is Z18: {incoming}"
    );

    let centre = c.ok(
        "place_setup_origin",
        json!({ "setup": "S2", "source": "stock_box", "point": "centre" }),
    );
    assert!(
        near(&centre["origin"], [50.0, 30.0, 9.0]),
        "centre of the material, not of the raw block: {centre}"
    );

    let wcs = c.ok(
        "set_wcs",
        json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }),
    );
    assert!(
        near(&wcs["origin"], [0.0, 0.0, 18.0]),
        "stock point is the material corner, not the raw top: {wcs}"
    );

    c.ok(
        "add_operation",
        json!({ "kind": "Face", "tool": "EM-0800-4FL", "params": { "cut_z": 17.0 } }),
    );
    c.ok("generate", json!({}));
    // S1 stays at Z20 and S2 is now at Z18. One program cannot hold both on G54.
    c.ok("set_work_offset", json!({ "setup": "S2", "word": "G55" }));
    let posted = c.ok("preview_post", json!({ "path": fanuc() }));
    let program = posted["program"].as_str().unwrap_or("");
    assert!(
        program.contains("Z-1."),
        "a cut at Z17 from the material top posts Z-1:\n{program}"
    );
    assert!(
        !program.contains("Z-3."),
        "the raw top would post the cut 2 mm too deep:\n{program}"
    );

    // Its own stock, after the same face, is still the raw block.
    c.ok("activate_setup", json!({ "name": "S1" }));
    let own = c.ok(
        "set_wcs",
        json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }),
    );
    assert!(
        near(&own["origin"], [0.0, 0.0, 20.0]),
        "own stock stays the raw block: {own}"
    );
}

/// Nothing cut: the carried block is the raw block, so the point does not move.
#[test]
fn an_uncut_carried_stock_keeps_the_raw_corner() {
    let mut c = Client::new();
    c.ok(
        "finish_setup_guide",
        json!({
            "name": "S1",
            "stock": { "size": [100.0, 60.0, 20.0], "position": [50.0, 30.0, 0.0] },
            "origin": [0.0, 0.0, 20.0],
        }),
    );
    c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
    c.ok(
        "set_setup_stock_source",
        json!({ "setup": "S2", "source": "from_previous" }),
    );
    let wcs = c.ok(
        "set_wcs",
        json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }),
    );
    assert!(
        near(&wcs["origin"], [0.0, 0.0, 20.0]),
        "nothing cut, so the corner stays: {wcs}"
    );
}

fn write_box_stl(path: &std::path::Path) {
    let (x, y, z) = (20.0f64, 20.0, 10.0);
    let v = |i: usize| -> [f64; 3] {
        [
            if i & 1 == 0 { -x } else { x },
            if i & 2 == 0 { -y } else { y },
            if i & 4 == 0 { 0.0 } else { z },
        ]
    };
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut s = String::from("solid box\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str("  facet normal 0 0 0\n  outer loop\n");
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

/// A 180 degree flip about the origin puts the uncut floor on top.
/// Stock hangs 5 mm under the part (bottom-centre Z-5, height 20, so
/// Z-5..15). Setup1 faces to Z12. Flipped, that floor is the material
/// top at Z5 and the part occupies Z-10..0, so a face at Z4 is in stock
/// and posts Z-1. The raw copied block still tops at Z15 and would post
/// Z-11.
#[test]
fn a_flipped_setup_stores_the_material_top_in_its_own_frame() {
    let dir = std::env::temp_dir().join(format!("camcraft-8438-flip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("add_setup", json!({ "name": "S1" }));
    c.ok(
        "set_stock",
        json!({
            "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 },
            "origin": [0.0, 0.0, -5.0],
        }),
    );
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok(
        "add_operation",
        json!({ "kind": "Face", "tool": "EM-0400-2FL", "params": { "cut_z": 12.0 } }),
    );
    c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
    c.ok(
        "turn_part",
        json!({ "setup": "S2", "deg": [180.0, 0.0, 0.0] }),
    );
    // datum_from already takes what S1 leaves. Setting it again is refused.
    // add_setup leaves S2 active, so a second activate is refused.
    c.ok("generate", json!({}));
    let bot = c.ok(
        "set_wcs",
        json!({ "stock_point": { "x": "min", "y": "min", "z": "min" } }),
    );
    assert!(
        near(&bot["origin"], [-30.0, -30.0, -12.0]),
        "the flipped faced floor is Z-12, not the raw Z-15: {bot}"
    );
    let wcs = c.ok(
        "set_wcs",
        json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }),
    );
    assert!(
        near(&wcs["origin"], [-30.0, -30.0, 5.0]),
        "the flipped material top is Z5, not the raw Z15: {wcs}"
    );
    c.ok(
        "add_operation",
        json!({ "kind": "Face", "tool": "EM-0400-2FL", "params": { "cut_z": 4.0 } }),
    );
    c.ok("generate", json!({}));
    c.ok("set_work_offset", json!({ "setup": "S2", "word": "G55" }));
    let posted = c.ok("preview_post", json!({ "path": fanuc() }));
    let program = posted["program"].as_str().unwrap_or("");
    assert!(
        program.contains("Z-1."),
        "a cut 1 mm under the flipped top posts Z-1:\n{program}"
    );
    assert!(
        !program.contains("Z-11."),
        "the raw top would post the cut 11 mm too deep:\n{program}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Skim faces of 0.3 mm (Z19.7) and 0.5 mm (Z19.5) still move the top.
#[test]
fn skim_cuts_of_half_millimetre_or_less_move_the_carried_corner() {
    for (skim_z, next_z) in [(19.7, 18.7), (19.5, 18.5)] {
        let mut c = Client::new();
        c.ok(
            "finish_setup_guide",
            json!({
                "name": "S1",
                "stock": { "size": [100.0, 60.0, 20.0], "position": [50.0, 30.0, 0.0] },
                "origin": [0.0, 0.0, 20.0],
            }),
        );
        c.ok("add_tool", json!({ "catalog": "EM-0800-4FL" }));
        c.ok(
            "add_operation",
            json!({ "kind": "Face", "tool": "EM-0800-4FL", "params": { "cut_z": skim_z } }),
        );
        c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
        c.ok("set_setup_stock_source", json!({ "setup": "S2", "source": "from_previous" }));
        c.ok("generate", json!({}));
        let wcs = c.ok("set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
        assert!(
            near(&wcs["origin"], [0.0, 0.0, skim_z]),
            "skim cut to Z{skim_z} moves the top, not raw Z20: {wcs}"
        );
        c.ok(
            "add_operation",
            json!({ "kind": "Face", "tool": "EM-0800-4FL", "params": { "cut_z": next_z } }),
        );
        c.ok("generate", json!({}));
        c.ok("set_work_offset", json!({ "setup": "S2", "word": "G55" }));
        let posted = c.ok("preview_post", json!({ "path": fanuc() }));
        let program = posted["program"].as_str().unwrap_or("");
        assert!(program.contains("Z-1."), "posts 1 mm below Z{skim_z}:\n{program}");
    }
}

/// A hole at (0, 0, 20) keeps the outer box's corner, but storing that zero
/// carries a note because no material stands there.
#[test]
fn a_hole_at_the_corner_notes_that_no_material_stands_there() {
    let mut c = Client::new();
    c.ok(
        "finish_setup_guide",
        json!({
            "name": "S1",
            "stock": { "size": [100.0, 60.0, 20.0], "position": [50.0, 30.0, 0.0] },
            "origin": [0.0, 0.0, 20.0],
        }),
    );
    c.ok("add_tool", json!({ "catalog": "DR-0600" }));
    c.ok(
        "add_hole_pattern",
        json!({
            "kind": "Drill",
            "tool": "DR-0600",
            "name": "CornerHole",
            "pattern": { "points": [[0.0, 0.0]] },
            "diameter": 6.0,
            "depth": 10.0
        }),
    );
    c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
    c.ok("set_setup_stock_source", json!({ "setup": "S2", "source": "from_previous" }));
    c.ok("generate", json!({}));
    let wcs = c.ok("set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    assert!(near(&wcs["origin"], [0.0, 0.0, 20.0]), "corner of remaining box: {wcs}");
    let note = wcs["note"].as_str().unwrap_or("");
    assert!(
        note.contains("no material") && note.contains("3.00"),
        "storing an air corner notes missing material and distance: {wcs}"
    );
}
