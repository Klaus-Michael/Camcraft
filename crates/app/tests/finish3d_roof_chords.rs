//! #8191: a 3D Finish over a plain roof is not held by the program check
//! for chords that the pattern's own budget allows. At tolerance 0.05 the
//! Radial, Spiral, Contour and Flow patterns gave the march a budget of
//! 0.0125 mm, their chords passed up to 0.0138 mm into the part beside the
//! ridge, and the check (0.01 mm) held the post for that real cut.
//!
//! Gate map: covers app::mcp's add_operation / generate / verify, through
//! camcraft_motion::finishing3d (`march_chord_budget`).
//!
//! Provenance: the issue's own reproduction (#8191), a roof of two planes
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

/// A 20 x 16 mm block under two planes of `degrees` that meet in one ridge,
/// a little askew; walls and a floor close it.
fn roof_stl(degrees: f64) -> String {
    let (w, d, h, k0, k1) = (20.0, 16.0, 10.0, 7.3, 8.9);
    let s = degrees.to_radians().tan();
    let rz = h + k0 * s;
    let low = rz - (w - k0) * s;
    let (a, b, c, e): (P, P, P, P) = ([0.0, 0.0, h], [w, 0.0, low], [w, d, low], [0.0, d, h]);
    let (p, q): (P, P) = ([k0, 0.0, rz], [k1, d, rz]);
    let g = |v: P| -> P { [v[0], v[1], 0.0] };
    let top = [[a, p, q], [a, q, e], [p, b, c], [p, c, q]];
    let mut tris: Vec<[P; 3]> = top.to_vec();
    let rim = [a, p, b, c, q, e];
    for i in 0..6 {
        let (u, v) = (rim[i], rim[(i + 1) % 6]);
        tris.push([g(u), g(v), v]);
        tris.push([g(u), v, u]);
    }
    tris.extend(top.map(|[u, v, x]| [g(u), g(x), g(v)]));
    let mut s = String::from("solid roof\n");
    for t in tris {
        s.push_str("facet normal 0 0 0\nouter loop\n");
        for v in t {
            s.push_str(&format!("vertex {} {} {}\n", v[0], v[1], v[2]));
        }
        s.push_str("endloop\nendfacet\n");
    }
    s.push_str("endsolid roof\n");
    s
}

/// The blocking findings of the program check for one job of the issue.
fn blocking(pattern: &str, degrees: f64, stepover: f64, tolerance: f64) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("camcraft-8191-{pattern}-{tolerance}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("roof.stl");
    std::fs::write(&path, roof_stl(degrees)).expect("write the fixture");
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("import_model", json!({ "path": path.to_string_lossy() }));
    c.ok("set_stock", json!({ "from_model": "roof" }));
    c.ok(
        "add_tool",
        json!({ "name": "ball", "definition": { "kind": "ball_nose", "diameter": 3.175, "corner_r": 1.5875, "flutes": 2,
            "flute_len": 17.0, "shank_d": 3.175, "shank_len": 10.0, "rpm": 12000.0, "feed": 1500.0,
            "material_group": "wood", "tool_material": "carbide", "holder_d": 20.0, "holder_len": 25.0 } }),
    );
    c.ok(
        "add_operation",
        json!({ "kind": "finish3d", "tool": "ball", "name": "F1", "source": "roof",
            "params": { "pattern": pattern, "stepover": stepover, "tolerance": tolerance, "waterlines": false,
                "feed": 1500.0, "plunge_feed": 300.0 } }),
    );
    let generated = c.ok("generate", json!({ "name": "F1" }));
    assert_eq!(generated["generated"][0]["blocking"], json!(0), "F1 generates with nothing blocking: {generated}");
    let v = c.ok("verify", json!({}));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(v["gate"]["skipped"].is_null(), "the program check ran: {v}");
    v["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|f| f["blocks_post"] == json!(true))
        .map(|f| f["message"].as_str().unwrap_or("a finding with no message").to_string())
        .collect()
}

fn passes(pattern: &str, degrees: f64, stepover: f64) {
    assert_eq!(blocking(pattern, degrees, stepover, 0.05), Vec::<String>::new(), "{pattern}: no blocking finding");
}

/// Red before #8191: one cell, 0.01 mm into the part.
#[test]
fn a_radial_finish_of_a_roof_is_not_held_for_its_own_chords() {
    passes("radial", 15.0, 0.5);
}

/// Red before #8191: one cell, 0.01 mm into the part.
#[test]
fn a_spiral_finish_of_a_roof_is_not_held_for_its_own_chords() {
    passes("spiral", 12.0, 0.25);
}

/// Red before #8191: one cell, 0.01 mm into the part.
#[test]
fn a_contour_finish_of_a_roof_is_not_held_for_its_own_chords() {
    passes("contour", 9.0, 0.55);
}

/// Red before #8191: two cells, 0.01 mm into the part.
#[test]
fn a_flow_finish_of_a_roof_is_not_held_for_its_own_chords() {
    passes("flow", 12.0, 0.25);
}

/// The raster had the cap: green before and after.
#[test]
fn a_parallel_finish_of_a_roof_passes_as_before() {
    passes("parallel", 15.0, 0.5);
}

/// The march's cap is half of what the program check allows, because a fold
/// beside a chord's middle can stand twice as deep in it.
#[test]
fn the_march_cap_is_half_of_the_program_checks_allowance() {
    assert_eq!(camcraft_app::finishing3d::MARCH_CHORD_CAP * 2.0, camcraft_app::stock_sim::DEV_TOL);
}
