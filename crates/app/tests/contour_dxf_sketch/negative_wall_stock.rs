//! #7434: a 2D Contour takes a negative wall stock to leave - the tool cuts
//! past the drawn chain by that value and leaves an undersize wall (a slip
//! fit, a known deflection). The value must leave the tool a positive
//! offset: minus the tool radius or less is refused by name. The repro of
//! the issue over MCP: a 50 x 30 mm drawn rectangle cut Outside (and a
//! hole cut Inside) with a 4 mm end mill, generated, verified and posted.
//! Gate map: covers app::mcp (tools, edit, post_tools), app::operation
//! (types sane, contour_sketch, generate), motion::machining2d (contour,
//! contour_params, contour_comp).
//! Provenance: synthetic ASCII DXF fixtures and planar geometry.

use serde_json::{json, Map, Value};

use super::{drawing, rect, sheet_client, stock_height, tmp_dir, write_dxf, Client, TOOL};

/// The radius of [`TOOL`], in mm.
const R: f64 = 2.0;

/// Contour heights over the 10 mm sheet: 5 mm deep in one level.
fn contour_params(side: &str, stock_to_leave: f64) -> Map<String, Value> {
    let mut p = Map::new();
    p.insert("clearance_z".into(), stock_height(10.0));
    p.insert("top_z".into(), stock_height(0.0));
    p.insert("bottom_z".into(), stock_height(-5.0));
    p.insert("stepdown".into(), json!(5.0));
    p.insert("side".into(), json!(side));
    p.insert("stock_to_leave".into(), json!(stock_to_leave));
    p
}

/// The XY end points of the posted feed moves (G1, G2, G3) at the lowest
/// feed level, read back from the NC text.
fn floor_points(nc: &str) -> Vec<(f64, f64)> {
    let (mut g, mut x, mut y, mut z) = (0_u8, 0.0, 0.0, f64::INFINITY);
    let mut pts = Vec::new();
    for line in nc.lines() {
        let line = line.split(['(', ';']).next().unwrap_or_default();
        let mut moved = false;
        for word in line.split_whitespace() {
            let (letter, value) = word.split_at(1);
            let Ok(v) = value.parse::<f64>() else { continue };
            match letter {
                "G" if v <= 3.0 && v.fract() == 0.0 => g = v as u8,
                "X" => (x, moved) = (v, true),
                "Y" => (y, moved) = (v, true),
                "Z" => (z, moved) = (v, true),
                _ => {}
            }
        }
        if moved && g >= 1 {
            pts.push((x, y, z));
        }
    }
    let low = pts.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    pts.into_iter().filter(|p| (p.2 - low).abs() < 1e-6).map(|p| (p.0, p.1)).collect()
}

/// The distance of a point from the boundary of the axis-aligned box.
fn to_box(p: (f64, f64), (x0, x1, y0, y1): (f64, f64, f64, f64)) -> f64 {
    let dx = (x0 - p.0).max(p.0 - x1).max(0.0);
    let dy = (y0 - p.1).max(p.1 - y1).max(0.0);
    let outside = dx.hypot(dy);
    if outside > 0.0 {
        return outside;
    }
    (p.0 - x0).min(x1 - p.0).min(p.1 - y0).min(y1 - p.1)
}

/// The drawn chain of a one-rectangle drawing imported over MCP.
fn job(tag: &str, b: (f64, f64, f64, f64)) -> (std::path::PathBuf, Client) {
    let dir = tmp_dir(tag);
    let mut c = sheet_client();
    let file = write_dxf(&dir, "part.dxf", &drawing(&[rect("cut", b.0, b.1, b.2, b.3)]));
    c.ok("import_dxf", json!({ "path": file.display().to_string(), "name": "part" }));
    (dir, c)
}

/// Generate, verify and post the contour; the nearest posted floor point
/// to the drawn rectangle is the wall the tool centre walks.
fn wall_offset(tag: &str, side: &str, stock_to_leave: f64) -> f64 {
    let b = (0.0, 50.0, 0.0, 30.0);
    let (dir, mut c) = job(tag, b);
    let params = contour_params(side, stock_to_leave);
    c.ok("add_operation", json!({ "kind": "2D Contour", "tool": TOOL, "source": "part", "name": "Wall", "params": params }));
    let generated = c.ok("generate", json!({ "name": "Wall" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let report = c.ok("verify", json!({}));
    assert_eq!(report["ok"], json!(true), "stock to leave {stock_to_leave}: the contour passes verify: {report}");
    let nc = dir.join("wall.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let text = std::fs::read_to_string(&nc).expect("the posted NC file");
    let pts = floor_points(&text);
    assert!(pts.len() > 3, "the wall is posted at its floor: {text}");
    let _ = std::fs::remove_dir_all(&dir);
    pts.iter().map(|&p| to_box(p, b)).fold(f64::INFINITY, f64::min)
}

#[test]
fn a_negative_wall_stock_posts_an_undersize_outside_wall() {
    let zero = wall_offset("neg-wall-0", "outside", 0.0);
    assert!((zero - R).abs() < 1e-3, "0 mm: the tool centre runs one radius off the chain, got {zero}");
    let under = wall_offset("neg-wall-under", "outside", -0.05);
    assert!((under - (R - 0.05)).abs() < 1e-3, "-0.05 mm: the wall is 0.05 mm inside the 0 mm wall, got {under}");
    let over = wall_offset("neg-wall-over", "outside", 0.05);
    assert!((over - (R + 0.05)).abs() < 1e-3, "+0.05 mm keeps its wall, got {over}");
}

#[test]
fn a_negative_wall_stock_opens_an_inside_wall_past_the_chain() {
    let zero = wall_offset("neg-wall-in-0", "inside", 0.0);
    assert!((zero - R).abs() < 1e-3, "0 mm inside: one radius in from the chain, got {zero}");
    let under = wall_offset("neg-wall-in-under", "inside", -0.1);
    assert!((under - (R - 0.1)).abs() < 1e-3, "-0.1 mm inside: the hole opens 0.1 mm past the chain, got {under}");
}

#[test]
fn a_wall_stock_of_minus_the_tool_radius_or_less_is_refused_by_name() {
    let (dir, mut c) = job("neg-wall-refuse", (0.0, 50.0, 0.0, 30.0));
    c.ok("add_operation", json!({ "kind": "2D Contour", "tool": TOOL, "source": "part", "name": "Wall", "params": contour_params("outside", 0.0) }));
    for bad in [-R, -2.5] {
        let msg = c.refused("edit_operation", json!({ "name": "Wall", "params": { "stock_to_leave": bad } }));
        assert!(msg.contains("stock_to_leave"), "the refusal names the field: {msg}");
        assert!(msg.contains("tool radius"), "the refusal names the tool radius: {msg}");
    }
    let msg = c.refused("add_operation", json!({ "kind": "2D Contour", "tool": TOOL, "source": "part", "name": "Deep", "params": contour_params("outside", -3.0) }));
    assert!(msg.contains("stock_to_leave") && msg.contains("tool radius"), "{msg}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A 40 x 40 x 15 block from Z0 as an ASCII STL (the block of `mcp_vise`).
fn write_block_stl(path: &std::path::Path) {
    let v = |i: usize| [if i & 1 == 0 { -20.0 } else { 20.0 }, if i & 2 == 0 { -20.0 } else { 20.0 }, if i & 4 == 0 { 0.0 } else { 15.0 }];
    let mut s = String::from("solid block\n");
    for q in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for p in tri.map(v) {
                s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
            }
            s.push_str("  endloop\n endfacet\n");
        }
    }
    s.push_str("endsolid block\n");
    std::fs::write(path, s).expect("write stl");
}

/// A model's own walls are read by the gouge and depth laws at 0 or more:
/// a negative wall stock on a model source is refused by name when the
/// operation is made or edited, not cut into the part.
#[test]
fn a_negative_wall_stock_on_a_model_source_is_refused_by_name() {
    let dir = tmp_dir("neg-wall-model");
    let stl = dir.join("block.stl");
    write_block_stl(&stl);
    let mut c = sheet_client();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_operation", json!({ "kind": "2D Contour", "tool": TOOL, "source": "block", "name": "Wall", "params": { "stock_to_leave": 0.0 } }));
    c.ok("generate", json!({ "name": "Wall" }));
    let msg = c.refused("edit_operation", json!({ "name": "Wall", "params": { "stock_to_leave": -0.05 } }));
    assert!(msg.contains("is cut on drawn chains only"), "{msg}");
    let add = json!({ "kind": "2D Contour", "tool": TOOL, "source": "block", "name": "Under", "params": { "stock_to_leave": -0.05 } });
    let msg = c.refused("add_operation", add);
    assert!(msg.contains("is cut on drawn chains only"), "{msg}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A fixed height, in mm.
fn at(z: f64) -> Value {
    json!({ "reference": "fixed", "offset": z })
}

/// The block of [`write_block_stl`] kept in a 60 x 60 x 20 stock, and a
/// drawn rectangle `b` imported as "drawn".
fn kept_block_job(tag: &str, b: (f64, f64, f64, f64)) -> (std::path::PathBuf, Client) {
    let dir = tmp_dir(tag);
    let stl = dir.join("block.stl");
    write_block_stl(&stl);
    let mut c = sheet_client();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    let file = write_dxf(&dir, "drawn.dxf", &drawing(&[rect("cut", b.0, b.1, b.2, b.3)]));
    c.ok("import_dxf", json!({ "path": file.display().to_string(), "name": "drawn" }));
    (dir, c)
}

/// Contour the drawn chain Outside from the block top (Z15) to `bottom`
/// at `leave`: the generate status and whether verify passes. `source`
/// None is the stock outline; `tilted` adds an A0 B0 index (an upright
/// 3+2 frame: Generate judges the kept part in the plane's frame).
fn over_the_block(c: &mut Client, name: &str, leave: f64, bottom: f64, source: Option<&str>, tilted: bool) -> (Value, bool) {
    let mut params = json!({ "side": "outside", "stock_to_leave": leave, "clearance_z": at(30.0), "top_z": at(15.0),
        "bottom_z": at(bottom), "stepdown": 5.0 });
    if tilted {
        params["tilt"] = json!({ "basis_version": 1, "a_deg": 0.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] });
    }
    let mut op = json!({ "kind": "2D Contour", "tool": TOOL, "name": name, "params": params });
    if let Some(src) = source {
        op["source"] = json!(src);
    }
    c.ok("add_operation", op);
    let generated = c.ok("generate", json!({ "name": name }));
    let ok = c.ok("verify", json!({}))["ok"] == json!(true);
    c.ok("delete_operation", json!({ "name": name }));
    (generated["generated"][0]["status"].clone(), ok)
}

/// A negative wall stock moves the wall off the drawn chain, never the
/// part: a 1 mm cut into a kept block's top is a gouge at -1.5 as at 0
/// (it read as `ok` when the kept-part law took the signed leave).
#[test]
fn a_negative_wall_stock_never_widens_the_kept_part_law() {
    let (dir, mut c) = kept_block_job("neg-wall-kept-floor", (-8.0, 8.0, -8.0, 8.0));
    for leave in [0.0, -1.5] {
        let (status, ok) = over_the_block(&mut c, "Floor", leave, 14.0, Some("drawn"), false);
        assert_eq!(status, json!("unsafe"), "leave {leave}: the floor gouge in the kept block is named");
        assert!(!ok, "leave {leave}: verify blocks the post");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// An undersize wall on a chain that is the kept block's own outline cuts
/// into the part: generate and verify both say so. At 0 both pass.
#[test]
fn an_undersize_wall_on_a_kept_part_is_blocked_by_generate_and_verify_alike() {
    let (dir, mut c) = kept_block_job("neg-wall-kept-wall", (-20.0, 20.0, -20.0, 20.0));
    assert_eq!(over_the_block(&mut c, "Wall", 0.0, 10.0, Some("drawn"), false), (json!("ok"), true), "at 0 the wall is the part's");
    let (status, ok) = over_the_block(&mut c, "Wall", -0.5, 10.0, Some("drawn"), false);
    assert_ne!(status, json!("ok"), "generate names the cut into the kept part");
    assert!(!ok, "and verify blocks the post");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A tilted (3+2) op is refused on a drawn chain, but the stock outline
/// takes one: with the stock cut to the kept block's own outline, an
/// undersize wall in the plane's frame is flagged as untilted (the kept
/// part is judged at 0 in that frame too). At 0 both pass.
#[test]
fn a_tilted_undersize_stock_wall_on_a_kept_part_is_flagged() {
    let (dir, mut c) = kept_block_job("neg-wall-tilted", (-8.0, 8.0, -8.0, 8.0));
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 20.0 } }));
    let msg = c.refused("add_operation", json!({ "kind": "2D Contour", "tool": TOOL, "source": "drawn", "name": "T",
        "params": { "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] } } }));
    assert!(msg.contains("3+2 tilted operation is not supported on DXF profile"), "{msg}");
    for tilted in [false, true] {
        assert_eq!(over_the_block(&mut c, "Outline", 0.0, 10.0, None, tilted), (json!("ok"), true), "3+2 {tilted}: at 0");
        let (status, ok) = over_the_block(&mut c, "Outline", -0.5, 10.0, None, tilted);
        assert_ne!(status, json!("ok"), "3+2 {tilted}: generate names the cut into the kept part");
        assert!(!ok, "3+2 {tilted}: verify blocks the post");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The stock outline takes an undersize wall: the floor ring of a Contour
/// on the stock shrinks by twice the allowance across.
#[test]
fn the_stock_outline_takes_an_undersize_wall() {
    let dir = tmp_dir("neg-wall-stock");
    let mut c = sheet_client();
    let mut width = Vec::new();
    for (k, leave) in [0.0, -0.05].into_iter().enumerate() {
        let name = format!("Stock{k}");
        let params = json!({ "side": "outside", "stock_to_leave": leave, "top_z": stock_height(0.0), "bottom_z": stock_height(-5.0),
            "stepdown": 5.0, "lead": "none" });
        c.ok("add_operation", json!({ "kind": "2D Contour", "tool": TOOL, "name": name, "params": params }));
        let generated = c.ok("generate", json!({ "name": name }));
        assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
        let nc = dir.join(format!("{name}.nc"));
        c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        let pts = floor_points(&std::fs::read_to_string(&nc).expect("posted NC"));
        let (lo, hi) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
        width.push(hi - lo);
        c.ok("delete_operation", json!({ "name": name }));
    }
    assert!((width[0] - width[1] - 0.1).abs() < 1e-3, "the wall moves 0.05 a side: {width:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A project file that holds a negative wall stock on the model source
/// (written past the commands) is refused at Generate, by name.
#[test]
fn a_file_with_a_negative_wall_stock_on_a_model_source_is_refused_at_generate() {
    let (dir, mut c) = kept_block_job("neg-wall-file", (-8.0, 8.0, -8.0, 8.0));
    c.ok("add_operation", json!({ "kind": "2D Contour", "tool": TOOL, "source": "block", "name": "Wall", "params": { "stock_to_leave": 0.0 } }));
    let file = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("saved")).expect("json");
    fn set_leave(v: &mut Value) -> usize {
        match v {
            Value::Object(m) => {
                let mut n = 0;
                if let Some(Value::Object(op)) = m.get_mut("contour") {
                    op.insert("stock_to_leave".into(), json!(-0.5));
                    n += 1;
                }
                n + m.values_mut().map(set_leave).sum::<usize>()
            }
            Value::Array(a) => a.iter_mut().map(set_leave).sum(),
            _ => 0,
        }
    }
    assert!(set_leave(&mut doc) >= 1, "the file holds the contour");
    std::fs::write(&file, serde_json::to_string(&doc).expect("json")).expect("write");
    c.ok("open_project", json!({ "path": file.display().to_string() }));
    let msg = c.refused("generate", json!({ "name": "Wall" }));
    assert!(msg.contains("is cut on drawn chains only"), "{msg}");
    let _ = std::fs::remove_dir_all(&dir);
}
