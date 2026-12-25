//! #7479 slice A: the tangential pass lead of Rotary Parallel and Rotary
//! Contour through the document.
//! - The file key is written only when the lead is set: an older file
//!   reads as off and resaves without it.
//! - MCP `add_operation` / `edit_operation` set, refuse and clear it
//!   (`null`).
//! - The door refuses a radius that is not above 0, by name.
//! - A generated Rotary Parallel takes its leads, says so in its notes,
//!   and verify finds nothing new against the program without them.
//!
//! Provenance: our own fixtures (a round bar laid along x).
//! Gate map (M4.4): covers app::project (the rotary twins' params DTO),
//! app::mcp (add, edit), app::operation (door, generate),
//! motion::multiaxis::rotary_lead_posed, sim::verify.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, RadialHeight, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

use serde_json::{json, Value};

const TAU: f64 = std::f64::consts::TAU;

// ---- the project file ---------------------------------------------

fn doc(kind: &str, extra: &str) -> String {
    format!(
        r#"{{
            "version": {},
            "entities": [
                {{"name": "T1", "translation": [0.0, 0.0, 0.0], "kind": "tool",
                  "tool": {{ "kind": "ball_nose", "diameter": 6.0, "corner_r": 3.0,
                    "flute_len": 15.0, "shank_d": 6.0, "shank_len": 40.0,
                    "holder_d": 44.0, "holder_len": 35.0,
                    "material_group": "general", "rpm": 9000.0, "feed": 1500.0}}}},
                {{"name": "R1", "translation": [0.0, 0.0, 0.0], "kind": "operation",
                 "operation": {{"tool": "T1", "src": "stock", "params": {{"{kind}": {{
                     "tolerance": 0.05,
                     "clearance_z": {{"reference": "fixed", "offset": 25.0}},
                     "top_z": {{"reference": "fixed", "offset": 10.0}},
                     "bottom_z": {{"reference": "fixed", "offset": -10.0}},
                     "feed": 500.0, "plunge_feed": 120.0, "climb": true,
                     "lead_deg": 0.0, "lag_deg": 0.0, "max_tilt_deg": 60.0{extra}}}}}}}}}
            ]
        }}"#,
        project::PROJECT_VERSION
    )
}

fn lead_of(text: &str) -> RotaryLead {
    let world = new_world();
    project::open(&world, text).expect("the rotary grammar must read");
    let e = model::find_by_name(&world, "R1").expect("op");
    match model::operation_of(&world, &e).expect("operation").params {
        OpParams::RotaryContour { pass_lead, .. } | OpParams::RotaryParallel { pass_lead, .. } => pass_lead,
        other => panic!("a rotary twin expected, got {other:?}"),
    }
}

fn resave(text: &str) -> String {
    let world = new_world();
    project::open(&world, text).expect("open");
    project::save_text(&world).expect("save")
}

#[test]
fn the_pass_lead_rides_the_file_only_when_set() {
    for kind in ["rotary_parallel", "rotary_contour"] {
        // An older file names no lead: off, and its resave writes none.
        let old = doc(kind, "");
        assert_eq!(lead_of(&old), RotaryLead::None);
        let saved = resave(&old);
        assert!(!saved.contains("pass_lead"), "{kind}: off writes no key: {saved}");
        assert_eq!(resave(&saved), saved, "{kind}: the resave is byte-identical");
        // A set lead is written and reads back.
        let set = doc(kind, r#", "pass_lead": {"tangential": {"radius": 1.5}}"#);
        assert_eq!(lead_of(&set), RotaryLead::Tangential { radius: 1.5 });
        let saved = resave(&set);
        assert!(saved.contains("\"pass_lead\""), "{kind}: {saved}");
        assert_eq!(lead_of(&saved), RotaryLead::Tangential { radius: 1.5 });
        // A 2D lead kind the rotary law does not plan is refused at parse.
        let world = new_world();
        let e = project::open(&world, &doc(kind, r#", "pass_lead": {"linear": {"length": 3.0}}"#))
            .expect_err("a linear rotary lead must not load");
        assert!(e.to_string().contains("linear"), "{kind}: {e}");
    }
}

#[test]
fn the_wrapped_catalog_project_resaves_without_a_lead_key() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/catalog/multiaxis/wrapped/wrapped.camproj");
    let text = std::fs::read_to_string(path).expect("the wrapped catalog case");
    let saved = resave(&text);
    assert!(!saved.contains("pass_lead"), "an op without a lead writes no key");
    assert_eq!(resave(&saved), saved);
}

// ---- MCP ----------------------------------------------------------

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = &reply["result"];
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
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
}

/// A round bar R 10 along x from 0 to 60, as ASCII STL.
fn bar_stl(dir: &std::path::Path) -> std::path::PathBuf {
    let mut s = String::from("solid part\n");
    for t in round_bar() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid part\n");
    let stl = dir.join("bar.stl");
    std::fs::write(&stl, s).expect("write stl");
    stl
}

#[test]
fn mcp_sets_refuses_and_clears_the_pass_lead() {
    let mut dir = std::env::temp_dir();
    dir.push(format!("camcraft-mcp-rotary-lead-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stl = bar_stl(&dir);
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 22.0, "dz": 22.0 } }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    for (kind, name) in [("rotary_parallel", "P1"), ("rotary_contour", "C1")] {
        // add_operation takes the key with the kind's other params.
        let add = c.ok(
            "add_operation",
            json!({ "kind": kind, "tool": "BN-0600", "name": name, "source": "bar",
                    "params": { "pass_lead": { "tangential": { "radius": 2.0 } } } }),
        );
        assert_eq!(add["operation"], json!(name), "{add}");
        let job = c.ok("get_job", json!({})).to_string();
        assert!(job.contains("\"pass_lead\":{\"tangential\":{\"radius\":2.0}}"), "{name}: {job}");
        // edit_operation changes the radius.
        let edit = c.ok("edit_operation", json!({ "name": name, "params": { "pass_lead": { "tangential": { "radius": 1.25 } } } }));
        assert!(edit["params"].to_string().contains("\"radius\":1.25"), "{edit}");
        // A kind the rotary lead does not plan is refused by its name.
        let why = c.refused("edit_operation", json!({ "name": name, "params": { "pass_lead": "perpendicular" } }));
        assert!(why.contains("unknown variant") && why.contains("perpendicular"), "{why}");
        // The door refuses a radius that is not above 0, by name.
        let why = c.refused("edit_operation", json!({ "name": name, "params": { "pass_lead": { "tangential": { "radius": 0.0 } } } }));
        assert!(why.contains("tangential lead radius must be a finite number above 0"), "{why}");
        // `null` clears it: the lead is off and the params carry no key.
        let edit = c.ok("edit_operation", json!({ "name": name, "params": { "pass_lead": null } }));
        assert!(!edit["params"].to_string().contains("pass_lead"), "{edit}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

// ---- generation ---------------------------------------------------

/// A closed round bar R 10 along +x from 0 to 60.
fn round_bar() -> Vec<Triangle> {
    let n = 64;
    let p = |x: f64, k: usize| {
        let th = TAU * k as f64 / n as f64;
        Point3::new(x, 10.0 * th.cos(), 10.0 * th.sin())
    };
    let mut t = Vec::new();
    for k in 0..n {
        t.push(Triangle::new(p(0.0, k), p(0.0, k + 1), p(60.0, k + 1)));
        t.push(Triangle::new(p(0.0, k), p(60.0, k + 1), p(60.0, k)));
        t.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), p(0.0, k + 1), p(0.0, k)));
        t.push(Triangle::new(Point3::new(60.0, 0.0, 0.0), p(60.0, k), p(60.0, k + 1)));
    }
    t
}

fn generated(lead: RotaryLead) -> Toolpath {
    generated_on(round_bar(), lead, 0.0, None)
}

/// A bar along +x: R 6 up to x = 40, then a square shoulder out to R 10.
fn shouldered_bar() -> Vec<Triangle> {
    let n = 64;
    let p = |(x, r): (f64, f64), k: usize| {
        let th = TAU * k as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let profile = [(0.0, 0.0), (0.0, 6.0), (40.0, 6.0), (40.0, 10.0), (60.0, 10.0), (60.0, 0.0)];
    let mut t = Vec::new();
    for k in 0..n {
        for w in profile.windows(2) {
            t.push(Triangle::new(p(w[0], k), p(w[0], k + 1), p(w[1], k + 1)));
            t.push(Triangle::new(p(w[0], k), p(w[1], k + 1), p(w[1], k)));
        }
    }
    t.retain(|f| (f.b - f.a).cross(f.c - f.a).dot((f.b - f.a).cross(f.c - f.a)) > 1e-18);
    t
}

/// Rotary Parallel on `bar` with `lead`, `leave` mm of stock to leave and
/// the radial band `band` (bottom, top), generated through the document.
fn generated_on(bar: Vec<Triangle>, lead: RotaryLead, leave: f64, band: Option<(f64, f64)>) -> Toolpath {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 20.4, height: 60.0 }, loc).expect("bar stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar)));
    let op = OpParams::RotaryParallel {
        pass_lead: lead,
        tolerance: 0.1,
        chord_tolerance: None,
        stepover: Some(3.0),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.2),
        bottom_z: Height::fixed(-10.2),
        clearance_r: band.map(|_| RadialHeight::absolute(25.0)),
        retract_r: None,
        top_r: band.map(|b| RadialHeight::absolute(b.1)),
        bottom_r: band.map(|b| RadialHeight::absolute(b.0)),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        picks: Default::default(),
        stock_to_leave: leave,
        stepdown: None,
        max_passes: None,
    };
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", SrcRef::Entity("bar".into()), op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = model::find_by_name(&world, "OP").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    model::toolpath_of(&world, &e).expect("cached")
}

#[test]
fn a_generated_rotary_parallel_takes_its_leads_and_verify_finds_nothing_new() {
    let off = generated(RotaryLead::None);
    let on = generated(RotaryLead::Tangential { radius: 2.0 });
    assert!(!off.path.notes.iter().any(|n| n.contains("tangential")), "off says nothing of leads: {:?}", off.path.notes);
    let summary = on
        .path
        .notes
        .iter()
        .find(|n| n.starts_with("Rotary Parallel: tangential leads of 2.000 mm radius"))
        .unwrap_or_else(|| panic!("no lead summary: {:?}", on.path.notes));
    assert!(!summary.contains(" 0 lead-ins"), "{summary}");
    assert_ne!(on.path.moves, off.path.moves, "the leads changed the program");
    // Each move of the led program that the program without leads also
    // holds maps to that move's index there; the rest are lead moves.
    let (a, b) = (&on.path.moves, &off.path.moves);
    let same = |i: usize, j: usize| b.get(j).is_some_and(|m| m.to == a[i].to && m.kind == a[i].kind);
    let (mut map, mut j) = (vec![None; a.len()], 0usize);
    for (i, slot) in map.iter_mut().enumerate() {
        if !same(i, j) && same(i, j + 1) {
            j += 1;
        }
        if same(i, j) {
            *slot = Some(j);
            j += 1;
        }
    }
    assert_eq!(j, b.len(), "every move of the program without leads is still in the led one");
    let led: Vec<Value> = on.warnings.iter().map(|w| remap(serde_json::to_value(w).expect("warning"), &map)).collect();
    let bare: Vec<Value> = off.warnings.iter().map(|w| serde_json::to_value(w).expect("warning")).collect();
    assert_eq!(led, bare, "verify reads the lead moves and finds exactly what it found without them");
}

#[test]
fn a_generated_lead_beside_a_shoulder_keeps_the_stock_to_leave() {
    // #7477: with 1 mm to leave, the 3 mm ball is read as a 4 mm one by
    // the pass and by its leads. A 0.5 mm lead that swings toward the
    // shoulder would clear the bare ball; it is not written, by name.
    let lead = RotaryLead::Tangential { radius: 0.5 };
    let on = generated_on(shouldered_bar(), lead, 1.0, Some((5.0, 7.6)));
    let notes = &on.path.notes;
    assert!(notes.iter().any(|n| n.contains("1.000 mm stock to leave")), "{notes:?}");
    assert!(
        notes.iter().any(|n| n.contains("keeps its") && n.contains("the ball read grown by the 1.000 mm stock to leave")),
        "no lead is refused for the allowance: {notes:?}"
    );
    // On the same part with nothing to leave, no note speaks of it.
    let bare = generated_on(shouldered_bar(), lead, 0.0, Some((5.0, 6.6)));
    assert!(!bare.path.notes.iter().any(|n| n.contains("stock to leave")), "{:?}", bare.path.notes);
}

/// `w` with each move index (`at`, `moves`) of the led program read as
/// the index of the same move without leads; an index on a lead move
/// fails the pin by name.
fn remap(w: Value, map: &[Option<usize>]) -> Value {
    let to = |v: &Value| {
        let i = v.as_u64().expect("an index") as usize;
        json!(map.get(i).copied().flatten().unwrap_or_else(|| panic!("verify convicts lead move {i}")))
    };
    match w {
        Value::Object(o) => Value::Object(
            o.into_iter()
                .map(|(k, v)| match (k.as_str(), &v) {
                    ("at", Value::Number(_)) => (k, to(&v)),
                    ("moves", Value::Array(xs)) => (k.clone(), Value::Array(xs.iter().map(to).collect())),
                    _ => (k, remap(v, map)),
                })
                .collect(),
        ),
        other => other,
    }
}

#[test]
fn the_door_refuses_a_lead_radius_that_is_not_above_0() {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(round_bar())));
    let op = OpParams::RotaryContour {
        pass_lead: RotaryLead::Tangential { radius: -1.0 },
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(50.0),
        bottom_z: Height::fixed(10.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        picks: Default::default(),
    };
    let Err(e) = CreateOperation::new(&world, "OP", "BN-0600", SrcRef::Entity("bar".into()), op) else {
        panic!("a radius below 0 must be refused at the door");
    };
    assert!(e.to_string().contains("Rotary Contour: the tangential lead radius must be a finite number above 0"), "{e}");
}
