//! #6594 S2: `detect_holes` on the interface plate takes each hole centre
//! that a cylinder face answers from the B-rep: all 14 holes of the plate
//! do, and the M8 holes sit on the model's own axes (X 6.05701265953979 and
//! 38.0570126595398, Y 131, as the cylinder faces of the file give them),
//! and the readout says which source each centre took. The same facets as a mesh-only STL find
//! the same holes within the recognizer's fit limit, each from the mesh
//! fit, with the reason.
//! Provenance: our own pins; the interface plate is the repo's own fixture.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::{Path, PathBuf};

use super::Client;
use camcraft_app::commands::ImportModel;
use serde_json::{Value, json};

const PLATE: &str = "plate/interface_plate_y.step";
/// The X of the two M8 axes, as the plate's cylinder faces give them (mm).
const M8_X: [f64; 2] = [6.05701265953979, 38.0570126595398];

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(rel)
}

fn detect(path: &Path) -> Value {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": path.display().to_string(), "name": "part" }));
    c.ok("detect_holes", json!({ "model": "part" }))
}

/// Every hole of the readout as (x, y, diameter).
fn holes(d: &Value) -> Vec<(f64, f64, f64)> {
    let mut out = Vec::new();
    for g in d["groups"].as_array().into_iter().flatten() {
        for h in g["holes"].as_array().into_iter().flatten() {
            let n = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
            out.push((n(&h["xy"][0]), n(&h["xy"][1]), n(&h["diameter"])));
        }
    }
    out
}

/// A binary STL of the plate's own facets: the same mesh with no B-rep.
fn plate_as_stl() -> PathBuf {
    let import = ImportModel::new(&fixture(PLATE)).expect("the plate imports");
    let tris = &import.mesh().facets;
    let mut bytes = vec![0_u8; 80];
    bytes.extend_from_slice(&u32::try_from(tris.len()).expect("count").to_le_bytes());
    for t in tris.iter() {
        bytes.extend_from_slice(&[0_u8; 12]);
        for p in [t.a, t.b, t.c] {
            for v in [p.x, p.y, p.z] {
                bytes.extend_from_slice(&(v as f32).to_le_bytes());
            }
        }
        bytes.extend_from_slice(&[0_u8; 2]);
    }
    let dir = std::env::temp_dir().join(format!("camcraft-6594-s2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("plate.stl");
    std::fs::write(&path, bytes).expect("write the STL");
    path
}

#[test]
fn the_plate_takes_its_hole_centres_from_the_brep_and_a_mesh_copy_keeps_the_fit() {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture(PLATE).display().to_string(), "name": "part" }));
    let step = c.ok("detect_holes", json!({ "model": "part" }));
    let src = &step["centre_source"];
    eprintln!("centre_source of the plate: {src:#}");
    let found = holes(&step);
    assert_eq!(src["brep_face"].as_u64().zip(src["mesh_fit"].as_u64()).map(|(b, m)| b + m), u64::try_from(found.len()).ok(), "{src}");
    assert_eq!(found.len(), 14, "{found:?}");
    assert_eq!(src["brep_face"], json!(14), "every hole of the plate has its cylinder faces: {src}");
    assert_eq!(src["mesh_fit"], json!(0), "{src}");
    for x in M8_X {
        assert!(
            found.iter().any(|h| (h.0 - x).abs() < 1e-9 && (h.1 - 131.0).abs() < 1e-9),
            "an M8 hole on the model's axis at ({x}, 131): {found:?}"
        );
    }
    // An operation stores the centres it detects; its readout reads the stored ones.
    c.ok("add_tool", json!({ "catalog": "DR-0550" }));
    let made = c.ok("detect_holes", json!({ "model": "part", "create": [0] }));
    let op = made["created"][0]["operation"].as_str().unwrap_or_default().to_owned();
    assert!(!op.is_empty(), "{made}");
    let filled = c.ok("detect_holes", json!({ "name": op }));
    let n = filled["holes"].as_u64().filter(|n| *n > 0);
    assert!(n.is_some(), "{filled}");
    assert_eq!(filled["centre_source"]["brep_face"].as_u64(), n, "the stored centres are the faces': {filled}");
    // A moved part: the faces answer in the frame of its moved facets.
    c.ok("move_model", json!({ "name": "part", "position": [100.0, 50.0, 0.0] }));
    let moved = c.ok("detect_holes", json!({ "model": "part" }));
    assert_eq!(moved["centre_source"]["brep_face"], json!(14), "{}", moved["centre_source"]);
    let shifted = holes(&moved);
    assert!(
        shifted.iter().any(|h| (h.0 - (100.0 + M8_X[0])).abs() < 1e-9 && (h.1 - 181.0).abs() < 1e-9),
        "the M8 hole moves with the part: {shifted:?}"
    );
    let path = plate_as_stl();
    let stl = detect(&path);
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(&path));
    let fit = holes(&stl);
    assert_eq!(fit.len(), found.len(), "the same holes are found");
    for h in &found {
        assert!(
            fit.iter().any(|f| (f.0 - h.0).hypot(f.1 - h.1) <= 0.02 && (f.2 - h.2).abs() <= 0.04),
            "{h:?} has its mesh fit within the fit limit: {fit:?}"
        );
    }
    let src = &stl["centre_source"];
    assert_eq!(src["brep_face"], json!(0), "{src}");
    assert_eq!(src["mesh_fit"].as_u64(), u64::try_from(fit.len()).ok(), "{src}");
    assert_eq!(src["mesh_fit_reasons"], json!(["the model holds no B-rep face table"]), "{src}");
}
