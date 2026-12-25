//! A 2D Contour confined to a Limit boundary over the MCP tools: a plate
//! wider than the machine's travel, cut in two setups turned 180 degrees,
//! each setup's Contour on the plate's outline with a Limit drawn as a
//! closed DXF rectangle over its half and past the joint by the overlap.
//! `set_operation_area` takes `"mode": "limit"` and shows it back, the
//! Contour cuts only inside the Limit, and a Limit on a Pocket is refused
//! by name before anything reaches the History.
//!
//! Provenance: our own tests over our own tools; the DXF text is built
//! from the public ASCII DXF group conventions.
//!
//! Gate map: covers app::mcp (area), app::operation (contour_limit,
//! boundary, boundary_ctx, generate), motion machining2d (contour_limit).

use super::{tmp_dir, Client};
use camcraft_app::cl::MoveKind;
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use camcraft_app::operation::BoundaryMode;
use serde_json::{json, Value};

const HALF_X: f64 = 60.0;
const HALF_Y: f64 = 20.0;
const OVERLAP: f64 = 3.0;

/// A box as ASCII STL, centred on the origin in XY, z from 0.
fn write_plate_stl(path: &std::path::Path) {
    let v = |i: usize| -> [f64; 3] {
        [if i & 1 == 0 { -HALF_X } else { HALF_X }, if i & 2 == 0 { -HALF_Y } else { HALF_Y }, if i & 4 == 0 { 0.0 } else { 10.0 }]
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut s = String::from("solid plate\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for i in tri {
                let p = v(i);
                s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
            }
            s.push_str("  endloop\n endfacet\n");
        }
    }
    s.push_str("endsolid plate\n");
    std::fs::write(path, s).expect("write stl");
}

/// The two setups' Limits: west holds x <= OVERLAP, east x >= -OVERLAP.
fn write_limits_dxf(path: &std::path::Path) {
    let rect = |layer: &str, x0: f64, x1: f64| {
        format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x0}\n20\n-34\n10\n{x1}\n20\n-34\n10\n{x1}\n20\n34\n10\n{x0}\n20\n34\n")
    };
    let text = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{}0\nENDSEC\n0\nEOF\n",
        rect("west", -74.0, OVERLAP),
        rect("east", -OVERLAP, 74.0),
    );
    std::fs::write(path, text).expect("write dxf");
}

fn top_face(c: &mut Client) -> String {
    let f = c.ok("list_features", json!({ "model": "plate", "kinds": ["faces"] }));
    f["faces"]
        .as_array()
        .and_then(|fs| fs.iter().find(|fa| fa["bounds"]["min"][2] == json!(10.0) && fa["bounds"]["max"][2] == json!(10.0)))
        .and_then(|fa| fa["id"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| panic!("no top face: {f}"))
}

fn chain(c: &mut Client, layer: &str) -> String {
    let f = c.ok("list_features", json!({ "model": "limits" }));
    f["chains"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|ch| ch["layer"] == json!(layer))
        .and_then(|ch| ch["id"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| panic!("no chain on {layer}: {f}"))
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

#[test]
fn each_setup_contour_cuts_only_inside_its_limit_over_the_tools() {
    let dir = tmp_dir("contour-limit");
    let (stl, dxf) = (dir.join("plate.stl"), dir.join("limits.dxf"));
    write_plate_stl(&stl);
    write_limits_dxf(&dxf);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 150.0, "dy": 70.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("import_dxf", json!({ "path": dxf.display().to_string(), "name": "limits" }));
    // Put the drawing's origin on the plate's centre, so its x is the plate's x.
    let job = c.ok("get_job", json!({}));
    let p = &job["profiles"][0];
    let (ox, oy) = (num(&p["origin"][0]), num(&p["origin"][1]));
    let (px, py) = (num(&p["placement"]["x"]), num(&p["placement"]["y"]));
    let moved = c.ok("move_dxf_profile", json!({ "name": "limits", "position": [px - ox, py - oy] }));
    assert!(num(&moved["origin"][0]).abs() < 1e-9 && num(&moved["origin"][1]).abs() < 1e-9, "{moved}");

    let face = top_face(&mut c);
    for (op, layer, sign) in [("West", "west", -1.0), ("East", "east", 1.0)] {
        c.ok("add_operation", json!({ "kind": "2D Contour", "tool": "EM-0400-2FL", "name": op }));
        c.ok("set_operation_geometry", json!({ "operation": op, "picks": [{ "model": "plate", "id": face }] }));
        let limit = json!({ "extra": [{ "mode": "limit", "picks": [{ "model": "limits", "id": chain(&mut c, layer) }] }] });
        let shown = c.ok("set_operation_area", json!({ "operation": op, "area": limit }));
        assert!(shown.to_string().contains("\"limit\""), "the area shows its Limit back: {shown}");
        let g = c.ok("generate", json!({ "name": op }));
        assert_eq!(g["generated"][0]["status"], json!("ok"), "{g}");
        let file = dir.join(format!("{op}.camproj"));
        c.ok("save_project", json!({ "path": file.display().to_string() }));
        let w = new_world();
        project::load(&w, &file).expect("load project");
        let e = model::find_by_name(&w, op).expect("op entity");
        // The project file keeps the mode: the reloaded operation still holds a Limit.
        let area = model::operation_of(&w, &e).expect("operation").area;
        assert!(area.extra.iter().any(|b| b.mode == BoundaryMode::Limit), "{op}: the Limit survives a reload: {area:?}");
        let path = model::toolpath_of(&w, &e).expect("cached toolpath").path;
        let xs: Vec<f64> = path
            .moves
            .iter()
            .filter(|m| matches!(m.kind, MoveKind::Feed | MoveKind::Plunge))
            .flat_map(|m| [m.from.x, m.to.x])
            .collect();
        assert!(!xs.is_empty(), "{op}: the half is cut");
        // Default leads may reach past the cut end; never the far end of the plate.
        assert!(xs.iter().all(|x| sign * x >= -HALF_X / 2.0), "{op}: a cut reaches the other half: {xs:?}");
        let far = xs.iter().map(|x| sign * x).fold(f64::NEG_INFINITY, f64::max);
        assert!(far > HALF_X, "{op}: its own end of the plate is cut round ({far})");
        assert!(path.notes.iter().any(|n| n.contains("Limit boundary")), "{op}: {:?}", path.notes);
    }

    c.ok("add_operation", json!({ "kind": "2D Pocket", "tool": "EM-0400-2FL", "name": "Pocket" }));
    c.ok("set_operation_geometry", json!({ "operation": "Pocket", "picks": [{ "model": "plate", "id": face }] }));
    let limit = json!({ "extra": [{ "mode": "limit", "picks": [{ "model": "limits", "id": chain(&mut c, "west") }] }] });
    let why = c.refused("set_operation_area", json!({ "operation": "Pocket", "area": limit }));
    assert!(why.contains("a Limit boundary trims the rings a 2D Contour rides"), "a Limit on a Pocket is refused by name: {why}");
    std::fs::remove_dir_all(&dir).expect("remove fixture");
}
