//! The 2D Contour's stated tab positions through the app (#7882): set at
//! command creation and by `EditOperationParams` (undo restores the even
//! spacing), refused at the door by name where they cannot be taken (a
//! count that is not the number of positions, a start point beside them, a
//! tilted contour, another kind), the project file writing `picks.tabs`
//! only when set and reading it back (a file without it resaves byte for
//! byte), the stamp telling two positions apart, the MCP `edit_operation`
//! patch reaching them, and the generated path leaving each stated place
//! uncut on the levels under the tab top - or refusing a position off every
//! ring by name.
//!
//! Gate map (#7882): covers app::operation (pick_tabs, pick_kinds, params
//! digest), app::project (path_picks_dto), app::commands (CreateOperation,
//! EditOperationParams, GenerateOperation), app::mcp (edit),
//! motion::machining2d (contour_tab_at).

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::mcp::Server;
use camcraft_app::operation::{self, Height, HeightReference, OpParams, SrcRef, Tilt};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

/// A contour of the 60 x 40 box stock (centred on the origin, top at 10)
/// with `count` tabs and the stated positions `at`.
fn contour_op(count: u32, at: &[(f64, f64)]) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 10.0),
        retract_z: Height::of(HeightReference::TopOfStock, 5.0),
        top_z: Height::of(HeightReference::TopOfStock, 0.0),
        bottom_z: Height::of(HeightReference::TopOfStock, -6.0),
        stepdown: 3.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: count,
        tab_width: 4.0,
        tab_height: 2.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        tilt: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: PathPicks { start: Vec::new(), exit: Vec::new(), tabs: at.iter().map(|&(x, y)| PathPick::xy(Point2::new(x, y))).collect() },
    }
}

/// A 60 x 40 x 20 box stock (centred on the origin) and a 10 mm end mill.
fn job() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
    (world, h)
}

fn tabs_of(world: &World) -> Vec<Point2> {
    let e = model::find_by_name(world, "Op1").expect("op");
    model::operation_of(world, &e).expect("op").params.path_picks().tabs.iter().map(|k| k.xy).collect()
}

fn refused(r: Result<CreateOperation, impl std::fmt::Display>) -> String {
    match r {
        Ok(_) => panic!("refused at the door"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn the_door_refuses_what_cannot_be_taken_by_name() {
    let (world, _h) = job();
    let m = refused(CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, contour_op(3, &[(10.0, -20.0)])));
    assert!(m.contains("the tab count is 3 but 1 tab position(s) are stated"), "{m}");
    let mut started = contour_op(1, &[(10.0, -20.0)]);
    if let Some(p) = started.path_picks_mut() {
        p.start = vec![PathPick::xy(Point2::new(30.0, 0.0))];
    }
    let m = refused(CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, started));
    assert!(m.contains("a start point is not taken with stated tab positions yet"), "{m}");
    let mut tilted = contour_op(1, &[(10.0, -20.0)]);
    if let OpParams::Contour { tilt, .. } = &mut tilted {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0, 0.0, 0.0] });
    }
    let m = refused(CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, tilted));
    assert!(m.contains("tab position is not taken on a tilted (3+2) contour"), "{m}");
    let m = refused(CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, contour_op(1, &[(f64::NAN, 0.0)])));
    assert!(m.contains("a tab position must be finite"), "{m}");
    let mut with_z = contour_op(1, &[(10.0, -20.0)]);
    if let Some(p) = with_z.path_picks_mut() {
        p.tabs[0].z = Some(1.0);
    }
    let m = refused(CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, with_z));
    assert!(m.contains("a tab position is a model X/Y point"), "{m}");
}

#[test]
fn edit_sets_the_positions_and_undo_restores_the_even_spacing() {
    let (world, mut h) = job();
    h.execute(&world, CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, contour_op(2, &[])).expect("create"));
    let at = [(10.0, -20.0), (30.0, 5.0)];
    h.execute(&world, EditOperationParams::new(&world, "Op1", contour_op(2, &at)).expect("edit"));
    assert_eq!(tabs_of(&world), vec![Point2::new(10.0, -20.0), Point2::new(30.0, 5.0)]);
    h.undo(&world);
    assert!(tabs_of(&world).is_empty());
}

fn saved(world: &World, tag: &str) -> String {
    let path = std::env::temp_dir().join(format!("camcraft-tab-positions-{tag}-{}.camproj", std::process::id()));
    project::save(world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let _ = std::fs::remove_file(&path);
    text
}

fn reloaded(text: &str, tag: &str) -> World {
    let path = std::env::temp_dir().join(format!("camcraft-tab-positions-in-{tag}-{}.camproj", std::process::id()));
    std::fs::write(&path, text).expect("write");
    let back = new_world();
    project::load(&back, &path).expect("load");
    let _ = std::fs::remove_file(&path);
    back
}

#[test]
fn the_project_file_writes_the_positions_only_when_set_and_reads_them_back() {
    // Counted tabs: no `picks` key, and the file resaves byte for byte.
    let (world, mut h) = job();
    h.execute(&world, CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, contour_op(2, &[])).expect("create"));
    let text = saved(&world, "counted");
    assert!(!text.contains("\"picks\""), "no picks key for counted tabs");
    let v: Value = serde_json::from_str(&text).expect("json");
    assert_ne!(v["version"], json!(project::CONTOUR_TAB_PROJECT_VERSION), "counted tabs keep the version");
    assert_eq!(saved(&reloaded(&text, "counted"), "counted-again"), text, "an earlier file resaves unchanged");
    // Stated tabs: `picks.tabs`, read back to the same points.
    let (world, mut h) = job();
    h.execute(&world, CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, contour_op(2, &[(10.0, -20.0), (30.0, 5.0)])).expect("create"));
    let text = saved(&world, "stated");
    let v: Value = serde_json::from_str(&text).expect("json");
    // An older reader would drop the positions and lay the count evenly:
    // the file steps to v104 so that it refuses the file instead.
    assert_eq!(v["version"], json!(project::CONTOUR_TAB_PROJECT_VERSION), "stated positions step the file");
    let found = text.contains("\"tabs\"") && v.to_string().contains("\"tabs\":[[10.0,-20.0],[30.0,5.0]]");
    assert!(found, "picks.tabs written: {}", v.to_string().chars().take(400).collect::<String>());
    let back = reloaded(&text, "stated");
    assert_eq!(tabs_of(&back), vec![Point2::new(10.0, -20.0), Point2::new(30.0, 5.0)]);
    assert_eq!(saved(&back, "stated-again"), text);
}

#[test]
fn the_stamp_tells_two_positions_apart() {
    let (world, _h) = job();
    let stamp = |p: OpParams| operation::current_stamp(&world, "T", &SrcRef::Stock, &p, "X", None);
    let counted = stamp(contour_op(1, &[]));
    assert!(counted.is_some());
    assert_ne!(stamp(contour_op(1, &[(10.0, -20.0)])), counted);
    assert_ne!(stamp(contour_op(1, &[(10.0, -20.0)])), stamp(contour_op(1, &[(11.0, -20.0)])));
}

/// The nearest the feed moves at height `z` come to `q`.
fn reach_at(world: &World, z: f64, q: Point2) -> f64 {
    let e = model::find_by_name(world, "Op1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    let mut best = f64::INFINITY;
    for m in tp.path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9) {
        for (a, b) in m.chords(0.001) {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let ll = dx * dx + dy * dy;
            let t = if ll > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / ll).clamp(0.0, 1.0) } else { 0.0 };
            best = best.min((q.x - (a.x + t * dx)).hypot(q.y - (a.y + t * dy)));
        }
    }
    best
}

/// The highest and the lowest height of a level pass (feed at one height).
fn levels(world: &World) -> (f64, f64) {
    let e = model::find_by_name(world, "Op1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    let zs: Vec<f64> = tp.path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z && (m.from.x != m.to.x || m.from.y != m.to.y)).map(|m| m.to.z).collect();
    let lo = zs.iter().copied().fold(f64::INFINITY, f64::min);
    // The ride over a tab stands just over the tab top: not a level.
    let hi = zs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (hi, lo)
}

#[test]
fn the_generated_path_leaves_each_stated_place_uncut_under_the_tab_top() {
    let (world, mut h) = job();
    h.execute(&world, CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, contour_op(2, &[(10.0, -20.0), (30.0, 5.0)])).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate"));
    // The cut is 6 mm deep from the stock top in 3 mm steps, the tab 2 mm
    // tall: the first level (top - 3) is over the tab top, the last one
    // (top - 6) under it. The cutter-centre ring runs 5 mm off the walls.
    let (first, last) = levels(&world);
    assert!((first - last - 3.0).abs() < 1e-9, "levels {first} and {last}");
    let half = (4.0 + 10.0) / 2.0;
    for q in [Point2::new(10.0, -25.0), Point2::new(35.0, 5.0)] {
        assert!(reach_at(&world, last, q) >= half - 1e-6, "the bottom level leaves the tab at {q:?}");
        assert!(reach_at(&world, first, q) < 1e-6, "the level above the tab top cuts through {q:?}");
    }
    assert!(reach_at(&world, last, Point2::new(-10.0, 25.0)) < 1e-6, "no tab where none is stated");
}

/// A position is stated in the setup's frame, as the start pick is (#3326):
/// under a work offset turned 90 degrees it enters the turned generation
/// frame with the ring, and the tabs stand on the same walls.
#[test]
fn a_rotated_work_offset_reads_the_tab_positions_in_the_setup_frame() {
    use camcraft_app::commands::SetWcsOrigin;
    use camcraft_app::geometry::{Point3, quat_from_euler};
    use camcraft_app::schema::Location;

    let (world, mut h) = job();
    let placement = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_euler(0.0, 0.0, 90f64.to_radians()) };
    h.execute(&world, SetWcsOrigin::new(&world, placement).expect("yaw WCS"));
    h.execute(&world, CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, contour_op(2, &[(10.0, -20.0), (30.0, 5.0)])).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate"));
    let (_, last) = levels(&world);
    for q in [Point2::new(10.0, -25.0), Point2::new(35.0, 5.0)] {
        assert!(reach_at(&world, last, q) >= 7.0 - 1e-6, "the bottom level leaves the tab at {q:?}");
    }
    assert!(reach_at(&world, last, Point2::new(-10.0, 25.0)) < 1e-6, "no tab where none is stated");
}

#[test]
fn a_position_off_every_ring_is_refused_at_generate_by_name() {
    let (world, mut h) = job();
    h.execute(&world, CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, contour_op(1, &[(0.0, 0.0)])).expect("create"));
    let err = GenerateOperation::new(&world, "Op1").map(|_| ()).expect_err("refused").to_string();
    assert!(err.contains("tab 1 is") && err.contains("farther than"), "{err}");
}

/// The review's NIT on #7956: under a work offset turned 90 degrees the
/// kernel holds a position turned into the generation frame. The refusal
/// names the tab by its number and prints no point the user never typed.
#[test]
fn a_refusal_under_a_turned_work_offset_names_the_tab_not_a_turned_point() {
    use camcraft_app::commands::SetWcsOrigin;
    use camcraft_app::geometry::{Point3, quat_from_euler};
    use camcraft_app::schema::Location;

    let (world, mut h) = job();
    let placement = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_euler(0.0, 0.0, 90f64.to_radians()) };
    h.execute(&world, SetWcsOrigin::new(&world, placement).expect("yaw WCS"));
    h.execute(&world, CreateOperation::new(&world, "Op1", "T", SrcRef::Stock, contour_op(1, &[(5.0, 3.0)])).expect("create"));
    let err = GenerateOperation::new(&world, "Op1").map(|_| ()).expect_err("refused").to_string();
    assert!(err.contains("tab 1 is") && err.contains("farther than"), "{err}");
    assert!(!err.contains('('), "no coordinates in the refusal: {err}");
}

fn mcp(s: &mut Server, name: &str, args: Value) -> (bool, Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = s.handle(&msg).expect("an answer");
    let r = reply["result"].clone();
    (r["isError"] == json!(true), r)
}

#[test]
fn mcp_edit_operation_reaches_the_tab_positions() {
    let mut s = Server::new();
    assert!(!mcp(&mut s, "set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } })).0);
    assert!(!mcp(&mut s, "add_tool", json!({ "catalog": "EM-1000-4FL" })).0);
    assert!(!mcp(&mut s, "add_operation", json!({ "kind": "Contour", "tool": "EM-1000-4FL", "name": "C" })).0);
    let patch = json!({ "name": "C", "params": { "tab_count": 2, "picks": { "tabs": [[10.0, -20.0], [30.0, 5.0]] } } });
    let (err, r) = mcp(&mut s, "edit_operation", patch);
    assert!(!err && r.to_string().contains("\"tabs\""), "the patch is taken: {r}");
    // A count that is not the number of positions: refused in the door's words.
    let (err, r) = mcp(&mut s, "edit_operation", json!({ "name": "C", "params": { "tab_count": 3 } }));
    assert!(err && r.to_string().contains("the tab count is 3 but 2 tab position(s) are stated"), "{r}");
    // A Pocket does not take one.
    assert!(!mcp(&mut s, "add_operation", json!({ "kind": "Pocket", "tool": "EM-1000-4FL", "name": "P" })).0);
    let (err, r) = mcp(&mut s, "edit_operation", json!({ "name": "P", "params": { "picks": { "tabs": [[10.0, -20.0]] } } }));
    assert!(err && r.to_string().contains("taken by the 2D Contour only"), "{r}");
}
