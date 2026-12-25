//! #8062: a closed relief whose blocks meet at a low corner is roughed by
//! 3D Pocket and finished by 3D Finish down to its flat floor, and verify
//! judges both. Just over the floor the outlines of the blocks pass each
//! other closer than the slicer's 1e-6 mm key.
//!
//! Gate map: covers app::operation::generate and app::mcp's generate /
//! verify, through camcraft_geometry::geometry::slice's by-edge section,
//! camcraft_motion::machining3d (ladder) and camcraft_sim::verify (rest).
//!
//! Provenance: a hand-built 60-facet height grid; made-up tools.

use super::{Client, gate_problems, status_word};
use serde_json::{Value, json};

/// A 10 x 10 plate, floor at Z8, with two 2 mm high blocks at the lower
/// right and the upper left. The feet share the low corners of the middle
/// cell, whose split runs between them. ASCII STL.
fn relief_stl() -> String {
    let g = ["0", "4.9", "5.1", "10"];
    let top = |j: usize, i: usize| format!("{} {} {}", g[i], g[j], if (j <= 1) != (i <= 1) { 10 } else { 8 });
    let bot = |j: usize, i: usize| format!("{} {} 0", g[i], g[j]);
    let mut stl = String::from("solid relief\n");
    let mut quad = |p: String, q: String, r: String, s: String| {
        for [a, b, c] in [[&p, &q, &r], [&p, &r, &s]] {
            stl.push_str(&format!(
                "facet normal 0 0 0\nouter loop\nvertex {a}\nvertex {b}\nvertex {c}\nendloop\nendfacet\n"
            ));
        }
    };
    for j in 0..3 {
        for i in 0..3 {
            quad(top(j, i), top(j, i + 1), top(j + 1, i + 1), top(j + 1, i));
            quad(bot(j, i), bot(j + 1, i), bot(j + 1, i + 1), bot(j, i + 1));
        }
        quad(bot(0, j), bot(0, j + 1), top(0, j + 1), top(0, j));
        quad(bot(3, j + 1), bot(3, j), top(3, j), top(3, j + 1));
        quad(bot(j + 1, 0), bot(j, 0), top(j, 0), top(j + 1, 0));
        quad(bot(j, 3), bot(j + 1, 3), top(j + 1, 3), top(j, 3));
    }
    stl.push_str("endsolid relief\n");
    stl
}

/// The relief in a stock of its own size, with one operation down to the
/// floor: generated, then verified.
fn run(tag: &str, kind: &str, tool: Value, params: Value) -> (Value, Value) {
    let path = std::env::temp_dir().join(format!("camcraft-8062-{tag}-{}.stl", std::process::id()));
    std::fs::write(&path, relief_stl()).expect("write stl");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": path.to_string_lossy(), "name": "relief" }));
    let _ = std::fs::remove_file(&path);
    c.ok("set_stock", json!({ "from_model": "relief" }));
    c.ok("add_tool", json!({ "name": "cutter", "definition": tool }));
    c.ok("add_operation", json!({ "kind": kind, "tool": "cutter", "name": "op", "source": "relief", "params": params }));
    let generated = c.ok("generate", json!({}));
    let v = c.ok("verify", json!({}));
    for row in generated["generated"].as_array().into_iter().flatten() {
        status_word::assert_word(row, &v);
    }
    (generated, v)
}

fn floor() -> Value {
    json!({ "reference": "top_of_model", "offset": -2.0 })
}

#[test]
fn a_3d_pocket_roughs_a_relief_whose_blocks_meet_at_a_low_corner() {
    let tool = json!({ "kind": "end_mill", "diameter": 1.5875, "corner_r": 0.0, "flutes": 2, "flute_len": 6.0,
        "shank_d": 3.175, "shank_len": 10.0, "holder_d": 20.0, "holder_len": 25.0,
        "rpm": 12000.0, "feed": 1500.0, "material_group": "wood", "tool_material": "carbide" });
    let (generated, v) = run("pocket", "pocket3d", tool, json!({ "strategy": "offset_rings", "stepdown": 1.0,
        "stock_to_leave": 0.5, "entry": "plunge", "plunge_feed": 300.0, "bottom_z": floor() }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["gate"]["ok"], json!(true), "{v}");
    assert_eq!(gate_problems(&v), Vec::<String>::new(), "{v}");
}

#[test]
fn verify_judges_a_3d_finish_at_the_floor_of_a_relief_whose_blocks_meet_at_a_low_corner() {
    let tool = json!({ "kind": "ball_nose", "diameter": 1.5875, "corner_r": 0.79375, "flutes": 2, "flute_len": 6.0,
        "shank_d": 3.175, "shank_len": 10.0, "holder_d": 20.0, "holder_len": 25.0,
        "rpm": 12000.0, "feed": 1500.0, "material_group": "wood", "tool_material": "carbide" });
    let (_, v) = run("finish", "finish3d", tool, json!({ "pattern": "parallel", "stepover": 0.5, "bottom_z": floor() }));
    let findings = v["findings"].as_array().expect("findings");
    let text = v.to_string();
    assert!(!text.contains("NOT JUDGED") && !text.contains("failed to slice"), "{text}");
    for f in findings {
        assert!(!["gouge", "collision"].iter().any(|k| f["kind"] == json!(k)), "{f}");
    }
    assert!(gate_problems(&v).iter().all(|p| !p.starts_with("gouge")), "{v}");
}
