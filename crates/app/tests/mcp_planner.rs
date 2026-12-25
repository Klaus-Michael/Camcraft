//! #8180: the planner choice through MCP (`set_planner`), a script
//! (`cam.call("set_planner", ...)`) and the CLI (`process --planner`): a
//! 2D Contour that V2 plans reads `planner: "v2"` and `experimental: true`
//! and the post refuses it by name; a phase-1 kind that V2 does not plan is
//! refused by name; a new session is v1 and the project file has no
//! planner.
//!
//! Provenance: our own tests over our own tools.
//!
//! Gate map: covers app::mcp (planner_tools, job get_job planner fields,
//! live refusal), app::script (op_view planner fields, cam.call), app::cli
//! (process --planner), app::posting (planner_fields).

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::mcp::Server;
use camcraft_app::operation::planner_choice::planner_env_override;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, project, script};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;

const TOOL: &str = "EM-0600-4FL";
const FLOOR: f64 = 3.0;
const SIDES: usize = 64;

fn tmp(tag: &str, ext: &str) -> PathBuf {
    std::env::temp_dir().join(format!("camcraft-8180-{tag}-{}.{ext}", std::process::id()))
}

/// A 40x40x8 block with one blind round pocket (radius 15) down to [`FLOOR`].
fn block() -> Mesh {
    let at = |r: f64, i: usize, z: f64| {
        let a = std::f64::consts::TAU * (i % SIDES) as f64 / SIDES as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let outer = |i: usize, z: f64| {
        let p = at(1.0, i, z);
        let s = p.x.abs().max(p.y.abs());
        Point3::new(p.x * 20.0 / s, p.y * 20.0 / s, z)
    };
    let mut f = Vec::new();
    for i in 0..SIDES {
        let j = i + 1;
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        };
        quad(at(15.0, j, 8.0), at(15.0, i, 8.0), outer(i, 8.0), outer(j, 8.0));
        quad(at(15.0, i, 8.0), at(15.0, j, 8.0), at(15.0, j, FLOOR), at(15.0, i, FLOOR));
        quad(outer(j, 8.0), outer(i, 8.0), outer(i, 0.0), outer(j, 0.0));
        f.push(Triangle::new(Point3::new(0.0, 0.0, FLOOR), at(15.0, i, FLOOR), at(15.0, j, FLOOR)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), outer(j, 0.0), outer(i, 0.0)));
    }
    Mesh::from_facets(f)
}

/// The pocket roughed by a 2D Pocket ("Rough", generated under v1) and a
/// 2D Contour of its wall ("Wall", never generated), saved as a project.
fn project_file(tag: &str) -> PathBuf {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", block()));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
    let e = model::find_by_name(&world, "part").expect("part");
    let floor = model::features_of(&world, &e)
        .expect("features")
        .faces
        .iter()
        .find(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[2] > 0.5 && (fa.offset - FLOOR).abs() < 1e-6)
        .map(|fa| fa.id)
        .expect("the floor face");
    let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(floor) }]);
    let mut p = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, climb, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
        *retract_z = Some(Height::fixed(10.0));
        (*stepdown, *stock_to_leave, *stepover) = (5.0, 0.2, 2.0);
        *climb = false; // conventional, which V2 refuses (#7795): its v1 path stays current beside a V2 Contour
    }
    h.execute(&world, CreateOperation::new(&world, "Rough", TOOL, src.clone(), p).expect("rough"));
    h.execute(&world, GenerateOperation::new(&world, "Rough").expect("generate the roughing"));
    let mut p = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut p {
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(FLOOR), 5.0);
        (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
    }
    h.execute(&world, CreateOperation::new(&world, "Wall", TOOL, src, p).expect("contour"));
    let path = tmp(tag, "cc");
    project::save(&world, &path).expect("save");
    path
}

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        Self { server: Server::new(), next: 1 }
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": self.next, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = &reply["result"];
        let is_err = result["isError"] == json!(true);
        let body = if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() };
        (is_err, body)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let (err, body) = self.call(name, args);
        assert!(err, "{name} should have refused, got {body}");
        body.as_str().unwrap_or_default().to_owned()
    }

    fn op(&mut self, name: &str) -> Value {
        let job = self.ok("get_job", json!({}));
        let ops = job["operations"].as_array().expect("operations").clone();
        ops.into_iter().find(|o| o["key"] == json!(name)).expect("the op in get_job")
    }
}

#[test]
fn a_v2_contour_over_mcp_says_v2_and_experimental_and_the_post_refuses_it() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let proj = project_file("mcp");
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": proj.display().to_string() }));
    let set = c.ok("set_planner", json!({ "planner": "v2" }));
    assert_eq!((&set["planner"], &set["in_force"], &set["override"]), (&json!("v2"), &json!("v2"), &Value::Null), "{set}");
    let made = c.ok("generate", json!({ "name": "Wall" }));
    let row = &made["generated"][0];
    assert_eq!((&row["planner"], &row["experimental"]), (&json!("v2"), &json!(true)), "{made}");
    let wall = c.op("Wall");
    assert_eq!((&wall["planner"], &wall["experimental"]), (&json!("v2"), &json!(true)), "{wall}");
    let rough = c.op("Rough");
    assert_eq!((&rough["planner"], &rough["experimental"]), (&json!("v1"), &json!(false)), "{rough}");
    let nc = tmp("mcp", "nc");
    let why = c.refused("post", json!({ "output": nc.display().to_string() }));
    assert!(why.contains("Wall") && why.contains("DEBUGGING V2 PATHS"), "{why}");
    assert!(!nc.exists(), "no program is written");
    // V2 plans a climb 2D Pocket only (#7795): this one is refused by name; no path is answered.
    let why = c.refused("generate", json!({ "name": "Rough" }));
    assert!(why.contains("V2 pocket does not plan conventional milling") && why.contains("DEBUGGING V2 PATHS"), "{why}");
    let _ = std::fs::remove_file(&proj);
}

#[test]
fn a_new_session_is_v1_and_the_choice_is_not_in_the_project() {
    let mut c = Client::new();
    let a = tmp("save-a", "cc");
    let b = tmp("save-b", "cc");
    c.ok("save_project", json!({ "path": a.display().to_string() }));
    c.ok("set_planner", json!({ "planner": "v2" }));
    c.ok("save_project", json!({ "path": b.display().to_string() }));
    let (ta, tb) = (std::fs::read_to_string(&a).expect("a"), std::fs::read_to_string(&b).expect("b"));
    assert_eq!(ta, tb, "the choice is not in the project file");
    let set = Client::new().ok("set_planner", json!({ "planner": "v1" }));
    assert_eq!(set["planner"], json!("v1"));
    let why = c.refused("set_planner", json!({ "planner": "v3" }));
    assert!(why.contains("\"v1\" or \"v2\""), "{why}");
    let _ = (std::fs::remove_file(&a), std::fs::remove_file(&b));
}

#[test]
fn a_script_sets_the_planner_with_cam_call() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let proj = project_file("script");
    let load = format!("cam.load({});\n", json!(proj.display().to_string()));
    let v2 = script::run(&format!("{load}cam.call(\"set_planner\", {{\"planner\": \"v2\"}});\ncam.generate(\"Wall\");\nJSON.stringify(cam.operations())"));
    assert!(v2.ok, "{:?}", v2.errors);
    let text = v2.result.as_str().map_or_else(|| v2.result.to_string(), str::to_owned);
    assert!(text.contains("\"planner\":\"v2\"") && text.contains("\"experimental\":true"), "{text}");
    let v1 = script::run(&format!("{load}cam.generate(\"Wall\");\nJSON.stringify(cam.operations())"));
    assert!(v1.ok, "{:?}", v1.errors);
    let text = v1.result.as_str().map_or_else(|| v1.result.to_string(), str::to_owned);
    assert!(!text.contains("\"planner\":\"v2\"") && text.contains("\"planner\":\"v1\""), "a new run is v1: {text}");
    let _ = std::fs::remove_file(&proj);
}

#[test]
fn the_cli_process_lane_takes_the_planner() {
    let proj = project_file("cli");
    let nc = tmp("cli", "nc");
    let run = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_camcraft-cli")).env_remove("CAMCRAFT_PLANNER").args(args).output().expect("run");
    let p = proj.display().to_string();
    let o = nc.display().to_string();
    let bad = run(&["process", &p, "--planner", "v3"]);
    assert_eq!(bad.status.code(), Some(2), "a bad word is a usage error");
    let v1 = run(&["process", &p, "-o", &o]);
    assert_eq!(v1.status.code(), Some(0), "v1 posts: {}", String::from_utf8_lossy(&v1.stdout));
    let _ = std::fs::remove_file(&nc);
    let v2 = run(&["process", &p, "-o", &o, "--planner", "v2"]);
    let all = format!("{}{}", String::from_utf8_lossy(&v2.stdout), String::from_utf8_lossy(&v2.stderr));
    assert_eq!(v2.status.code(), Some(1), "v2 refuses: {all}");
    assert!(all.contains("DEBUGGING V2 PATHS"), "{all}");
    assert!(!nc.exists(), "no program under v2");
    let _ = std::fs::remove_file(&proj);
}

/// The live window refuses the tool by name: its Settings control owns the
/// choice, and the world keeps v1.
#[test]
fn the_live_window_refuses_set_planner_by_name() {
    let world = new_world();
    let mut history = History::default();
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "set_planner", "arguments": { "planner": "v2" } } });
    let a = camcraft_app::mcp::answer_live(&world, &mut history, None, &line.to_string());
    let reply: Value = serde_json::from_str(&a.reply.expect("reply")).expect("json");
    assert_eq!(reply["result"]["isError"], json!(true));
    let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned();
    assert!(text.contains("DEBUGGING V2 PATHS") && text.contains("Settings"), "{text}");
    assert!(!camcraft_app::operation::planner_choice::planner_choice(&world), "the world keeps v1");
}

/// #8181 review (SHOULD-FIX of #8233): the v1 stamp is the stamp of before.
/// A checked-in project with a stored 2D Contour path (the catalog's
/// contour-tabs) loads current under the default, with nothing generated:
/// a planner term written under v1 would make it Stale.
#[test]
fn a_saved_contour_of_the_catalog_loads_current_under_v1() {
    let world = new_world();
    let proj = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/catalog/2d/contour-tabs/contour-tabs.camproj");
    project::load(&world, &proj).expect("load contour-tabs");
    let ops = camcraft_app::setup::operation_order(&world);
    assert!(!ops.is_empty(), "the case has its operation");
    for (name, e) in ops {
        let op = model::operation_of(&world, &e).expect("op");
        assert_eq!(op.params.kind(), OpType::Contour, "{name}");
        assert_eq!(operation::status_of(&world, &e), operation::OpStatus::Ok, "{name}: the saved v1 path is current");
    }
}
