//! #7910: a Face whose cut plane is the stock top, over stock that stands
//! above the part. Every cut runs at the stock top and removes nothing;
//! the path must say so by name, not pass as OK. A Face that cuts
//! material gets no such note. (What a new Face cuts with nothing set is
//! in `operations/face_default.rs`.)
//!
//! Gate map: covers app::operation::air_law (the Face arm), through
//! app::operation::generate and the new-operation seed (`seed_params`,
//! `seed_for_tool`), and the MCP `generate` / `verify` answers.
//!
//! Provenance: the issue's own report, on a self-made block (an
//! analytic cube for the part, a box stock 2 mm over it).

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, HeightReference, OpParams, OpType, SrcRef, seed_for_tool, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

/// The stock top as the cut plane: the default until #7910 moved it to
/// the part top, and the plane of a Face saved before that.
const AT_STOCK_TOP: Height = Height { reference: HeightReference::TopOfStock, offset: 0.0 };
/// The words the note starts with (spelled here, so this pin compiles on
/// a base without the note).
const NOTE: &str = "Face cuts no material";
/// The part top and the stock top of the block.
const PART_TOP: f64 = 20.0;
const STOCK_TOP: f64 = 22.0;

/// A 30 x 30 part, top at Z 20, under a 40 x 40 box stock, top at Z 22,
/// with one 6 mm end mill.
fn block() -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: STOCK_TOP };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog");
    history.execute(&world, AddTool::new(&world, "mill", tool).expect("tool"));
    let part = cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, PART_TOP));
    history.execute(&world, ImportModel::from_mesh("part", part));
    (world, history)
}

/// A NEW Face, seeded as the ribbon and MCP `add_operation` seed it,
/// with its Cut Z replaced when `cut_z` is given; generated.
fn face(world: &World, history: &mut History, cut_z: Option<Height>) -> camcraft_app::schema::Toolpath {
    let mut params = seed_params(OpType::Face.ordinal());
    let e = model::find_by_name(world, "mill").expect("tool entity");
    let tool = model::tool_of(world, &e).expect("tool");
    seed_for_tool(world, &mut params, &tool);
    if let (Some(z), OpParams::Face { cut_z, .. }) = (cut_z, &mut params) {
        *cut_z = z;
    }
    history.execute(world, CreateOperation::new(world, "Face1", "mill", SrcRef::Stock, params).expect("face"));
    history.execute(world, GenerateOperation::new(world, "Face1").expect("face generation"));
    let e = model::find_by_name(world, "Face1").expect("op");
    model::toolpath_of(world, &e).expect("path")
}

/// The lowest Z of the cutting (non-rapid) moves, and the Z of every
/// level (a horizontal cutting move), in order, each Z once.
fn cut_range(tp: &camcraft_app::schema::Toolpath) -> (f64, Vec<f64>) {
    let cuts = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid);
    let lo = cuts.clone().flat_map(|m| [m.from.z, m.to.z]).fold(f64::INFINITY, f64::min);
    let mut levels: Vec<f64> = Vec::new();
    for m in cuts.filter(|m| (m.from.z - m.to.z).abs() < 1e-9) {
        if !levels.iter().any(|z| (z - m.to.z).abs() < 1e-9) {
            levels.push(m.to.z);
        }
    }
    (lo, levels)
}

#[test]
fn a_face_at_the_stock_top_over_a_lower_part_says_it_cuts_no_material() {
    let (world, mut history) = block();
    let tp = face(&world, &mut history, Some(AT_STOCK_TOP));
    let (lo, levels) = cut_range(&tp);
    eprintln!("#7910 Face at the stock top: lowest cut Z {lo:.4}, levels {levels:?}, {} moves, notes {:?}", tp.path.moves.len(), tp.path.notes);
    // The report: the one level stands at the stock top, so nothing is removed.
    assert!((lo - STOCK_TOP).abs() < 1e-9 && levels == vec![STOCK_TOP], "lowest Z {lo}, levels {levels:?}");
    let notes: Vec<&String> = tp.path.notes.iter().filter(|n| n.starts_with(NOTE)).collect();
    assert_eq!(notes.len(), 1, "the all-air Face names it once: {:?}", tp.path.notes);
}

#[test]
fn a_face_at_the_part_top_cuts_and_gets_no_air_note() {
    let (world, mut history) = block();
    // The new default (#7910): nothing set.
    let tp = face(&world, &mut history, None);
    let (lo, levels) = cut_range(&tp);
    assert!((lo - PART_TOP).abs() < 1e-9 && levels == vec![21.5, 21.0, 20.5, PART_TOP], "the Face cuts down to the part top: Z {lo}, {levels:?}");
    assert!(tp.path.notes.iter().all(|n| !n.starts_with(NOTE)), "{:?}", tp.path.notes);
}

#[test]
fn a_face_a_hair_under_the_stock_top_gets_no_air_note() {
    // 0.01 mm into the stock is a cut (a skim), not air.
    let (world, mut history) = block();
    let tp = face(&world, &mut history, Some(Height::of(HeightReference::TopOfStock, -0.01)));
    assert!(tp.path.notes.iter().all(|n| !n.starts_with(NOTE)), "{:?}", tp.path.notes);
}

#[test]
fn a_face_set_above_the_stock_top_keeps_its_plane_and_gets_the_note() {
    let (world, mut history) = block();
    let tp = face(&world, &mut history, Some(Height::fixed(STOCK_TOP + 1.0)));
    let (lo, levels) = cut_range(&tp);
    assert!((lo - (STOCK_TOP + 1.0)).abs() < 1e-9 && levels == vec![STOCK_TOP + 1.0], "lowest Z {lo}, levels {levels:?}");
    assert_eq!(tp.path.notes.iter().filter(|n| n.starts_with(NOTE)).count(), 1, "{:?}", tp.path.notes);
}

/// The block's part as an ASCII STL (the box of `block`), written by the
/// test so the fixture is the code.
fn part_stl() -> String {
    let v = |i: usize| [if i & 1 == 0 { -15.0 } else { 15.0 }, if i & 2 == 0 { -15.0 } else { 15.0 }, if i & 4 == 0 { 0.0 } else { PART_TOP }];
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut s = String::from("solid part\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str("facet normal 0 0 0\nouter loop\n");
            for p in tri.map(v) {
                s.push_str(&format!("vertex {} {} {}\n", p[0], p[1], p[2]));
            }
            s.push_str("endloop\nendfacet\n");
        }
    }
    s + "endsolid part\n"
}

/// One MCP call that must succeed: its structured answer.
fn mcp_ok(server: &mut camcraft_app::mcp::Server, id: i64, name: &str, args: serde_json::Value) -> serde_json::Value {
    let msg = serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("a request gets a response");
    assert_ne!(reply["result"]["isError"], serde_json::json!(true), "{name} refused: {reply}");
    reply["result"]["structuredContent"].clone()
}

/// The report's door: MCP `add_operation` with Cut Z at the stock top, then
/// `generate` and `verify`. Both answers carry the note on the Face.
#[test]
fn mcp_generate_and_verify_name_the_all_air_face() {
    use serde_json::json;
    let dir = std::env::temp_dir().join(format!("camcraft-7910-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("part.stl");
    std::fs::write(&path, part_stl()).expect("write the fixture");
    let mut s = camcraft_app::mcp::Server::new();
    mcp_ok(&mut s, 1, "import_model", json!({ "path": path.to_string_lossy() }));
    mcp_ok(&mut s, 2, "set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": STOCK_TOP } }));
    mcp_ok(&mut s, 3, "add_tool", json!({ "catalog": "EM-0600-4FL" }));
    mcp_ok(&mut s, 4, "add_operation", json!({ "kind": "face", "tool": "EM-0600-4FL", "name": "Face1", "params": { "cut_z": { "reference": "top_of_stock", "offset": 0.0 } } }));
    let generated = mcp_ok(&mut s, 5, "generate", json!({ "name": "Face1" }));
    let verified = mcp_ok(&mut s, 6, "verify", json!({}));
    let _ = std::fs::remove_dir_all(&dir);
    let noted = |row: &serde_json::Value| row["notes"].as_array().into_iter().flatten().any(|n| n.as_str().is_some_and(|n| n.starts_with(NOTE)));
    assert!(generated["generated"].as_array().into_iter().flatten().any(noted), "generate: {generated}");
    assert!(verified["operations"].as_array().into_iter().flatten().any(noted), "verify: {verified}");
}
