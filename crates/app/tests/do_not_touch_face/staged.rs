//! #6549: a Face staged by its stepdown beside "Do not touch" items of
//! real 3D geometry. Each level reads its own keep-out polygon, so the
//! keep-outs of two levels differ by grid and chord slivers; the facer
//! must keep the larger one and face, not refuse a valid setup.
//! Provenance: our own fixtures (a 24-sided pin, a turned box, a tilted
//! clamp, a clamp far outside the plate).

use super::moves;
use super::do_not_touch_support::{Client, tmp_dir};
use camcraft_app::cl::MoveKind;
use serde_json::json;
use std::path::Path;

type Tri = [[f64; 3]; 3];

fn write_stl(path: &Path, tris: &[Tri]) {
    let mut s = String::from("solid item\n");
    for t in tris {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in t {
            s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid item\n");
    std::fs::write(path, s).expect("write stl");
}

/// A box of half sizes `h`, each corner moved by `place`.
fn box_tris(h: [f64; 3], place: impl Fn([f64; 3]) -> [f64; 3]) -> Vec<Tri> {
    let v = |i: usize| {
        place([
            if i & 1 == 0 { -h[0] } else { h[0] },
            if i & 2 == 0 { -h[1] } else { h[1] },
            if i & 4 == 0 { -h[2] } else { h[2] },
        ])
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads.iter().flat_map(|q| [[v(q[0]), v(q[1]), v(q[2])], [v(q[0]), v(q[2]), v(q[3])]]).collect()
}

/// An upright pin: `n` sides of radius `r` about the Z axis, Z `0..h`.
fn pin_tris(n: usize, r: f64, h: f64) -> Vec<Tri> {
    let at = |k: usize, z: f64| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        [r * a.cos(), r * a.sin(), z]
    };
    let mut tris = Vec::new();
    for k in 0..n {
        let (a0, a1, b0, b1) = (at(k, 0.0), at(k + 1, 0.0), at(k, h), at(k + 1, h));
        tris.push([a0, a1, b1]);
        tris.push([a0, b1, b0]);
        tris.push([[0.0, 0.0, h], b0, b1]);
        tris.push([[0.0, 0.0, 0.0], a1, a0]);
    }
    tris
}

/// Turn `p` by `deg` about the axis `axis` (0 = X, 1 = Y, 2 = Z).
fn turn(p: [f64; 3], axis: usize, deg: f64) -> [f64; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    let (i, j) = [(1, 2), (2, 0), (0, 1)][axis];
    let mut q = p;
    q[i] = c * p[i] - s * p[j];
    q[j] = s * p[i] + c * p[j];
    q
}

/// A plate (Z 0..10) under an 80 x 80 x 26 stock (over each item, so the
/// gouge check reads no item above the stock), the protected `item`,
/// and a staged Face of the plate to Cut Z 18 by 1 mm (`top`: an explicit
/// Top Z, or none to stage from the stock top) clear of every face of the
/// item. Gives the generate status, the verdict and the moves.
fn staged_face(tag: &str, item: &[Tri], tool: &str, top: Option<f64>) -> (serde_json::Value, serde_json::Value, Vec<camcraft_app::cl::Move>) {
    let dir = tmp_dir(&format!("staged_{tag}"));
    let (plate_stl, item_stl) = (dir.join("plate.stl"), dir.join("item.stl"));
    write_stl(&plate_stl, &box_tris([40.0, 40.0, 5.0], |p| [p[0], p[1], p[2] + 5.0]));
    write_stl(&item_stl, item);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": plate_stl.display().to_string(), "name": "plate" }));
    c.ok("import_model", json!({ "path": item_stl.display().to_string(), "name": "item" }));
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 80.0, "dz": 26.0 } }));
    c.ok("add_tool", json!({ "catalog": tool, "name": "Mill" }));
    let mut params = json!({
        "stepover": 4.0,
        "stepdown": 1.0,
        "cut_z": { "reference": "fixed", "offset": 18.0 },
        "clearance_z": { "reference": "fixed", "offset": 35.0 }
    });
    if let Some(t) = top {
        params["top_z"] = json!({ "reference": "fixed", "offset": t });
    }
    let added = c.ok("add_operation", json!({ "kind": "Face", "tool": "Mill", "source": "plate", "params": params }));
    let op = added["operation"].as_str().expect("op name").to_owned();
    let feats = c.ok("list_features", json!({ "model": "item", "kinds": ["faces"] }));
    let picks: Vec<_> = feats["faces"]
        .as_array()
        .expect("item faces")
        .iter()
        .map(|f| json!({ "model": "item", "id": f["id"].as_str().expect("face id") }))
        .collect();
    assert!(!picks.is_empty(), "the item has faces");
    c.ok("set_operation_do_not_touch", json!({ "operation": op, "clearance": 1.5, "picks": picks }));
    let generated = c.ok("generate", json!({ "name": op }));
    let ver = c.ok("verify", json!({ "name": op }));
    let ms = moves(&mut c, &dir, &op);
    let _ = std::fs::remove_dir_all(&dir);
    (generated, ver, ms)
}

/// The staged Face generates, verifies without an avoid hit, and cuts all
/// eight levels from Z 25 down to Cut Z 18.
fn faces_all_levels(tag: &str, item: &[Tri], tool: &str) {
    for top in [None, Some(26.0)] {
        let (generated, ver, ms) = staged_face(tag, item, tool, top);
        assert_eq!(generated["generated"][0]["status"], json!("ok"), "{tag} (Top Z {top:?}): {generated}");
        assert_eq!(ver["ok"], json!(true), "{tag} (Top Z {top:?}): {ver}");
        assert!(
            !ver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| f["kind"] == json!("avoid_hit"))),
            "{tag} (Top Z {top:?}) must have no avoid_hit finding: {ver}"
        );
        let mut zs: Vec<f64> = ms.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).collect();
        zs.sort_by(|a, b| b.total_cmp(a));
        zs.dedup();
        assert_eq!(zs, vec![25.0, 24.0, 23.0, 22.0, 21.0, 20.0, 19.0, 18.0], "{tag} (Top Z {top:?}) cuts each level");
    }
}

#[test]
fn a_staged_face_faces_beside_an_upright_round_pin() {
    faces_all_levels("pin", &pin_tris(24, 5.0, 25.0), "EM-0600-4FL");
}

#[test]
fn a_staged_face_faces_beside_a_turned_upright_box() {
    let item = box_tris([6.0, 6.0, 12.5], |p| turn([p[0], p[1], p[2] + 12.5], 2, 15.0));
    faces_all_levels("turned_box", &item, "EM-0600-4FL");
}

#[test]
fn a_staged_face_faces_beside_a_tilted_clamp() {
    let item = box_tris([10.0, 4.0, 3.0], |p| {
        let q = turn(turn(p, 0, 20.0), 1, 15.0);
        [q[0] + 20.0, q[1] + 15.0, q[2] + 19.0]
    });
    faces_all_levels("tilted_clamp", &item, "EM-0600-4FL");
}

#[test]
fn a_staged_face_faces_beside_a_tilted_clamp_far_outside_the_plate() {
    let item = box_tris([10.0, 4.0, 3.0], |p| {
        let q = turn(turn(p, 0, 20.0), 1, 15.0);
        [q[0] + 120.0, q[1], q[2] + 19.0]
    });
    faces_all_levels("far_clamp", &item, "EM-0600-4FL");
}
