//! #7910: a new milling Face cuts from the stock top down to the part
//! top, in steps, with nothing set by hand. The layer over the part comes
//! off, no cut goes under the part top, and no level bites deeper than
//! the seeded stepdown. A document with no part keeps the stock top.
//!
//! Gate map (#7910): covers app::operation (seed, kinds, generate, air_law),
//! app::commands::ChangeOperationKind, app::mcp (edit), app::project.
//! Provenance: the maintainer's decision on the issue; self-made blocks.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, ChangeOperationKind, CreateOperation, GenerateOperation, History, ImportModel, SetStock, SetUnits,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::mcp::Server;
use camcraft_app::operation::{
    self, FACE_AIR_NOTE, FACING_STEPDOWN, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpStatus, OpType, SrcRef, Tilt,
};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::Columns;
use camcraft_app::tools::catalog;
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use flecs_ecs::prelude::World;
use serde_json::json;

const TOOL: &str = "EM-0600-4FL";
const PART_TOP: f64 = 20.0;
/// Half the plan size of the part and of the stock.
const PART: f64 = 15.0;
const STOCK: f64 = 20.0;

/// A box stock (Z 0 to `stock_top`), one 6 mm end mill, and a part that
/// stands from Z 0 to each of `parts`, side by side in X.
fn block(stock_top: f64, parts: &[f64]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 2.0 * STOCK, dy: 2.0 * STOCK, dz: stock_top };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let (_, tool) = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let w = 2.0 * PART / parts.len().max(1) as f64;
    for (i, top) in parts.iter().enumerate() {
        let x = -PART + w * i as f64;
        let part = cube(Point3::new(x, -PART, 0.0), Point3::new(x + w, PART, *top));
        h.execute(&world, ImportModel::from_mesh(&format!("part{i}"), part));
    }
    (world, h)
}

/// The params of a new Face, as the ribbon and MCP seed them.
fn seeded(world: &World) -> OpParams {
    let mut params = operation::seed_params(OpType::Face.ordinal());
    let e = model::find_by_name(world, TOOL).expect("tool entity");
    operation::seed_for_tool(world, &mut params, &model::tool_of(world, &e).expect("tool"));
    params
}

fn plane(params: &OpParams) -> (Height, Option<Height>, Option<f64>) {
    let OpParams::Face { cut_z, top_z, stepdown, .. } = params else { panic!("a Face: {params:?}") };
    (*cut_z, *top_z, *stepdown)
}

fn add(world: &World, h: &mut History, name: &str, src: SrcRef, params: OpParams) {
    h.execute(world, CreateOperation::new(world, name, TOOL, src, params).expect("create the Face"));
}

fn generate(world: &World, h: &mut History, name: &str) -> Toolpath {
    h.execute(world, GenerateOperation::new(world, name).expect("generate the Face"));
    let e = model::find_by_name(world, name).expect("op");
    model::toolpath_of(world, &e).expect("path")
}

/// The Z of each row level, in the order cut, each one time.
fn levels(tp: &Toolpath) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for m in tp.path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z) {
        if out.last() != Some(&m.to.z) {
            out.push(m.to.z);
        }
    }
    out
}

/// Every move that is not a rapid, and every rapid, stays at or over `z`.
fn lowest(tp: &Toolpath) -> f64 {
    tp.path.moves.iter().flat_map(|m| [m.from.z, m.to.z]).fold(f64::INFINITY, f64::min)
}

/// The lowest and the highest stock left over the part, by simulation:
/// the stock that an operation after `name` finds.
fn left_over_the_part(world: &World, h: &mut History) -> (f64, f64) {
    let next = seeded(world);
    add(world, h, "After", SrcRef::Stock, next);
    let prior = camcraft_app::rest::prior_state(world, "After", None, 1.0).expect("the stock after the Face");
    let grid = prior.grid.expect("a stock grid");
    let cols = Columns::of_grid(&grid);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (ix, iy) in (0..cols.nx()).flat_map(|x| (0..cols.ny()).map(move |y| (x, y))) {
        let c = cols.center(ix, iy);
        if c.x.abs() < PART && c.y.abs() < PART {
            lo = lo.min(cols.top_at(ix, iy));
            hi = hi.max(cols.top_at(ix, iy));
        }
    }
    (lo, hi)
}

#[test]
fn a_default_face_takes_the_layer_over_the_part_in_steps_and_leaves_the_part() {
    for over in [2.0, 20.0] {
        let (world, mut h) = block(PART_TOP + over, &[PART_TOP]);
        let params = seeded(&world);
        assert_eq!(plane(&params), (Height::of(HeightReference::TopOfModel, 0.0), None, Some(FACING_STEPDOWN)));
        add(&world, &mut h, "Face1", SrcRef::Stock, params);
        let tp = generate(&world, &mut h, "Face1");
        let want: Vec<f64> = (1..=(over / FACING_STEPDOWN) as usize)
            .map(|k| PART_TOP + over - FACING_STEPDOWN * k as f64)
            .collect();
        assert_eq!(levels(&tp), want, "{over} mm over the part: each level one stepdown under the last");
        assert_eq!(want.last(), Some(&PART_TOP));
        assert_eq!(lowest(&tp), PART_TOP, "no move goes under the part top");
        assert!(tp.path.notes.iter().all(|n| n != FACE_AIR_NOTE), "{:?}", tp.path.notes);
        assert!(tp.warnings.is_empty(), "{:?}", tp.warnings);
        let e = model::find_by_name(&world, "Face1").expect("op");
        assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
        let (lo, hi) = left_over_the_part(&world, &mut h);
        assert!((lo - PART_TOP).abs() < 1e-3 && (hi - PART_TOP).abs() < 1e-3, "{over} mm over: the stock left is {lo}..{hi}");
    }
}

#[test]
fn a_layer_that_is_no_whole_number_of_steps_ends_on_the_part_top() {
    let (world, mut h) = block(PART_TOP + 1.2, &[PART_TOP]);
    let params = seeded(&world);
    add(&world, &mut h, "Face1", SrcRef::Stock, params);
    let z = levels(&generate(&world, &mut h, "Face1"));
    assert_eq!((z.len(), z.last()), (3, Some(&PART_TOP)), "{z:?}");
    let from = std::iter::once(PART_TOP + 1.2).chain(z.iter().copied());
    assert!(from.zip(&z).all(|(a, b)| a - b <= FACING_STEPDOWN + 1e-9), "{z:?}");
}

/// #8211: the part top is read as f32, a little under the nominal size;
/// a stock stated in whole steps over it still generates, the last bite
/// takes that rest, and no move goes under the part top. The sizes the
/// review of #8200 measured as refused, and two that generated.
#[test]
fn a_default_face_over_common_stl_sizes_generates_to_the_part_top() {
    for (size, over) in [(12.7, 0.5), (12.7, 1.0), (12.7, 3.0), (19.05, 1.0), (25.4, 1.0), (50.8, 1.0), (6.35, 2.0), (20.1, 2.0), (31.75, 1.5)] {
        // The part top as an STL file holds it: the f32 nearest the size.
        let part = f64::from(size as f32);
        let (world, mut h) = block(size + over, &[part]);
        let params = seeded(&world);
        add(&world, &mut h, "Face1", SrcRef::Stock, params);
        let tp = generate(&world, &mut h, "Face1");
        let e = model::find_by_name(&world, "Face1").expect("op");
        assert_eq!(operation::status_of(&world, &e), OpStatus::Ok, "{size} + {over}");
        let z = levels(&tp);
        assert_eq!(z.len(), (over / FACING_STEPDOWN).round() as usize, "{size} + {over}: {z:?}");
        assert!((lowest(&tp) - part).abs() < 1e-5, "{size} + {over}: lowest {}", lowest(&tp));
        let from = std::iter::once(size + over).chain(z.iter().copied());
        assert!(from.zip(&z).all(|(a, b)| a - b <= FACING_STEPDOWN + 1e-5), "{size} + {over}: {z:?}");
    }
}

#[test]
fn a_document_with_no_part_keeps_the_stock_top_and_says_it_cuts_no_material() {
    let (world, mut h) = block(22.0, &[]);
    let params = seeded(&world);
    assert_eq!(plane(&params).0, Height::of(HeightReference::TopOfStock, 0.0));
    add(&world, &mut h, "Face1", SrcRef::Stock, params);
    let tp = generate(&world, &mut h, "Face1");
    assert_eq!((levels(&tp), lowest(&tp)), (vec![22.0], 22.0));
    assert!(tp.path.notes.iter().any(|n| n == FACE_AIR_NOTE), "{:?}", tp.path.notes);
}

#[test]
fn a_part_at_or_over_the_stock_top_is_never_cut() {
    for stock_top in [PART_TOP, PART_TOP - 3.0] {
        let (world, mut h) = block(stock_top, &[PART_TOP]);
        let params = seeded(&world);
        add(&world, &mut h, "Face1", SrcRef::Stock, params);
        let tp = generate(&world, &mut h, "Face1");
        assert_eq!((levels(&tp), lowest(&tp)), (vec![PART_TOP], PART_TOP), "stock top {stock_top}");
        assert!(tp.path.notes.iter().any(|n| n == FACE_AIR_NOTE), "stock top {stock_top}: {:?}", tp.path.notes);
    }
}

#[test]
fn the_highest_part_of_the_setup_sets_the_plane_for_every_source_and_pick() {
    let low = |src: SrcRef| {
        let (world, mut h) = block(22.0, &[12.0, PART_TOP]);
        let params = seeded(&world);
        add(&world, &mut h, "Face1", src, params);
        let e = model::find_by_name(&world, "Face1").expect("op");
        let op = model::operation_of(&world, &e).expect("op");
        assert_eq!(plane(&op.params).0, Height::of(HeightReference::TopOfModel, 0.0));
        lowest(&generate(&world, &mut h, "Face1"))
    };
    assert_eq!(low(SrcRef::Stock), PART_TOP);
    assert_eq!(low(SrcRef::Entity("part0".into())), PART_TOP, "the lower part beside the higher one");
    // The top of the lower part, picked: the pick bounds the area and names a
    // plane on the page (#6367); it does not move the default.
    let (world, _) = block(22.0, &[12.0, PART_TOP]);
    let e = model::find_by_name(&world, "part0").expect("part");
    let feats = model::features_of(&world, &e).expect("features");
    let height = |f: &camcraft_app::geometry::feature::Face| {
        f.loops.iter().flat_map(|l| l.verts.iter()).map(|&v| feats.verts[v as usize][2]).fold(f64::INFINITY, f64::min)
    };
    let top = feats.faces.iter().find(|f| height(f) == 12.0).expect("the top face").id;
    let pick = GeoSel { entity: "part0".into(), feature: FeatureSel::Face(top) };
    assert_eq!(low(SrcRef::Selection(vec![pick])), PART_TOP);
}

#[test]
fn a_tilted_default_face_steps_down_to_the_part_top_along_the_tool_axis() {
    for (a_deg, b_deg) in [(90.0, 0.0), (30.0, 20.0)] {
        let (world, mut h) = block(24.0, &[PART_TOP]);
        let t = Tilt { basis_version: 1, a_deg, b_deg, origin: [0.0; 3] };
        let f = t.frame().expect("frame");
        let mut params = seeded(&world);
        let OpParams::Face { tilt, .. } = &mut params else { panic!("Face") };
        *tilt = Some(t);
        add(&world, &mut h, "Face1", SrcRef::Stock, params);
        let tp = generate(&world, &mut h, "Face1");
        let corner_top = |half: f64, z: f64| {
            (0..8)
                .map(|i| Point3::new([-half, half][i & 1], [-half, half][(i >> 1) & 1], [0.0, z][i >> 2]))
                .map(|p| f.z_local(p))
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let (stock, part) = (corner_top(STOCK, 24.0), corner_top(PART, PART_TOP));
        assert!(stock - part > FACING_STEPDOWN, "the fixture has a layer to step through");
        // The path is in setup coordinates: read it along the tool axis.
        let rows = tp.path.moves.iter().filter(|m| m.kind == MoveKind::Feed);
        let mut z: Vec<f64> = rows.map(|m| (f.z_local(m.from), f.z_local(m.to))).filter(|(a, b)| (a - b).abs() < 1e-9).map(|(_, b)| b).collect();
        z.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let low = tp.path.moves.iter().map(|m| f.z_local(m.to)).fold(f64::INFINITY, f64::min);
        assert!((z.last().expect("levels") - part).abs() < 1e-9, "A{a_deg} B{b_deg}: ends on the part top {part}: {z:?}");
        assert!((low - part).abs() < 1e-9, "A{a_deg} B{b_deg}");
        let from = std::iter::once(stock).chain(z.iter().copied());
        assert!(from.zip(&z).all(|(a, b)| a > *b && a - b <= FACING_STEPDOWN + 1e-9), "A{a_deg} B{b_deg}: {stock} {z:?}");
    }
}

#[test]
fn an_inch_document_gets_the_same_face_in_mm() {
    // 1/8 inch of stock over the part.
    let (world, mut h) = block(PART_TOP + 3.175, &[PART_TOP]);
    let metric = seeded(&world);
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
    let params = seeded(&world);
    assert_eq!(params, metric);
    add(&world, &mut h, "Face1", SrcRef::Stock, params);
    let z = levels(&generate(&world, &mut h, "Face1"));
    assert_eq!((z.len(), z.last()), (7, Some(&PART_TOP)), "{z:?}");
}

#[test]
fn a_kind_changed_to_face_gets_the_new_default() {
    for (parts, want) in [(vec![PART_TOP], HeightReference::TopOfModel), (vec![], HeightReference::TopOfStock)] {
        let (world, mut h) = block(22.0, &parts);
        let e = model::find_by_name(&world, TOOL).expect("tool");
        let mut pocket = operation::seed_params(OpType::Pocket.ordinal());
        operation::seed_for_tool(&world, &mut pocket, &model::tool_of(&world, &e).expect("tool"));
        if let OpParams::Pocket { top_z, bottom_z, .. } = &mut pocket {
            (*top_z, *bottom_z) = (Height::fixed(22.0), Height::fixed(10.0));
        }
        add(&world, &mut h, "Op1", SrcRef::Stock, pocket);
        h.execute(&world, ChangeOperationKind::new(&world, "Op1", OpType::Face.ordinal()).expect("to Face"));
        let e = model::find_by_name(&world, "Op1").expect("op");
        let got = plane(&model::operation_of(&world, &e).expect("op").params);
        assert_eq!(got, (Height::of(want, 0.0), None, Some(FACING_STEPDOWN)));
    }
}

/// A saved Face at the stock top with no stepdown (the default of each
/// earlier version) keeps its numbers and its one level after it opens.
#[test]
fn a_saved_face_of_the_old_default_keeps_its_numbers_and_its_path() {
    let (world, mut h) = block(22.0, &[PART_TOP]);
    let mut old = seeded(&world);
    if let OpParams::Face { cut_z, stepdown, .. } = &mut old {
        (*cut_z, *stepdown) = (Height::of(HeightReference::TopOfStock, 0.0), None);
    }
    add(&world, &mut h, "Face1", SrcRef::Stock, old.clone());
    let before = generate(&world, &mut h, "Face1").path.moves;
    let text = project::save_text(&world).expect("save");
    assert!(!text.contains("\"stepdown\""), "the file states no stepdown, as an old file");
    let opened = new_world();
    let file = std::env::temp_dir().join(format!("camcraft-7910-old-{}.camproj", std::process::id()));
    std::fs::write(&file, &text).expect("write");
    project::load(&opened, &file).expect("open");
    let _ = std::fs::remove_file(&file);
    let e = model::find_by_name(&opened, "Face1").expect("op");
    assert_eq!(model::operation_of(&opened, &e).expect("op").params, old);
    assert_eq!(generate(&opened, &mut History::default(), "Face1").path.moves, before);
}

fn mcp(s: &mut Server, name: &str, args: serde_json::Value) -> serde_json::Value {
    let reply = s
        .handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }))
        .expect("an answer");
    assert_ne!(reply["result"]["isError"], json!(true), "{name}: {reply}");
    reply["result"]["structuredContent"].clone()
}

/// MCP (the scripts call the same tools) starts from the same numbers, and
/// a stated number still wins over the default.
#[test]
fn mcp_add_operation_gives_the_same_default_and_a_stated_number_wins() {
    let dir = std::env::temp_dir().join(format!("camcraft-7910-default-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let (world, mut h) = block(22.0, &[PART_TOP]);
    let want = seeded(&world);
    add(&world, &mut h, "Face1", SrcRef::Stock, want.clone());
    let file = dir.join("seed.camproj");
    std::fs::write(&file, project::save_text(&world).expect("save")).expect("write");
    let mut s = Server::new();
    mcp(&mut s, "open_project", json!({ "path": file.to_string_lossy() }));
    mcp(&mut s, "add_operation", json!({ "kind": "face", "tool": TOOL, "name": "Agent" }));
    let shown = |s: &mut Server, name: &str| {
        let job = mcp(s, "get_job", json!({}));
        let op = job["operations"].as_array().into_iter().flatten().find(|o| o["name"] == json!(name)).cloned();
        op.expect("the operation in the job")["params"].clone()
    };
    assert_eq!(shown(&mut s, "Agent"), shown(&mut s, "Face1"));
    let stated = json!({ "cut_z": { "reference": "top_of_stock", "offset": -1.0 }, "stepdown": null });
    mcp(&mut s, "add_operation", json!({ "kind": "face", "tool": TOOL, "name": "Stated", "params": stated }));
    let got = mcp(&mut s, "generate", json!({ "name": "Stated" }));
    let _ = std::fs::remove_dir_all(&dir);
    let p = shown(&mut s, "Stated").to_string();
    assert!(p.contains("top_of_stock") && !p.contains("\"stepdown\":0.5"), "{p}");
    assert_eq!(got["generated"][0]["status"], json!("ok"), "{got}");
}
