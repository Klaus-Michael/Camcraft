//! #8208: a Morph finish of a rippled relief is not held by the program
//! check for the straight chords of its lofts. A loft keeps its height
//! around a hill, so the march saw no error at any step length, and the
//! chords went through the hill's side deeper than the 0.01 mm the check
//! allows.
//!
//! Gate map: covers app::mcp's add_operation / generate / verify, through
//! camcraft_motion::finishing3d (`march_chord`).
//!
//! Provenance: the issue's own formula relief, written as an ASCII STL.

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

/// A 4.8 x 4.8 mm window of the issue's rippled relief on a block, 0.4 mm
/// mesh. The issue's own window is 10 x 8 mm.
fn relief_stl() -> String {
    const N: usize = 12;
    let tau = std::f64::consts::TAU;
    let at = |i: usize, j: usize| [i as f64 * 0.4, j as f64 * 0.4];
    let low = |i: usize, j: usize| -> P { [at(i, j)[0], at(i, j)[1], 0.0] };
    let top = |i: usize, j: usize| -> P {
        let [x0, y0] = at(i, j);
        let (x, y) = (36.0 + x0, 8.0 + y0);
        let (u, v) = (x / 90.0 - 0.5, y / 90.0 - 0.5);
        let dome = (1.0 - (u / 0.45).powi(2) - (v / 0.45).powi(2)).max(0.0).sqrt();
        let rip = 0.10 * (tau * x / 11.0).sin() * (tau * y / 9.0).cos()
            + 0.05 * (tau * (x + y) / 5.0).sin()
            + 0.03 * (tau * (x - 2.0 * y) / 3.0).cos();
        [x0, y0, 8.0 + 8.0 * (dome * (0.85 + rip)).max(0.0)]
    };
    let mut tris: Vec<[P; 3]> = Vec::new();
    let mut quad = |p: P, q: P, r: P, s: P| tris.extend([[p, q, r], [p, r, s]]);
    for i in 0..N {
        for j in 0..N {
            quad(top(i, j), top(i + 1, j), top(i + 1, j + 1), top(i, j + 1));
            quad(low(i, j), low(i, j + 1), low(i + 1, j + 1), low(i + 1, j));
        }
        quad(low(i, 0), low(i + 1, 0), top(i + 1, 0), top(i, 0));
        quad(low(i + 1, N), low(i, N), top(i, N), top(i + 1, N));
        quad(low(0, i + 1), low(0, i), top(0, i), top(0, i + 1));
        quad(low(N, i), low(N, i + 1), top(N, i + 1), top(N, i));
    }
    let mut s = String::from("solid relief\n");
    for t in tris {
        s.push_str("facet normal 0 0 0\nouter loop\n");
        for v in t {
            s.push_str(&format!("vertex {} {} {}\n", v[0], v[1], v[2]));
        }
        s.push_str("endloop\nendfacet\n");
    }
    s.push_str("endsolid relief\n");
    s
}

/// Red before #8208: 13 cells, 0.02 mm into the part. The chord tolerance is stated, so the default budget
/// (#8191) has no part in the verdict.
#[test]
fn a_morph_finish_of_a_relief_is_not_held_for_its_own_chords() {
    let dir = std::env::temp_dir().join(format!("camcraft-8208-{}", std::process::id()));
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
            "params": { "pattern": "morph", "tolerance": 0.05, "chord_tolerance": 0.005,
                "feed": 1500.0, "plunge_feed": 300.0 } }),
    );
    let generated = c.ok("generate", json!({ "name": "F1" }));
    assert_eq!(generated["generated"][0]["blocking"], json!(0), "F1 generates with nothing blocking: {generated}");
    let v = c.ok("verify", json!({}));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(v["gate"]["skipped"].is_null(), "the program check ran: {v}");
    let held: Vec<&Value> =
        v["findings"].as_array().expect("findings").iter().filter(|f| f["blocks_post"] == json!(true)).collect();
    assert!(held.is_empty(), "no blocking finding: {held:?}");
}
