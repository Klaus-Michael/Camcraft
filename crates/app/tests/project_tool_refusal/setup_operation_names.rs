//! #8065: a setup name or an operation name with a control character is
//! refused at each door such a name enters by: `CreateSetup`,
//! `CreateOperation`, `PasteOperation` and the project load of each. No
//! refusal changes the document, the doors that make a name from another
//! name included.
//! Provenance: our own fixtures over our own naming law.

use camcraft_app::commands::{CreateOperation, CreateSetup, History, PasteOperation, RenameOperation};
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::operation::{OpType, SrcRef, seed_params};
use camcraft_app::project::{self, ProjectError};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use super::control_chars::{PLAIN, broken, call, server};

const TOOL: &str = "EM-0600-4FL";
/// The name with a line break, and how each door shows it.
const BROKEN: &str = "S\nFeed";
const SHOWN: &str = "'S\\nFeed'";

fn with_tool() -> World {
    let world = new_world();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    History::default().execute(&world, camcraft_app::commands::AddTool::new(&world, TOOL, tool).expect("add"));
    let stock = StockShape::Box { dx: 50.0, dy: 50.0, dz: 20.0 };
    History::default().execute(&world, camcraft_app::commands::SetStock::new(&world, stock, Location::default()).expect("stock"));
    world
}

fn face(world: &World, name: &str) -> Result<CreateOperation, String> {
    let params = seed_params(OpType::Face.ordinal());
    CreateOperation::new(world, name, TOOL, SrcRef::Stock, params).map_err(|e| e.to_string())
}

fn setup_refusal(world: &World, name: &str) -> String {
    CreateSetup::new(world, Some(name), None).err().expect("setup accepted").to_string()
}

fn paste(world: &World, name: &str) -> Result<PasteOperation, String> {
    let source = model::find_by_name(world, "Source").expect("source");
    let op = model::operation_of(world, &source).expect("operation");
    PasteOperation::new(world, name, op, Vec::new()).map_err(|e| e.to_string())
}

/// A saved project with the setup "Setup9" and the operation "Source".
fn saved() -> Value {
    let world = with_tool();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, Some("Setup9"), None).expect("setup"));
    history.execute(&world, face(&world, "Source").expect("face"));
    serde_json::from_str(&project::save_text(&world).expect("save")).expect("json")
}

/// The saved project with the entity row `from` renamed to `to`.
fn renamed(from: &str, to: &str) -> String {
    let mut file = saved();
    let rows = file["entities"].as_array_mut().expect("entities");
    let row = rows.iter_mut().find(|e| e["name"] == from).expect("row");
    row["name"] = json!(to);
    file.to_string()
}

fn load_refusal(from: &str, to: &str) -> String {
    let world = new_world();
    let msg = match project::open(&world, &renamed(from, to)) {
        Err(ProjectError::Corrupt(msg)) => msg,
        other => panic!("expected a Corrupt refusal, got {other:?}"),
    };
    assert!(model::find_by_name(&world, to).is_none(), "the refused file landed its entry");
    assert!(model::find_by_name(&world, TOOL).is_none(), "the refused file landed a part");
    // The empty name keeps its own words.
    match project::open(&new_world(), &renamed(from, "")) {
        Err(ProjectError::Corrupt(empty)) => assert!(empty.contains("entity must be named"), "{empty}"),
        other => panic!("expected a Corrupt refusal, got {other:?}"),
    }
    msg
}

/// A saved project whose operation "Source" has the label `label`.
fn labelled(label: &str) -> String {
    let mut file = saved();
    let rows = file["entities"].as_array_mut().expect("entities");
    let row = rows.iter_mut().find(|e| e["name"] == "Source").expect("row");
    row["operation"]["label"] = json!(label);
    file.to_string()
}

#[test]
fn create_setup_refuses_a_control_character_in_the_name() {
    let world = with_tool();
    for (name, shown) in broken(("A", "B")) {
        let msg = setup_refusal(&world, &name);
        assert!(msg.contains(&format!("setup name {shown} has a control character")), "{msg}");
    }
}

#[test]
fn create_operation_refuses_a_control_character_in_the_name() {
    let world = with_tool();
    for (name, shown) in broken(("A", "B")) {
        let msg = face(&world, &name).err().expect("operation accepted");
        assert!(msg.contains(&format!("operation name {shown} has a control character")), "{msg}");
    }
}

#[test]
fn paste_operation_refuses_a_line_break_in_the_name() {
    let world = with_tool();
    History::default().execute(&world, face(&world, "Source").expect("face"));
    for (name, shown) in broken(("A", "B")) {
        let msg = paste(&world, &name).err().expect("paste accepted");
        assert!(msg.contains(&format!("operation name {shown} has a control character")), "{msg}");
    }
}

/// #8065 review: the paste says the character first, as the create does,
/// also when the name is taken (here by an entry that is no operation).
#[test]
fn paste_operation_checks_the_characters_before_the_taken_name() {
    let world = with_tool();
    History::default().execute(&world, face(&world, "Source").expect("face"));
    let _ = model::spawn(&world, BROKEN);
    let pasted = paste(&world, BROKEN).err().expect("paste accepted");
    let created = face(&world, BROKEN).err().expect("create accepted");
    assert_eq!(pasted, created);
    assert!(pasted.contains("has a control character"), "{pasted}");
}

/// The rename sets a label, and the label is what an operation posts as
/// its name: it and the load of a label refuse the same characters.
#[test]
fn an_operation_label_refuses_the_same_characters_at_the_rename_and_the_load() {
    let world = with_tool();
    History::default().execute(&world, face(&world, "Source").expect("face"));
    for (label, _) in broken(("A", "B")) {
        let renamed = RenameOperation::new(&world, "Source", &label).err().expect("rename accepted").to_string();
        assert!(renamed.contains("operation name must be 1-120 printable characters"), "{renamed}");
        match project::open(&new_world(), &labelled(&label)) {
            Err(ProjectError::Corrupt(msg)) => assert!(msg.contains("'Source' has an invalid operation label"), "{msg}"),
            other => panic!("expected a Corrupt refusal, got {other:?}"),
        }
    }
    for label in PLAIN {
        RenameOperation::new(&world, "Source", label).expect("rename");
        project::open(&new_world(), &labelled(label)).expect("load");
    }
}

#[test]
fn a_project_load_refuses_a_line_break_in_a_setup_name() {
    for (name, shown) in broken(("A", "B")) {
        let msg = load_refusal("Setup9", &name);
        assert!(msg.contains(&format!("setup name {shown} has a control character")), "{msg}");
        assert!(msg.contains("in the setup and in each place that names it"), "what to fix: {msg}");
    }
}

#[test]
fn a_project_load_refuses_a_line_break_in_an_operation_name() {
    for (name, shown) in broken(("A", "B")) {
        let msg = load_refusal("Source", &name);
        assert!(msg.contains(&format!("operation name {shown} has a control character")), "{msg}");
        assert!(msg.contains("in the operation and in each place that names it"), "what to fix: {msg}");
    }
}

#[test]
fn a_setup_or_operation_name_with_no_control_character_enters_by_each_door() {
    // A setup name has no '/' (its own rule).
    for name in PLAIN.into_iter().filter(|n| !n.contains('/')) {
        let world = with_tool();
        History::default().execute(&world, face(&world, "Source").expect("face"));
        paste(&world, name).expect("paste");
        face(&world, name).expect("create");
        CreateSetup::new(&world, Some(name), None).expect("setup");
        for from in ["Setup9", "Source"] {
            let world = new_world();
            project::open(&world, &renamed(from, name)).expect("load");
            assert!(model::find_by_name(&world, name).is_some(), "{name} loaded");
        }
    }
}

/// The document after `args` was refused: the job is the one before.
fn refused_unchanged(s: &mut Server, tool: &str, args: Value) -> String {
    let (_, before) = call(s, "get_job", json!({}));
    let (err, text) = call(s, tool, args);
    let (_, after) = call(s, "get_job", json!({}));
    assert!(err, "{tool} took the name: {text}");
    assert_eq!(before, after, "{tool}: the refusal changed the document");
    text.as_str().expect("text").to_owned()
}

/// The doors that build on an operation name: a spot drill takes its name
/// from the pattern's (`<name> spot`), and face to size, the quick op and
/// the hole pattern place other parts beside the operation they make.
#[test]
fn a_refused_operation_name_leaves_no_half_made_step() {
    let mut s = server();
    for (tool, args) in [
        ("add_tool", json!({ "catalog": TOOL })),
        ("add_tool", json!({ "catalog": "DR-0600" })),
        ("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } })),
    ] {
        let (err, text) = call(&mut s, tool, args);
        assert!(!err, "{tool}: {text}");
    }
    let hole = json!({
        "kind": "Drill", "tool": "DR-0600", "name": BROKEN,
        "pattern": { "circle": { "center": [0.0, 0.0], "diameter": 30.0, "count": 4, "start_angle": 0.0 } },
        "diameter": 6.0, "depth": 10.0, "spot": { "tool": "DR-0600", "depth": 1.5 }
    });
    let why = refused_unchanged(&mut s, "add_hole_pattern", hole);
    assert!(why.contains("operation name 'S\\nFeed spot' has a control character"), "{why}");
    let face = json!({
        "name": BROKEN, "tool": TOOL, "top_z": 21.0, "final_z": 20.0, "stepdown": 0.5, "stepover": 4.0,
        "stock": { "dx": 60.0, "dy": 60.0, "dz": 25.0 }
    });
    for (tool, args) in [
        ("face_to_size", face),
        ("add_quick_op", json!({ "recipe": { "shape": "circle", "diameter": 20.0 }, "operation": BROKEN, "tool": TOOL, "depth": 2.0 })),
        ("add_operation", json!({ "kind": "Face", "tool": TOOL, "name": BROKEN })),
        ("add_setup", json!({ "name": BROKEN })),
    ] {
        let why = refused_unchanged(&mut s, tool, args);
        assert!(why.contains(&format!("name {SHOWN} has a control character")), "{tool}: {why}");
    }
}
