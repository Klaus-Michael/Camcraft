//! #8054: a tool made from an indexable cutter body keeps that body's
//! limits (APMX, lead angle, ramp, seats), so its diameter stays in the
//! body's range, nominal to maximum. A diameter outside is refused by
//! name by every command that lands a tool, over MCP too, and changes
//! nothing; a diameter inside is taken; a plain mill has no such rule.
//! A saved project that already holds such a tool opens, says so, and
//! refuses to generate with it until the diameter agrees again.
//!
//! Provenance: our own pins over the starter bodies.

use camcraft_app::commands::{AddTool, ChangeTool, CreateIndexableMill, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::component_library::{LibraryComponent, builtins};
use camcraft_app::mcp::Server;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_library::export_tool_library;
use camcraft_app::tools::Tool;
use camcraft_app::{model, project};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use super::super::{call, cat, import};

const SHOULDER_25: (&str, &str) = ("builtin:body:square-shoulder-25-apmt1135", "builtin:insert:APMT113504");
const FACE_50: (&str, &str) = ("builtin:body:face-mill-50-se1204", "builtin:insert:SEHT120408");
const IM: &str = "IM-25-APMT113504";
/// What every refusal and the project note say.
const WHY: &str = "indexable cutter body";

fn by_id(id: &str) -> LibraryComponent {
    builtins().into_iter().find(|c| c.component.id() == id).unwrap_or_else(|| panic!("missing '{id}'"))
}

fn shop() -> (World, History) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 120.0, dy: 120.0, dz: 20.0 };
    h.execute(&w, SetStock::new(&w, stock, Location::default()).expect("stock"));
    for (name, (body, insert), seats) in [(IM, SHOULDER_25, 3), ("FM50", FACE_50, 5)] {
        let cmd = CreateIndexableMill::new(&w, name, &by_id(body), Some(&by_id(insert)), seats, &[]);
        h.execute(&w, cmd.expect("mill"));
    }
    (w, h)
}

fn tool(w: &World, name: &str) -> Tool {
    model::find_by_name(w, name).and_then(|e| model::tool_of(w, &e)).unwrap_or_else(|| panic!("no tool {name}"))
}

fn resized(w: &World, name: &str, diameter: f64) -> Result<ChangeTool, String> {
    ChangeTool::new(w, name, Tool { diameter, ..tool(w, name) }).map_err(|e| e.to_string())
}

/// A face 8 mm deep in one pass: inside the 25 mm shoulder body's 9 mm
/// APMX, over the 5 mm of the catalog's 50 mm face mill.
fn face_8_deep() -> OpParams {
    let at = operation::KindInfo::ALL.iter().position(|k| k.ty == OpType::Face).expect("Face");
    let mut p = operation::seed_params(at);
    if let OpParams::Face { stepover, clearance_z, cut_z, top_z, stepdown, .. } = &mut p {
        *stepover = 15.0;
        *clearance_z = Height::fixed(25.0);
        *cut_z = Height::fixed(12.0);
        *top_z = Some(Height::fixed(20.0));
        *stepdown = Some(8.0);
    }
    p
}

/// The saved project of `w`, with the diameter of `IM` written as `d`.
fn saved_with(w: &World, d: f64) -> String {
    let mut file = serde_json::to_value(project::collect(w)).expect("project");
    let row = file["entities"].as_array_mut().and_then(|e| e.iter_mut().find(|e| e["name"] == json!(IM)));
    row.expect("the mill's row")["tool"]["diameter"] = json!(d);
    file.to_string()
}

#[test]
fn a_50_mm_diameter_on_a_25_mm_body_is_refused_by_name() {
    let (w, _h) = shop();
    let before = tool(&w, IM);
    assert_eq!(before.diameter, 25.0);
    let msg = resized(&w, IM, 50.0).err().expect("the 25 mm body's facts do not describe a 50 mm cutter");
    for part in [IM, "50 mm", "25 mm", WHY] {
        assert!(msg.contains(part), "'{part}' in: {msg}");
    }
    assert!(resized(&w, IM, 20.0).is_err(), "a smaller diameter leaves the range too");
    assert_eq!(tool(&w, IM), before, "nothing changed");
    // The other door a definition lands through.
    let copy = AddTool::new(&w, "copy", Tool { diameter: 50.0, ..before });
    assert!(copy.err().is_some_and(|e| e.to_string().contains(WHY)), "a new tool obeys the same rule");
}

#[test]
fn a_diameter_inside_the_body_range_and_every_other_edit_are_taken() {
    let (w, mut h) = shop();
    let facts = tool(&w, "FM50").indexable.expect("facts");
    let (lo, hi) = (facts.nominal_diameter, facts.max_diameter);
    assert!(lo == 50.0 && hi > lo + 1.0, "the 45 degree mill has a range: {lo}..{hi}");
    for d in [lo, 0.5 * (lo + hi), hi] {
        h.execute(&w, resized(&w, "FM50", d).unwrap_or_else(|e| panic!("{d}: {e}")));
        assert_eq!(tool(&w, "FM50").diameter, d);
    }
    for d in [lo - 0.01, hi + 0.01] {
        assert!(resized(&w, "FM50", d).is_err(), "{d} is outside {lo}..{hi}");
    }
    let mill = tool(&w, IM);
    ChangeTool::new(&w, IM, Tool { feed: mill.feed * 0.5, ..mill }).expect("a feed edit");
}

#[test]
fn a_plain_mill_takes_any_diameter() {
    let (w, mut h) = shop();
    h.execute(&w, AddTool::new(&w, "plain", cat("EM-1200-2FL")).expect("add"));
    h.execute(&w, resized(&w, "plain", 50.0).expect("a plain mill has no body range"));
    assert_eq!(tool(&w, "plain").diameter, 50.0);
}

#[test]
fn mcp_edit_tool_gives_the_same_refusal() {
    let mut s = Server::new();
    s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    let (body, insert) = SHOULDER_25;
    let (err, made) = call(&mut s, 1, "create_indexable_mill", json!({ "tool": IM, "body": body, "insert": insert }));
    assert!(!err, "{made}");
    let read = |s: &mut Server| -> Value {
        let (_, job) = call(s, 2, "get_job", json!({}));
        job["tools"].as_array().and_then(|t| t.iter().find(|t| t["name"] == json!(IM))).cloned().expect("listed")
    };
    let before = read(&mut s);
    let (err, said) = call(&mut s, 3, "edit_tool", json!({ "name": IM, "patch": { "diameter": 50.0 } }));
    assert!(err && said.as_str().is_some_and(|m| m.contains(IM) && m.contains(WHY)), "{said}");
    assert_eq!(read(&mut s), before, "nothing changed");
    // A patch that states the facts of the 50 mm cutter too is consistent.
    let facts = json!({ "nominal_diameter": 50.0, "max_diameter": 50.0, "apmx": 6.0 });
    let (err, said) = call(&mut s, 4, "edit_tool", json!({ "name": IM, "patch": { "diameter": 50.0, "indexable": facts } }));
    assert!(!err, "{said}");
    assert_eq!(said["definition"]["indexable"]["apmx"], json!(6.0), "{said}");
}

#[test]
fn a_saved_project_with_such_a_tool_opens_held_until_the_diameter_agrees() {
    let (w, mut h) = shop();
    h.execute(&w, CreateOperation::new(&w, "Deep", IM, SrcRef::Stock, face_8_deep()).expect("op"));
    // The same cut with the catalog's own 50 mm body is over its APMX.
    h.execute(&w, CreateOperation::new(&w, "Deep50", "FM50", SrcRef::Stock, face_8_deep()).expect("op"));
    let real = GenerateOperation::new(&w, "Deep50").err().expect("over the 50 mm body's APMX").to_string();
    assert!(real.contains("APMX"), "{real}");

    let good = camcraft_app::world::new_world();
    let notes = project::open_noted(&good, &saved_with(&w, 25.0)).expect("opens");
    assert!(notes.iter().all(|n| !n.contains(WHY)), "an agreeing tool is not noted: {notes:?}");

    let bad = camcraft_app::world::new_world();
    let notes = project::open_noted(&bad, &saved_with(&w, 50.0)).expect("the project still opens");
    assert_eq!(tool(&bad, IM).diameter, 50.0, "the saved number is kept");
    assert!(tool(&bad, IM).indexable.is_some(), "the saved facts are kept");
    let held = GenerateOperation::new(&bad, "Deep").err().map(|e| e.to_string());
    assert!(held.as_ref().is_some_and(|m| m.contains(IM) && m.contains(WHY)), "8 mm deep on stale limits: {held:?}");
    let op = model::find_by_name(&bad, "Deep").and_then(|e| model::operation_of(&bad, &e)).expect("op");
    assert!(operation::generate(&bad, &op, "Deep").is_err(), "the job reader refuses it too");
    assert!(notes.iter().any(|n| n.contains(IM) && n.contains(WHY)), "the open says so: {notes:?}");
    assert!(CreateOperation::new(&bad, "New", IM, SrcRef::Stock, face_8_deep()).is_err(), "no new operation takes it");

    // Correcting the diameter ends the hold.
    let mut h = History::default();
    h.execute(&bad, resized(&bad, IM, 25.0).expect("the correction is taken"));
    GenerateOperation::new(&bad, "Deep").expect("the mill cuts again");
}

#[test]
fn a_library_with_such_a_tool_is_refused_by_name() {
    let (src, _) = shop();
    let mut lib: Value = serde_json::from_str(&export_tool_library(&src).expect("export")).expect("json");
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    import(&w, &mut h, &lib.to_string(), true).expect("the export itself imports");
    let row = lib["tools"].as_array_mut().and_then(|t| t.iter_mut().find(|t| t["name"] == json!(IM)));
    row.expect("row")["definition"]["diameter"] = json!(50.0);
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    let msg = import(&w, &mut h, &lib.to_string(), true).expect_err("refused");
    assert!(msg.contains(IM) && msg.contains(WHY), "{msg}");
    assert!(model::find_by_name(&w, IM).is_none(), "nothing landed");
}
