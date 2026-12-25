//! #6878: the spindle hold rides the `ChangeTool` command. A tool edit
//! that states a speed above the mounted machine's spindle maximum lands
//! at that maximum, and the note says so - in the `edit_tool` reply and in
//! the stored tool. The GUI tool row and the MCP store the same speed for
//! the same input on the same machine.
//! The delta pins (#7569 review): the suggestion is judged on the
//! operation's own setup machine, a speed edit that pushes the chip load
//! over the material's stated upper limit is refused, a tap's digest reads
//! the tool speed, and the `Unknown` row follows the held speed.
//! Provenance: our own command and its MCP contract.
//!
//! Gate map: covers app::mcp (edit_tool), app::commands::tool (ChangeTool).

use super::Client;
use serde_json::json;

const MACHINE: &str = "Tormach 770MX (ML)";

/// The 3 mm end mill at `rpm`, in the shape the `add_tool` tests state.
fn end_mill(rpm: f64) -> serde_json::Value {
    json!({
        "kind": "end_mill", "diameter": 3.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0,
        "nose_radius": 0.0, "width": 0.0, "flute_len": 9.0, "shank_d": 4.0, "shank_len": 40.0,
        "holder_d": 44.0, "holder_len": 35.0, "material_group": "aluminum", "rpm": rpm,
        "feed": 900.0, "tool_material": "carbide", "flutes": 2
    })
}

#[test]
fn spindle_hold_edit_tool_stores_the_held_speed_and_says_so() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    c.ok("add_tool", json!({ "name": "Fast", "definition": end_mill(8_000.0) }));
    let r = c.ok("edit_tool", json!({ "name": "Fast", "patch": { "rpm": 12_000.0 } }));
    assert_eq!(r["definition"]["rpm"], json!(10_000.0), "the edit stores the held speed: {r}");
    assert!(
        r["note"].as_str().is_some_and(|n| n.contains("held to the machine's maximum 10000")),
        "the reply's note says the speed was held: {r}"
    );
    let job = c.ok("get_job", json!({})).to_string();
    assert!(job.contains("10000") && !job.contains("12000"), "the program runs the held speed: {job}");
    // One undo restores the stated speed: the hold leaves no trace behind.
    c.ok("undo", json!({}));
    let job = c.ok("get_job", json!({})).to_string();
    assert!(job.contains("8000"), "one undo restores the stated speed: {job}");
}

#[test]
fn spindle_hold_the_command_path_stores_the_same_speed() {
    // The GUI tool row drives this one constructor (the state's execution
    // arm runs `ChangeTool::new`), so this is the command path the MCP path
    // is compared with: the same input on the same machine stores the same
    // speed on both.
    use camcraft_app::commands::{AddTool, ChangeTool, History, LoadMachine};
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::tools::catalog;
    use camcraft_app::world::new_world;

    let world = new_world();
    let mut h = History::default();
    let machine = Machine { model: "HoldMill".into(), spindle_max: Some(10_000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "hold.mch".into(), Some(machine)).expect("machine"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool.clone()).expect("add"));
    let cmd = ChangeTool::new(&world, "EM-0400-2FL", camcraft_app::tools::Tool { rpm: 12_000.0, ..tool }).expect("edit");
    h.execute(&world, cmd);
    let entity = model::find_by_name(&world, "EM-0400-2FL").expect("tool");
    let stored = model::tool_of(&world, &entity).expect("definition");
    assert_eq!(stored.rpm, 10_000.0, "the command path stores the held speed, as the MCP path does");
}

#[test]
fn spindle_hold_inside_the_maximum_and_without_a_machine_stay_as_stated() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    c.ok("add_tool", json!({ "name": "Inside", "definition": end_mill(8_000.0) }));
    let r = c.ok("edit_tool", json!({ "name": "Inside", "patch": { "rpm": 9_000.0 } }));
    assert_eq!(r["definition"]["rpm"], json!(9_000.0), "inside the maximum the speed stays as stated: {r}");
    assert!(r["note"].is_null(), "no hold, no note: {r}");
    // No machine: no maximum to hold to. The machine check still holds the post.
    let mut bare = Client::new();
    bare.ok("add_tool", json!({ "name": "Loose", "definition": end_mill(12_000.0) }));
    let r = bare.ok("edit_tool", json!({ "name": "Loose", "patch": { "rpm": 12_000.0 } }));
    assert_eq!(r["definition"]["rpm"], json!(12_000.0), "no machine, no hold: {r}");
    assert!(r["note"].is_null(), "{r}");
}

#[test]
fn spindle_hold_a_machine_without_a_usable_maximum_is_no_hold() {
    use camcraft_app::commands::{AddTool, ChangeTool, History, LoadMachine};
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::tools::catalog;
    use camcraft_app::world::new_world;

    // A machine that states no maximum, and one whose maximum floors to 0:
    // the speed stays as stated; the machine check still holds such a post.
    for max in [None, Some(0.5)] {
        let world = new_world();
        let mut h = History::default();
        let machine = Machine { model: "OddMill".into(), spindle_max: max, ..Default::default() };
        h.execute(&world, LoadMachine::new(&world, "odd.mch".into(), Some(machine)).expect("machine"));
        let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool.clone()).expect("add"));
        let cmd = ChangeTool::new(&world, "EM-0400-2FL", camcraft_app::tools::Tool { rpm: 12_000.0, ..tool }).expect("edit");
        h.execute(&world, cmd);
        let entity = model::find_by_name(&world, "EM-0400-2FL").expect("tool");
        let stored = model::tool_of(&world, &entity).expect("definition");
        assert_eq!(stored.rpm, 12_000.0, "max {max:?}: no usable maximum, the speed stays as stated");
    }
}

// ---------------------------------------------------------------------------
// The delta pins of the #7569 review.

/// The catalog 4 mm end mill restated as the reviews' probe: a 3 mm,
/// 2-flute carbide cutter running 560 mm/min.
fn probe_cutter(base: &camcraft_app::tools::Tool, rpm: f64) -> camcraft_app::tools::Tool {
    camcraft_app::tools::Tool {
        diameter: 3.0,
        tool_material: Some(camcraft_app::tools::ToolMaterial::Carbide),
        flutes: Some(2),
        rpm,
        feed: 560.0,
        ..base.clone()
    }
}

fn face_params(feed: f64) -> camcraft_app::operation::OpParams {
    use camcraft_app::operation::Height;
    camcraft_app::operation::OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// #7569 B-machine: `ApplyCuttingData` judges the suggestion on the
/// operation's own setup machine, so the speed it stores is the speed the
/// suggestion computed - not the active setup's machine holding it down.
#[test]
fn spindle_hold_apply_cutting_data_judges_the_operations_setup_machine() {
    use camcraft_app::commands::{
        AddTool, ApplyCuttingData, CreateOperation, CreateSetup, History, SetSetupMachine, SetStock, SetWorkMaterial,
    };
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::operation::SrcRef;
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::{WorkMaterial, catalog};
    use camcraft_app::world::new_world;

    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetWorkMaterial::new(&world, Some(WorkMaterial::Aluminium6061)).expect("material"),
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("add"));
    // Setup2: the operation's setup, its machine states 30000.
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("setup2"));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    h.execute(
        &world,
        SetSetupMachine::new(
            &world,
            "Setup2",
            Some((
                "fast.mch".into(),
                Some(Machine { model: "FastMill".into(), spindle_max: Some(30_000.0), ..Default::default() }),
            )),
        )
        .expect("machine2"),
    );
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(900.0)).expect("op"),
    );
    // Setup1: created last, so it is the ACTIVE setup, and its machine
    // states 10000 - the wrong read for this operation.
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup1"));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock1"),
    );
    h.execute(
        &world,
        SetSetupMachine::new(
            &world,
            "Setup1",
            Some((
                "slow.mch".into(),
                Some(Machine { model: "SlowMill".into(), spindle_max: Some(10_000.0), ..Default::default() }),
            )),
        )
        .expect("machine1"),
    );

    let op = model::find_by_name(&world, "Face1")
        .and_then(|e| model::operation_of(&world, &e))
        .expect("op");
    assert_eq!(op.setup.as_deref(), Some("Setup2"), "the operation sits in Setup2");
    let s = camcraft_app::cutting::suggest(&world, "Face1").expect("suggestion");
    assert!(s.rpm > 10_000.0, "the suggestion judged on Setup2 clears 10000: {}", s.rpm);

    let cmd = ApplyCuttingData::new(&world, "Face1").expect("apply");
    h.execute(&world, cmd);
    let entity = model::find_by_name(&world, "EM-0400-2FL").expect("tool");
    let stored = model::tool_of(&world, &entity).expect("definition");
    assert!(
        (stored.rpm - s.rpm).abs() < 1e-6,
        "the pair that lands is the pair the suggestion judged: stored {}, suggested {}",
        stored.rpm,
        s.rpm
    );
}

/// #7569 B-chip: raising the speed over the maximum lands the held speed
/// with the operation's feed - a chip load over the material's stated
/// upper limit is refused, by name, and the tool stays as it was.
#[test]
fn spindle_hold_refuses_a_speed_that_pushes_chip_load_over_the_table() {
    use camcraft_app::commands::{
        AddTool, ChangeTool, CreateOperation, History, LoadMachine, SetStock, SetWorkMaterial,
    };
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::operation::SrcRef;
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::{WorkMaterial, catalog};
    use camcraft_app::world::new_world;

    let world = new_world();
    let mut h = History::default();
    let machine = Machine { model: "HoldMill".into(), spindle_max: Some(10_000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "hold.mch".into(), Some(machine)).expect("machine"));
    h.execute(
        &world,
        SetWorkMaterial::new(&world, Some(WorkMaterial::Aluminium6061)).expect("material"),
    );
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    let cutter = probe_cutter(&base, 8_000.0);
    h.execute(&world, AddTool::new(&world, "Probe", cutter).expect("add"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "Probe", SrcRef::Stock, face_params(560.0)).expect("op"),
    );

    // The table's stated upper chip load for this cutter in this material
    // (0.025 mm/tooth at 3 mm), and the chip load the held 10000 lands
    // with the operation's 560 mm/min (0.028 mm/tooth).
    let upper = WorkMaterial::Aluminium6061
        .window(camcraft_app::tools::ToolMaterial::Carbide)
        .fz10
        .1
        * WorkMaterial::Aluminium6061.chip_scale(3.0);
    let fz_at_the_held_speed = 560.0 / (10_000.0 * 2.0);
    assert!(
        fz_at_the_held_speed > upper,
        "the probe must cross the table: fz {fz_at_the_held_speed}, upper {upper}"
    );

    // The refusal keeps the tool as it was: the post stays refused by the
    // machine check, and the pair never lands.
    let err = ChangeTool::new(&world, "Probe", probe_cutter(&base, 12_000.0))
        .err()
        .expect("the chip-load refusal");
    let msg = err.to_string();
    assert!(msg.contains("Face1"), "the refusal names the operation: {msg}");
    let entity = model::find_by_name(&world, "Probe").expect("tool");
    let stored = model::tool_of(&world, &entity).expect("definition");
    assert_eq!(stored.rpm, 8_000.0, "the refused edit stores nothing");

    // A stated speed inside the maximum stays the user's stated choice:
    // the table is a recommendation there, as on main.
    let cmd = ChangeTool::new(&world, "Probe", probe_cutter(&base, 9_000.0)).expect("inside the maximum");
    h.execute(&world, cmd);
    let entity = model::find_by_name(&world, "Probe").expect("tool");
    let stored = model::tool_of(&world, &entity).expect("definition");
    assert_eq!(stored.rpm, 9_000.0, "an in-range stated speed is the user's choice");
}

/// #7569 B-chip, the skip: an operation with its own spindle speed states
/// its own pair, so a tool edit is not refused for it.
#[test]
fn spindle_hold_a_speed_edit_skips_operations_with_their_own_speed() {
    use camcraft_app::commands::{
        AddTool, ChangeTool, CreateOperation, EditOperationParams, History, LoadMachine, SetStock, SetWorkMaterial,
    };
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::operation::SrcRef;
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::{WorkMaterial, catalog};
    use camcraft_app::world::new_world;

    let world = new_world();
    let mut h = History::default();
    let machine = Machine { model: "HoldMill".into(), spindle_max: Some(10_000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "hold.mch".into(), Some(machine)).expect("machine"));
    h.execute(
        &world,
        SetWorkMaterial::new(&world, Some(WorkMaterial::Aluminium6061)).expect("material"),
    );
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    let cutter = probe_cutter(&base, 8_000.0);
    h.execute(&world, AddTool::new(&world, "Probe", cutter).expect("add"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "Probe", SrcRef::Stock, face_params(560.0)).expect("op"),
    );
    h.execute(
        &world,
        EditOperationParams::with_spindle_rpm(&world, "Face1", Some(5_000.0)).expect("override"),
    );

    // The operation runs its own 5000: the tool edit that serves the other
    // operations is not refused for it - the held speed lands.
    let cmd = ChangeTool::new(&world, "Probe", probe_cutter(&base, 12_000.0)).expect("the override op is skipped");
    h.execute(&world, cmd);
    let entity = model::find_by_name(&world, "Probe").expect("tool");
    let stored = model::tool_of(&world, &entity).expect("definition");
    assert_eq!(stored.rpm, 10_000.0, "the held speed lands for the operations without an override");
}

/// #7569 B-tap: a tap's path reads the tool speed (its feed is the speed
/// times the pitch), so the speed moves the operation's digest and the old
/// path goes stale - the post refuses it until the operation regenerates.
/// The milling kinds read no speed in their path: their digest does not
/// move (no one-time churn for the kinds that do not read it).
#[test]
fn spindle_hold_a_tap_speed_edit_moves_the_operation_digest() {
    use camcraft_app::commands::{AddTool, ChangeTool, CreateOperation, History, SetStock};
    use camcraft_app::drilling::{CycleChoice, Hole};
    use camcraft_app::geo2d::Point2;
    use camcraft_app::model;
    use camcraft_app::operation::{Height, OpParams, SrcRef, op_stamp};
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::{ToolKind, catalog};
    use camcraft_app::world::new_world;

    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    let tap = camcraft_app::tools::Tool {
        kind: ToolKind::Tap,
        diameter: 6.0,
        pitch: 1.0,
        rpm: 800.0,
        feed: 800.0,
        ..drill
    };
    h.execute(&world, AddTool::new(&world, "Tap", tap.clone()).expect("add tap"));
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Tap,
        peck: 0.0,
        dwell: 0.0,
        feed: 800.0,
        plunge_feed: 800.0,
        holes: vec![Hole {
            xy: Point2::new(0.0, 0.0),
            radius: 2.55,
            entry_z: 10.0,
            floor_z: 2.0,
            through: false,
            stepped: false,
        }],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Tap1", "Tap", SrcRef::Stock, params).expect("tap op"));

    let op = model::find_by_name(&world, "Tap1")
        .and_then(|e| model::operation_of(&world, &e))
        .expect("op");
    let before = op_stamp(&world, &op, "Tap1");
    assert!(before.is_some(), "the tap operation carries a digest");

    // The speed edit: the digest must move, so the stored path goes stale.
    h.execute(&world, ChangeTool::new(&world, "Tap", camcraft_app::tools::Tool { rpm: 1_200.0, ..tap }).expect("edit"));
    let op = model::find_by_name(&world, "Tap1")
        .and_then(|e| model::operation_of(&world, &e))
        .expect("op");
    let after = op_stamp(&world, &op, "Tap1");
    assert_ne!(before, after, "the tap digest reads the tool speed");

    // The same edit on a milling operation: no churn.
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, "EM", mill.clone()).expect("add mill"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM", SrcRef::Stock, face_params(900.0)).expect("face op"),
    );
    let op = model::find_by_name(&world, "Face1")
        .and_then(|e| model::operation_of(&world, &e))
        .expect("op");
    let m_before = op_stamp(&world, &op, "Face1");
    assert!(m_before.is_some(), "the face operation carries a digest");
    h.execute(
        &world,
        ChangeTool::new(&world, "EM", camcraft_app::tools::Tool { rpm: 9_000.0, ..mill }).expect("mill edit"),
    );
    let op = model::find_by_name(&world, "Face1")
        .and_then(|e| model::operation_of(&world, &e))
        .expect("op");
    let m_after = op_stamp(&world, &op, "Face1");
    assert_eq!(m_before, m_after, "a milling digest does not read the speed");
}

/// #7569 SF2: the `Unknown` row carries the held speed, not the stated
/// one - a later material change cannot restore the speed above the
/// machine's maximum.
#[test]
fn spindle_hold_the_unknown_row_follows_the_held_speed() {
    use camcraft_app::commands::{AddTool, ChangeTool, History, LoadMachine, SetWorkMaterial};
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::tool_cutting_rows::{CuttingRow, unknown_of};
    use camcraft_app::tools::{WorkMaterial, catalog};
    use camcraft_app::world::new_world;

    let world = new_world();
    let mut h = History::default();
    let machine = Machine { model: "HoldMill".into(), spindle_max: Some(10_000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "hold.mch".into(), Some(machine)).expect("machine"));
    h.execute(
        &world,
        SetWorkMaterial::new(&world, Some(WorkMaterial::Aluminium6061)).expect("material"),
    );
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    // One explicit Unknown row, no named row: the tool's running numbers
    // are the Unknown row's.
    let rows = vec![CuttingRow { stepdown: Some(2.0), ..CuttingRow::plain(None, 8_000.0, 500.0) }];
    let tool = camcraft_app::tools::Tool { cutting: rows, rpm: 8_000.0, feed: 500.0, ..base };
    h.execute(&world, AddTool::new(&world, "Rows", tool.clone()).expect("add"));

    h.execute(
        &world,
        ChangeTool::new(&world, "Rows", camcraft_app::tools::Tool { rpm: 12_000.0, ..tool }).expect("edit"),
    );
    let entity = model::find_by_name(&world, "Rows").expect("tool");
    let stored = model::tool_of(&world, &entity).expect("definition");
    assert_eq!(stored.rpm, 10_000.0, "the speed is held");
    let row = unknown_of(&stored).expect("the Unknown row stays");
    assert_eq!(row.rpm, 10_000.0, "the Unknown row follows the held speed, not the stated one");
}

/// #7569 SF3: the held speed survives undo (the stated speed returns),
/// redo (the held speed returns) and a save-open round trip.
#[test]
fn spindle_hold_the_held_speed_survives_undo_redo_and_a_save_open() {
    use camcraft_app::commands::{AddTool, ChangeTool, History, LoadMachine};
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::project;
    use camcraft_app::tools::catalog;
    use camcraft_app::world::new_world;

    let world = new_world();
    let mut h = History::default();
    let machine = Machine { model: "HoldMill".into(), spindle_max: Some(10_000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "hold.mch".into(), Some(machine)).expect("machine"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    let stated = tool.rpm;
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool.clone()).expect("add"));
    h.execute(
        &world,
        ChangeTool::new(&world, "EM-0400-2FL", camcraft_app::tools::Tool { rpm: 12_000.0, ..tool }).expect("edit"),
    );
    let stored_rpm = || {
        model::tool_of(&world, &model::find_by_name(&world, "EM-0400-2FL").expect("tool")).expect("definition").rpm
    };
    assert_eq!(stored_rpm(), 10_000.0);
    assert!(h.undo(&world), "undo runs");
    assert_eq!(stored_rpm(), stated, "undo restores the stated speed");
    assert!(h.redo(&world), "redo runs");
    assert_eq!(stored_rpm(), 10_000.0, "redo restores the held speed");
    // A save-open round trip keeps the held speed.
    let stored = model::tool_of(&world, &model::find_by_name(&world, "EM-0400-2FL").expect("tool")).expect("definition");
    let json = project::tool_to_json(&stored);
    let opened = project::tool_from_json(&json).expect("open");
    assert_eq!(opened.rpm, 10_000.0, "the saved and opened tool keeps the held speed");
}

/// #7569 SF3: the one answer the post and the machine's spindle-range
/// check both read - the held speed for an operation without its own
/// speed, its own override where it states one.
#[test]
fn spindle_hold_the_posted_speed_is_the_held_speed_and_the_override_wins() {
    use camcraft_app::commands::{
        AddTool, ChangeTool, CreateOperation, EditOperationParams, History, LoadMachine, SetStock,
    };
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::operation::SrcRef;
    use camcraft_app::posting::posted_rpm_for;
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::catalog;
    use camcraft_app::world::new_world;

    let world = new_world();
    let mut h = History::default();
    let machine = Machine { model: "HoldMill".into(), spindle_max: Some(10_000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "hold.mch".into(), Some(machine)).expect("machine"));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool.clone()).expect("add"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(900.0)).expect("op"),
    );
    h.execute(
        &world,
        ChangeTool::new(&world, "EM-0400-2FL", camcraft_app::tools::Tool { rpm: 12_000.0, ..tool }).expect("edit"),
    );
    let op = model::find_by_name(&world, "Face1")
        .and_then(|e| model::operation_of(&world, &e))
        .expect("op");
    let stored = model::tool_of(&world, &model::find_by_name(&world, "EM-0400-2FL").expect("tool")).expect("definition");
    assert_eq!(posted_rpm_for(&op, &stored), 10_000.0, "the post reads the held speed");
    // The operation states its own speed: that number wins.
    h.execute(
        &world,
        EditOperationParams::with_spindle_rpm(&world, "Face1", Some(5_000.0)).expect("override"),
    );
    let op = model::find_by_name(&world, "Face1")
        .and_then(|e| model::operation_of(&world, &e))
        .expect("op");
    assert_eq!(posted_rpm_for(&op, &stored), 5_000.0, "the operation's own speed wins");
}