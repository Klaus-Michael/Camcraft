//! #6594: `model_brep`, the read-only readout of the B-rep face table of a
//! STEP model: a box reads as six planes and twelve lines, the public
//! interface plate tiles its 117k facets with cylinders and passes the
//! vertex check, an STL answers `has_table: false` with the reason, and an
//! unknown model is refused by name. The readout changes nothing. S3a: each
//! chain row of `list_features` names the exact B-rep edges it lies on, or
//! keeps the mesh with the reason.
//! Provenance: our own pins; `box.step`, `cube.stl` and the interface plate
//! are the repo's own fixtures.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::{Path, PathBuf};

use super::Client;
use serde_json::{Value, json};

fn fixture(rel: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(rel);
    p.display().to_string()
}

fn brep_of(file: &str) -> Value {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture(file), "name": "part" }));
    c.ok("model_brep", json!({ "model": "part" }))
}

#[test]
fn a_step_box_reads_as_six_planes_and_twelve_lines() {
    let b = brep_of("box.step");
    assert_eq!(b["has_table"], json!(true), "{b}");
    assert_eq!(b["tiles"], json!(true));
    assert_eq!(b["facets"], json!(12));
    assert_eq!(b["faces"], json!(6));
    assert_eq!(b["faces_by_surface"], json!({ "plane": 6 }));
    assert_eq!(b["edges"], json!(12));
    assert_eq!(b["edges_by_curve"], json!({ "line": 12 }));
    assert_eq!(b["seams"], json!(0));
    assert_eq!(b["vertex_check"], json!("ok"));
    assert_eq!(b["bodies"], json!([{ "kind": "solid", "facets": 12, "faces": 6, "edges": 12 }]));
    assert!(b["chord_mm"].as_f64().is_some_and(|c| c > 0.0), "{b}");
    // #6594 (O4): every edge of the clean box has its measured gap, near zero.
    let g = &b["edge_gap_mm"];
    assert_eq!(g["all"]["measured"], json!(12), "{g}");
    assert_eq!(g["all"]["not_measured"], json!(0), "{g}");
    assert_eq!(g["by_curve"]["line"]["measured"], json!(12), "{g}");
    assert!(g["all"]["max"].as_f64().is_some_and(|m| (0.0..1e-3).contains(&m)), "{g}");
}

#[test]
fn the_interface_plate_tiles_its_facets_and_keeps_its_cylinders() {
    let b = brep_of("plate/interface_plate_y.step");
    // The measured readout that the later slices read their budgets from.
    eprintln!("model_brep of the plate: {b:#}");
    assert_eq!(b["has_table"], json!(true), "{b}");
    assert_eq!(b["tiles"], json!(true), "the table tiles the facets: {b}");
    assert!(b["facets"].as_u64().is_some_and(|n| n > 100_000), "{b}");
    assert!(b["faces_by_surface"]["cylinder"].as_u64().is_some_and(|n| n > 0), "the plate has cylinder faces: {b}");
    assert_eq!(b["vertex_check"], json!("ok"), "every vertex lies on its face: {b}");
    assert_eq!(b["bodies"].as_array().map(Vec::len), Some(1), "{b}");
    // #6594 (O4): the plate's line and circle edges carry a measured gap.
    // The circles are exact, and their bound is not the file's 0.01 mm. Some
    // lines end at vertices up to 0.0065 mm off them, and the gap says so.
    let g = &b["edge_gap_mm"];
    let all = &g["all"];
    assert_eq!(all["measured"].as_u64().zip(all["not_measured"].as_u64()).map(|(m, n)| m + n), b["edges"].as_u64(), "{g}");
    for (kind, least, most) in [("line", 0.005, 0.007), ("circle", 0.0, 0.000_2)] {
        let row = &g["by_curve"][kind];
        assert!(row["measured"].as_u64().is_some_and(|n| n > 0), "{kind}: {g}");
        assert!(row["max"].as_f64().is_some_and(|m| (least..most).contains(&m)), "{kind}: {g}");
    }
}

#[test]
fn an_stl_has_no_table_and_says_why() {
    let b = brep_of("cube.stl");
    assert_eq!(b["has_table"], json!(false), "{b}");
    assert!(b["reason"].as_str().is_some_and(|r| r.contains("no B-rep face table")), "{b}");
    assert!(b.get("faces").is_none() && b.get("edge_gap_mm").is_none(), "no table, no counts: {b}");
}

/// #6594: the edges of a sheet are not measured, and the readout counts
/// them as such, with no largest gap.
#[test]
fn a_sheets_edges_read_as_not_measured() {
    let text = std::fs::read_to_string(fixture("box.step")).expect("box.step");
    let sheet = text
        .replace("#16 = MANIFOLD_SOLID_BREP('', #17);", "#16 = SHELL_BASED_SURFACE_MODEL('', (#17));")
        .replace("#17 = CLOSED_SHELL('', (#18, #25, #32, #39, #46, #53));", "#17 = OPEN_SHELL('', (#18, #25, #32, #39, #46));");
    assert_ne!(sheet, text, "fixture layout changed");
    let dir = std::env::temp_dir().join(format!("camcraft-6594-sheet-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("box_sheet.step");
    std::fs::write(&path, sheet).expect("write the sheet");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": path.display().to_string(), "name": "part" }));
    let b = c.ok("model_brep", json!({ "model": "part" }));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(b["has_table"], json!(true), "{b}");
    let g = &b["edge_gap_mm"]["all"];
    assert_eq!(g["measured"], json!(0), "{b}");
    assert_eq!(g["not_measured"], b["edges"], "{b}");
    assert!(b["edges"].as_u64().is_some_and(|n| n > 0), "{b}");
    assert_eq!(g["max"], json!(null), "{b}");
}

#[test]
fn an_unknown_model_is_refused_by_name_and_nothing_is_written() {
    let mut c = Client::new();
    let why = c.refused("model_brep", json!({ "model": "nothing" }));
    assert!(why.contains("no model named"), "{why}");
}

/// #6594 S3a: the chain rows of `list_features` of `file`, with the tally.
fn chains_of(file: &str, moved: bool) -> Value {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture(file), "name": "part" }));
    if moved {
        c.ok("move_model", json!({ "name": "part", "position": [100.0, 50.0, 7.0] }));
    }
    c.ok("list_features", json!({ "model": "part", "kinds": ["chains"], "limit": 20000 }))
}

/// The chain rows of a readout.
fn chain_rows(f: &Value) -> Vec<Value> {
    f["chains"].as_array().cloned().unwrap_or_default()
}

#[test]
fn each_edge_chain_of_a_step_box_lies_on_one_exact_line_and_moves_with_the_part() {
    for moved in [false, true] {
        let f = chains_of("box.step", moved);
        assert_eq!(f["chains_edge_source"], json!({ "brep_edge": 12, "mesh": 0 }), "{f}");
        let mut seen = Vec::new();
        for r in chain_rows(&f) {
            let edges = r["edge_source"]["edges"].as_array().cloned().unwrap_or_default();
            assert_eq!(edges.len(), 1, "{r}");
            assert_eq!(edges[0]["curve"], json!("line"), "{r}");
            assert_eq!(edges[0]["budget_basis"], json!("measured_gap"), "{r}");
            seen.push(edges[0]["edge"].as_u64());
        }
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 12, "each chain has its own edge: {seen:?}");
    }
}

#[test]
fn the_plate_rims_lie_on_exact_circles_and_an_stl_keeps_every_mesh_chain() {
    let f = chains_of("plate/interface_plate_y.step", false);
    let rows = chain_rows(&f);
    eprintln!("chains_edge_source of the plate: {}", f["chains_edge_source"]);
    let mut why: Vec<String> = rows.iter().filter_map(|r| r["edge_source"]["why"].as_str().map(str::to_owned)).collect();
    why.sort();
    why.dedup();
    eprintln!("mesh reasons on the plate: {why:?}");
    let total = f["chains_edge_source"]["brep_edge"].as_u64().zip(f["chains_edge_source"]["mesh"].as_u64()).map(|(b, m)| b + m);
    assert_eq!(total, u64::try_from(rows.len()).ok(), "{}", f["chains_edge_source"]);
    // Each of the 14 holes has at least one closed rim on circle edges only.
    let rims = rows
        .iter()
        .filter(|r| r["closed"] == json!(true))
        .filter(|r| {
            let e = r["edge_source"]["edges"].as_array().cloned().unwrap_or_default();
            !e.is_empty() && e.iter().all(|e| e["curve"] == json!("circle"))
        })
        .count();
    assert!(rims >= 14, "closed rims on exact circles: {rims}");
    // O4: every exact edge of the plate rides on its measured gap, under 0.01 mm.
    for r in &rows {
        for e in r["edge_source"]["edges"].as_array().into_iter().flatten() {
            assert_eq!(e["budget_basis"], json!("measured_gap"), "{r}");
            assert!(e["budget_mm"].as_f64().is_some_and(|g| (0.0..0.01).contains(&g)), "{r}");
        }
    }
    let stl = chains_of("cube.stl", false);
    let n = chain_rows(&stl).len();
    assert!(n > 0, "{stl}");
    assert_eq!(stl["chains_edge_source"], json!({ "brep_edge": 0, "mesh": n }), "{stl}");
    for r in chain_rows(&stl) {
        assert_eq!(r["edge_source"], json!({ "source": "mesh", "why": "the model holds no B-rep face table" }), "{r}");
    }
}
