//! #7645: a manual hole pick on a double counterbored hole. Recognition
//! folds the D15 x 2 / D11 x 6.5 / D6.6 through hole into one stepped
//! hole (the narrow bore) with one ring (the D15); the D11 step is kept
//! nowhere. Before, a pick on the D11 wall, the D15 wall, the D15 rim or a
//! step face was refused as "on no round Z-axis hole". Now each of them
//! finds the hole: a Drill lists the narrow bore, and a Bore lists the
//! ring that opens at the mouth, exactly as Detect holes does.
//!
//! Gate map: covers app::operation::hole_pick, app::operation::bore_rings.

use super::{tmp_dir, Client};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use serde_json::{json, Value};

const N: usize = 64;

fn circle(r: f64, cw: bool) -> Vec<(f64, f64)> {
    let mut p: Vec<(f64, f64)> = (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * (i as f64) / (N as f64);
            (r * a.cos(), r * a.sin())
        })
        .collect();
    if cw {
        p.reverse();
    }
    p
}

/// Vertical walls of a ring: a CCW ring faces out, a CW ring faces in.
fn walls(f: &mut Vec<Triangle>, poly: &[(f64, f64)], z0: f64, z1: f64) {
    for i in 0..poly.len() {
        let ((x0, y0), (x1, y1)) = (poly[i], poly[(i + 1) % poly.len()]);
        let (a, b) = (Point3::new(x0, y0, z0), Point3::new(x1, y1, z0));
        let (c, d) = (Point3::new(x1, y1, z1), Point3::new(x0, y0, z1));
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    }
}

/// A flat annulus `r0 < r1` at `z`, facing +Z when `up`.
fn annulus(f: &mut Vec<Triangle>, r0: f64, r1: f64, z: f64, up: bool) {
    let (a, b) = (circle(r0, false), circle(r1, false));
    let at = |p: (f64, f64)| Point3::new(p.0, p.1, z);
    for i in 0..N {
        let j = (i + 1) % N;
        for [p, q, r] in [[a[i], b[i], b[j]], [a[i], b[j], a[j]]] {
            f.push(if up { Triangle::new(at(p), at(q), at(r)) } else { Triangle::new(at(p), at(r), at(q)) });
        }
    }
}

/// A round plate of radius 20, 12 mm thick, with a D6.6 hole through it,
/// a D11 counterbore 6.5 deep and a D15 counterbore 2 deep, both from the
/// top: steps `(radius, z_low, z_high)` from the top down.
fn double_counterbore() -> Mesh {
    let steps = [(7.5, 10.0, 12.0), (5.5, 5.5, 10.0), (3.3, 0.0, 5.5)];
    let mut f = Vec::new();
    walls(&mut f, &circle(20.0, false), 0.0, 12.0);
    annulus(&mut f, 7.5, 20.0, 12.0, true);
    for (r, z0, z1) in steps {
        walls(&mut f, &circle(r, true), z0, z1);
    }
    annulus(&mut f, 5.5, 7.5, 10.0, true);
    annulus(&mut f, 3.3, 5.5, 5.5, true);
    annulus(&mut f, 3.3, 20.0, 0.0, false);
    Mesh::from_facets(f)
}

fn job(kind: &str, tool: &str) -> (Client, String, std::path::PathBuf) {
    let dir = tmp_dir("cbore-pick");
    let stl = dir.join("plate.stl");
    super::pocket_support::write_stl(&double_counterbore(), &stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let model = c.ok("import_model", json!({ "path": stl.display().to_string() }))["model"].as_str().expect("the model").to_owned();
    c.ok("add_tool", json!({ "catalog": tool }));
    c.ok("add_operation", json!({ "kind": kind, "tool": tool, "source": model, "name": "H1" }));
    (c, model, dir)
}

fn holes(c: &mut Client, key: &str) -> Vec<Value> {
    let job = c.ok("get_job", json!({}));
    let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "H1")).cloned().expect("H1");
    op["params"][key]["holes"].as_array().cloned().unwrap_or_default()
}

/// The picks the tester tried: each wall, a step face and the top rim.
fn picks() -> [(&'static str, [f64; 3]); 5] {
    [
        ("the through wall", [3.3, 0.0, 2.0]),
        ("the D11 wall", [0.0, 5.5, 8.0]),
        ("the D11 step face", [-4.4, 0.0, 5.5]),
        ("the D15 wall", [0.0, -7.5, 11.0]),
        ("the D15 rim at the top", [7.5, 0.0, 12.0]),
    ]
}

#[test]
fn a_pick_on_any_wall_rim_or_step_of_a_double_counterbore_lists_the_drill_hole() {
    let (mut c, model, dir) = job("drill", "DR-0400");
    for (what, at) in picks() {
        let out = c.ok("add_picked_hole", json!({ "name": "H1", "at": at, "model": model }));
        assert_eq!(out["added"], json!(true), "{what}: {out}");
        let list = holes(&mut c, "drill");
        assert_eq!(list.len(), 1, "{what}: {list:?}");
        assert_eq!(list[0]["radius"], json!(3.3), "{what}: a Drill lists the narrow bore: {list:?}");
        let twice = c.refused("add_picked_hole", json!({ "name": "H1", "at": at }));
        assert!(twice.contains("already in the list"), "{what}: {twice}");
        let out = c.ok("remove_picked_hole", json!({ "name": "H1", "at": at, "model": model }));
        assert_eq!(out["added"], json!(false), "{what}: {out}");
        assert!(holes(&mut c, "drill").is_empty(), "{what}");
    }
    let off = c.refused("add_picked_hole", json!({ "name": "H1", "at": [12.0, 0.0, 12.0], "model": model }));
    assert!(off.contains("on no round Z-axis hole"), "the top face beyond the D15 is no hole: {off}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_bore_pick_on_a_double_counterbore_lists_the_ring_that_detect_holes_lists() {
    let (mut c, model, dir) = job("bore", "EM-1000-4FL");
    c.ok("detect_holes", json!({ "name": "H1" }));
    let detected = holes(&mut c, "bore");
    assert_eq!(detected.len(), 1, "{detected:?}");
    assert_eq!(detected[0]["radius"], json!(7.5), "Detect holes bores the D15 ring: {detected:?}");
    c.ok("edit_operation", json!({ "name": "H1", "params": { "holes": [] } }));
    assert!(holes(&mut c, "bore").is_empty(), "the list is cleared");
    for (what, at) in picks() {
        let out = c.ok("add_picked_hole", json!({ "name": "H1", "at": at, "model": model }));
        assert_eq!(out["added"], json!(true), "{what}: {out}");
        assert_eq!(holes(&mut c, "bore"), detected, "{what}: the pick lists what Detect holes lists");
        let out = c.ok("remove_picked_hole", json!({ "name": "H1", "at": at, "model": model }));
        assert_eq!(out["added"], json!(false), "{what}: {out}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
