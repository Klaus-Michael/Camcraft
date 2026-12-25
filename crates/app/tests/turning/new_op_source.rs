//! #8332: a NEW turning operation takes the one part of the document as
//! its source. With the stock as its source, a seeded lathe Facing was
//! judged against the raw bar: its last pass, on the part's face, read
//! as a 0.8 mm (one nose radius) finish-envelope gouge and the post was
//! held, although the path was right. The issue's own repro: a turned
//! bar d 40, Z 0..40, with a shoulder at Z 20, in cylinder stock 2 mm
//! larger on each side (Z -2..42), the catalog insert `TN-1600-0R8`,
//! Facing added with no source named and no value changed.
//!
//! Driven over the live MCP door, each call allowed once as the window
//! allows it (`add_operation` with no `source`, the same seed door as
//! the ribbon's quick-add; the ribbon itself is pinned in `crates/ui`
//! `egui_app/tests/operation_seed_parity.rs`), reading the operation
//! back from the world. With no part, or with two parts, the stock stays
//! the source: there is no one part to take. A workholding model (a
//! chuck jaw marked as a fixture) and a model with no facets are no
//! parts.
//!
//! Gate map (M4.4): covers app::operation::seed (seed_source),
//! app::mcp::edit (add_operation), app::operation::material (the
//! source's material), the Facing generate/verify path.
//! Lane shape (M4.4): all tests here run in seconds.
//! Provenance: our own tests over the issue's repro numbers.

use camcraft_app::commands::{History, ImportModel};
use camcraft_app::geometry::Mesh;
use camcraft_app::mcp::{answer_live_with, LiveGate, LiveOptions};
use camcraft_app::model;
use camcraft_app::operation::SrcRef;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn tmp_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-new-op-source-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

fn repo(rel: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel).display().to_string()
}

/// A turned body as ASCII STL: the meridian `rz` (radius, z), from the
/// axis at the bottom round to the axis at the top, revolved in 64
/// segments.
fn write_revolved_stl(path: &Path, rz: &[(f64, f64)]) {
    let n = 64usize;
    let p = |j: usize, (r, z): (f64, f64)| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        [r * th.cos(), r * th.sin(), z]
    };
    let mut s = String::from("solid bar\n");
    for w in rz.windows(2) {
        let (a, b) = (w[0], w[1]);
        for j in 0..n {
            for t in [[p(j, a), p(j + 1, a), p(j + 1, b)], [p(j, a), p(j + 1, b), p(j, b)]] {
                if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
                    continue;
                }
                s.push_str(" facet normal 0 0 0\n  outer loop\n");
                for v in t {
                    s.push_str(&format!("   vertex {} {} {}\n", v[0], v[1], v[2]));
                }
                s.push_str("  endloop\n endfacet\n");
            }
        }
    }
    s.push_str("endsolid bar\n");
    std::fs::write(path, s).expect("write stl");
}

/// The issue's part: d 40 from Z 0 to the shoulder at Z 20, d 30 above
/// it to Z 40.
const SHOULDERED: [(f64, f64); 6] = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (15.0, 20.0), (15.0, 40.0), (0.0, 40.0)];

struct Doc {
    world: World,
    history: History,
    next: u64,
}

impl Doc {
    fn new() -> Self {
        Self { world: new_world(), history: History::default(), next: 1 }
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
                           "params": { "name": name, "arguments": args.clone() } })
        .to_string();
        // Each call is the one the user allowed in the window (the live
        // gate holds `load_machine` and `post` for that).
        let options = LiveOptions { gate: LiveGate::allow_once(name, args), ..LiveOptions::default() };
        let answer = answer_live_with(&self.world, &mut self.history, None, &line, &options);
        let reply: Value = serde_json::from_str(&answer.reply.expect("a tools/call gets a reply")).expect("JSON");
        let result = &reply["result"];
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        let is_err = result["isError"] == json!(true);
        let body = if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() };
        (is_err, body)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn src_of(&self, op: &str) -> SrcRef {
        let e = model::find_by_name(&self.world, op).expect("the operation by name");
        model::operation_of(&self.world, &e).expect("an operation").src
    }
}

/// Lathe, the parts named in `parts` (each the shouldered bar, moved
/// along X by `dx`), the issue's stock (d 44, Z -2..42) and the insert.
fn lathe_doc(dir: &Path, parts: &[(&str, f64)]) -> Doc {
    let mut d = Doc::new();
    d.ok("load_machine", json!({ "path": repo("assets/machines/lathe.mch") }));
    // #8606: verify judges the post of the document too.
    d.ok("select_post", json!({ "post": repo("assets/posts/fanuc-lathe.cps") }));
    for (name, dx) in parts {
        let stl = dir.join(format!("{name}.stl"));
        write_revolved_stl(&stl, &SHOULDERED);
        d.ok("import_model", json!({ "path": stl.display().to_string() }));
        if *dx != 0.0 {
            d.ok("move_model", json!({ "name": name, "position": [dx, 0.0, 0.0] }));
        }
    }
    d.ok("set_stock", json!({ "cylinder": { "diameter": 44.0, "height": 44.0 }, "origin": [0.0, 0.0, -2.0] }));
    d.ok("add_tool", json!({ "catalog": "TN-1600-0R8" }));
    d
}

#[test]
fn a_new_facing_takes_the_one_part_as_its_source_and_posts() {
    let dir = tmp_dir("one-part");
    let mut d = lathe_doc(&dir, &[("bar", 0.0)]);
    d.ok("add_operation", json!({ "kind": "facing", "tool": "TN-1600-0R8", "name": "F1" }));
    assert_eq!(d.src_of("F1"), SrcRef::Entity("bar".into()), "the one part is the new Facing's source");

    let generated = d.ok("generate", json!({ "name": "F1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = d.ok("verify", json!({}));
    assert_eq!(ver["findings"], json!([]), "no finish-envelope gouge on the part's face: {ver}");
    assert_eq!(ver["ok"], json!(true), "{ver}");
    let nc = dir.join("f1.nc");
    d.ok("post", json!({ "post": repo("assets/posts/fanuc-lathe.cps"), "output": nc.display().to_string() }));
    assert!(std::fs::read_to_string(&nc).is_ok_and(|t| t.contains("G01")), "the Facing posts");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_new_turning_kind_takes_the_one_part_but_a_lathe_drill_keeps_the_stock() {
    let dir = tmp_dir("kinds");
    let mut d = lathe_doc(&dir, &[("bar", 0.0)]);
    let body = d.ok("add_operation", json!({ "kind": "profile_rough", "tool": "TN-1600-0R8" }));
    let name = body["operation"].as_str().expect("the operation's name").to_owned();
    assert_eq!(d.src_of(&name), SrcRef::Entity("bar".into()), "Profile Rough cuts to the part, not along the raw bar");
    // A named source still wins over the seed.
    d.ok("add_operation", json!({ "kind": "facing", "tool": "TN-1600-0R8", "name": "F2", "source": "stock" }));
    assert_eq!(d.src_of("F2"), SrcRef::Stock, "a stated source is kept");
    // A lathe Drill is admitted on the lathe but is no turning kind: the
    // seed leaves its source as it was.
    d.ok("add_tool", json!({ "catalog": "DR-0600" }));
    d.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0600", "name": "D1" }));
    assert_eq!(d.src_of("D1"), SrcRef::Stock, "a Drill keeps the stock");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_no_part_or_two_parts_a_new_facing_keeps_the_stock() {
    let none = tmp_dir("no-part");
    let mut d = lathe_doc(&none, &[]);
    d.ok("add_operation", json!({ "kind": "facing", "tool": "TN-1600-0R8", "name": "F1" }));
    assert_eq!(d.src_of("F1"), SrcRef::Stock, "no part: the stock stays the source");

    let two = tmp_dir("two-parts");
    let mut d = lathe_doc(&two, &[("bar", 0.0), ("bar2", 100.0)]);
    d.ok("add_operation", json!({ "kind": "facing", "tool": "TN-1600-0R8", "name": "F1" }));
    assert_eq!(d.src_of("F1"), SrcRef::Stock, "two parts: no one part to take, the stock stays");
    let _ = std::fs::remove_dir_all(&none);
    let _ = std::fs::remove_dir_all(&two);
}

#[test]
fn a_blank_marked_raw_stock_only_is_no_part() {
    // The catalog's turning pattern: a blank model is the stock's source
    // and marked raw stock only (decision 1094), so the one part left is
    // the finished bar.
    let dir = tmp_dir("blank");
    let mut d = Doc::new();
    d.ok("load_machine", json!({ "path": repo("assets/machines/lathe.mch") }));
    let blank = dir.join("blank.stl");
    write_revolved_stl(&blank, &[(0.0, -2.0), (22.0, -2.0), (22.0, 42.0), (0.0, 42.0)]);
    d.ok("import_model", json!({ "path": blank.display().to_string() }));
    let bar = dir.join("bar.stl");
    write_revolved_stl(&bar, &SHOULDERED);
    d.ok("import_model", json!({ "path": bar.display().to_string() }));
    d.ok("set_stock", json!({ "from_model": "blank" }));
    d.ok("set_raw_stock_only", json!({ "on": true }));
    d.ok("add_tool", json!({ "catalog": "TN-1600-0R8" }));
    d.ok("add_operation", json!({ "kind": "facing", "tool": "TN-1600-0R8", "name": "F1" }));
    assert_eq!(d.src_of("F1"), SrcRef::Entity("bar".into()), "the blank is stock, the bar is the one part");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_chuck_jaw_fixture_beside_the_bar_is_no_part() {
    // The normal lathe document: the finished bar plus workholding. The
    // jaw is a model too, but marked as a fixture it is steel the verifier
    // checks against, not a part, so the bar is still the one part.
    let dir = tmp_dir("fixture");
    let mut d = lathe_doc(&dir, &[("bar", 0.0)]);
    let jaw = dir.join("jaw.stl");
    write_revolved_stl(&jaw, &[(0.0, -30.0), (40.0, -30.0), (40.0, -5.0), (0.0, -5.0)]);
    d.ok("import_model", json!({ "path": jaw.display().to_string() }));
    d.ok("add_fixture", json!({ "model": "jaw" }));
    d.ok("add_operation", json!({ "kind": "facing", "tool": "TN-1600-0R8", "name": "F1" }));
    assert_eq!(d.src_of("F1"), SrcRef::Entity("bar".into()), "the jaw is workholding, the bar is the one part");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_model_with_no_facets_is_no_part() {
    // A model with no body gives the verdict nothing to judge (#1094
    // review): beside the bar it does not make a second part.
    let dir = tmp_dir("empty");
    let mut d = lathe_doc(&dir, &[("bar", 0.0)]);
    d.history.execute(&d.world, ImportModel::from_mesh("empty", Mesh::default()));
    assert!(model::find_by_name(&d.world, "empty").is_some(), "the empty model is in the document");
    d.ok("add_operation", json!({ "kind": "facing", "tool": "TN-1600-0R8", "name": "F1" }));
    assert_eq!(d.src_of("F1"), SrcRef::Entity("bar".into()), "an empty model is no part, the bar is the one part");
    let _ = std::fs::remove_dir_all(&dir);
}
