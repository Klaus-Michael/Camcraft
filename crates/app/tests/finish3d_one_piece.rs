//! #8118: a 3D Finish (Parallel) over a relief in one piece is not held by
//! the program check for its own raster. The last move of a raster run, to
//! the point where the ground ends, was not held to the raster's chord
//! budget: on this window it passed 0.0176 mm under a fold of the mesh, and
//! the check held the post for that real cut.
//!
//! Gate map: covers app::mcp's add_operation / generate / verify, through
//! camcraft_motion::finishing3d (`march_curve`, the end of a run).
//!
//! Provenance: the issue's own reproduction (#8118), a formula surface
//! written as an ASCII STL.

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn ok(&mut self, name: &str, args: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = reply["result"].clone();
        assert!(result["isError"] != json!(true), "{name} refused: {result}");
        result["structuredContent"].clone()
    }
}

type P = [f64; 3];

/// The rippled dome of the issue, read at world (x, y).
fn height(x: f64, y: f64) -> f64 {
    use std::f64::consts::TAU;
    let (u, v) = (x / 90.0 - 0.5, y / 90.0 - 0.5);
    let dome = (1.0 - (u / 0.45).powi(2) - (v / 0.45).powi(2)).max(0.0).sqrt();
    let ripple = 0.10 * (TAU * x / 11.0).sin() * (TAU * y / 9.0).cos()
        + 0.05 * (TAU * (x + y) / 5.0).sin()
        + 0.03 * (TAU * (x - 2.0 * y) / 3.0).cos();
    8.0 + 8.0 * (dome * (0.85 + ripple)).max(0.0)
}

/// The 10 x 8 mm window at (36, 8) on a 0.4 mm mesh, closed down to z 0.
fn relief_stl() -> String {
    const S: f64 = 0.4;
    const NI: usize = 25;
    const NJ: usize = 20;
    let top = |i: usize, j: usize| -> P { [i as f64 * S, j as f64 * S, height(36.0 + i as f64 * S, 8.0 + j as f64 * S)] };
    let low = |i: usize, j: usize| -> P { [i as f64 * S, j as f64 * S, 0.0] };
    let mut quads: Vec<[P; 4]> = Vec::new();
    for i in 0..NI {
        for j in 0..NJ {
            quads.push([top(i, j), top(i + 1, j), top(i + 1, j + 1), top(i, j + 1)]);
            quads.push([low(i, j), low(i, j + 1), low(i + 1, j + 1), low(i + 1, j)]);
        }
        quads.push([low(i, 0), low(i + 1, 0), top(i + 1, 0), top(i, 0)]);
        quads.push([low(i + 1, NJ), low(i, NJ), top(i, NJ), top(i + 1, NJ)]);
    }
    for j in 0..NJ {
        quads.push([low(0, j + 1), low(0, j), top(0, j), top(0, j + 1)]);
        quads.push([low(NI, j), low(NI, j + 1), top(NI, j + 1), top(NI, j)]);
    }
    let mut s = String::from("solid relief\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str("facet normal 0 0 0\nouter loop\n");
            for v in tri {
                s.push_str(&format!("vertex {} {} {}\n", v[0], v[1], v[2]));
            }
            s.push_str("endloop\nendfacet\n");
        }
    }
    s.push_str("endsolid relief\n");
    s
}

/// Red before #8118: one cell, 0.01 mm into the part at (4.86, 3.27).
#[test]
fn a_relief_finished_in_one_piece_is_not_held_for_a_run_end() {
    let dir = std::env::temp_dir().join(format!("camcraft-8118-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("relief.stl");
    std::fs::write(&path, relief_stl()).expect("write the fixture");
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("import_model", json!({ "path": path.to_string_lossy() }));
    c.ok("set_stock", json!({ "from_model": "relief" }));
    c.ok(
        "add_tool",
        json!({ "name": "ball", "definition": { "kind": "ball_nose", "diameter": 3.175, "corner_r": 1.5875, "flutes": 2,
            "flute_len": 17.0, "shank_d": 3.175, "shank_len": 10.0, "rpm": 12000.0, "feed": 1500.0,
            "material_group": "wood", "tool_material": "carbide", "holder_d": 20.0, "holder_len": 25.0 } }),
    );
    c.ok(
        "add_operation",
        json!({ "kind": "finish3d", "tool": "ball", "name": "F1", "source": "relief",
            "params": { "pattern": "parallel", "stepover": 0.506, "tolerance": 0.05, "feed": 1500.0, "plunge_feed": 300.0 } }),
    );
    let generated = c.ok("generate", json!({ "name": "F1" }));
    assert_eq!(generated["generated"][0]["blocking"], json!(0), "F1 generates with nothing blocking: {generated}");
    let v = c.ok("verify", json!({}));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(v["gate"]["skipped"].is_null(), "the program check ran: {v}");
    let blocking: Vec<&Value> =
        v["findings"].as_array().expect("findings").iter().filter(|f| f["blocks_post"] == json!(true)).collect();
    assert_eq!(blocking, Vec::<&Value>::new(), "no blocking finding");
}
