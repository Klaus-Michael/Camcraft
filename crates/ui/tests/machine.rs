//! The machine's ui wiring (M2.3 stage C): the queue's arms - load,
//! clear, refuse, undo - and the vote clause Deviate appends. The
//! reader and the checker themselves are pinned in
//! `crates/app/tests/machine.rs`; this half owns statuses, the command
//! law around them, and the sentence shape the bar prints.
//! Provenance: our own tests, specced from the panes' contract.
//!
//! Gate map (M4.4): covers ui::actions, ui::state, app::machine, app::operation, app::stock, app::tools, app::tool_assembly.

use std::path::PathBuf;

use camcraft_app::machine;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_ui::actions;
use camcraft_ui::state::{CommandKind, ErrorScope, State};
use camcraft_ui::unsaved::UnsavedChoice;

fn catalog_tool(name: &str) -> camcraft_app::tools::Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog tool")
}

fn tmp_mch(tag: &str, text: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("camcraft_ui_machine_{tag}_{}.mch", std::process::id()));
    std::fs::write(&p, text).expect("write the fixture file");
    p
}

/// A 3-axis VMC with a stated stroke, in the `.mch` layout - our own
/// values, never a vendor's (clean-room fixture law).
fn mch_text(spindle_max: &str) -> String {
    format!(
        r#"{{
      "general": {{"model": "TestMill 1", "vendor": "CamCraft Testbench"}},
      "kinematics": {{"default": {{
        "units": {{"angle": "degrees", "length": "mm"}},
        "parts": [
          {{"type": "head", "name": "h",
            "spindle": {{"min_speed": 50, "max_speed": {spindle_max}}},
            "tool_station": {{"max_tool_length": 150, "max_tool_diameter": 20}},
            "parts": [
              {{"type": "linear", "name": "X", "control": "driven",
                "travel": {{"min": -100, "max": 100}},
                "parts": [
                  {{"type": "linear", "name": "Y", "control": "driven",
                    "travel": {{"min": -100, "max": 100}},
                    "parts": [
                      {{"type": "linear", "name": "Z", "control": "driven",
                        "travel": {{"min": -100, "max": 100}}}}
                    ]}}
                ]}}
            ]}}
        ]}}}},
      "controller": {{"synced_configuration": {{"parts": {{
        "X": {{"coordinate": 0, "max_normal_speed": 5000, "max_rapid_speed": 15000}},
        "Y": {{"coordinate": 1, "max_normal_speed": 5000, "max_rapid_speed": 15000}},
        "Z": {{"coordinate": 2, "max_normal_speed": 3000, "max_rapid_speed": 10000}}
      }}}}}}
    }}"#
    )
}

#[test]
fn load_machine_names_it_and_undo_mutes_it() {
    let path = tmp_mch("load", &mch_text("12000"));
    let mut state = State::new();
    state.pending.push_back(CommandKind::LoadMachineFile(path.clone()));
    state.drain_actions();
    assert!(
        state.status.starts_with("machine: CamCraft Testbench TestMill 1"),
        "the status names the machine: {}",
        state.status
    );
    let (p, m) = machine::of(&state.world);
    assert_eq!(p, path.display().to_string(), "the file it came from is carried");
    let m = m.expect("the machine is mounted");
    assert_eq!(m.axes.len(), 3);

    // Undo mutes the checker exactly - the previous absence, restored.
    state.pending.push_back(CommandKind::Undo);
    state.drain_actions();
    let (_, m) = machine::of(&state.world);
    assert!(m.is_none(), "undo restores the previous machine: nothing");

    // Redo mounts it again: the command law says the inverse is exact.
    state.pending.push_back(CommandKind::Redo);
    state.drain_actions();
    let (_, m) = machine::of(&state.world);
    assert!(m.is_some(), "redo replays the mount");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_bad_machine_file_refuses_without_touching_the_world() {
    let mut state = State::new();
    state
        .pending
        .push_back(CommandKind::LoadMachineFile(PathBuf::from("no_such_machine_file.mch")));
    state.drain_actions();
    assert!(state.status.contains("machine not loaded"), "{}", state.status);
    assert!(state.error_for(ErrorScope::Setup).is_some(), "the setup pane shows the reason");
    assert!(machine::of(&state.world).1.is_none());
    assert!(!state.history.can_undo(), "a refusal never enters the history");

    // Garbage of the well-formed-but-not-an-object kind refuses too -
    // the Prime Directive's file half: nonsense is an error, never a
    // crash and never a half-read machine.
    let junk = tmp_mch("junk", "[]");
    state.pending.push_back(CommandKind::LoadMachineFile(junk.clone()));
    state.drain_actions();
    assert!(state.status.contains("machine not loaded"), "{}", state.status);
    assert!(!state.history.can_undo());
    let _ = std::fs::remove_file(&junk);
}

#[test]
fn clearing_states_the_absence_and_undo_puts_the_machine_back() {
    let path = tmp_mch("clear", &mch_text("12000"));
    let mut state = State::new();
    state.pending.push_back(CommandKind::LoadMachineFile(path.clone()));
    state.drain_actions();
    state.pending.push_back(CommandKind::ClearMachine);
    state.drain_actions();
    assert_eq!(state.status, "machine cleared");
    let (p, m) = machine::of(&state.world);
    assert_eq!(p, "", "clearing names no file");
    assert!(m.is_none());
    // Clearing what is already absent is a no-op refusal, like units.
    state.pending.push_back(CommandKind::ClearMachine);
    state.drain_actions();
    assert!(state.status.contains("machine not cleared"), "{}", state.status);
    state.pending.push_back(CommandKind::Undo);
    state.drain_actions();
    assert!(machine::of(&state.world).1.is_some(), "undo of a clear remounts");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn new_document_retires_the_machine_with_the_rest() {
    let path = tmp_mch("newdoc", &mch_text("12000"));
    let mut state = State::new();
    state.pending.push_back(CommandKind::LoadMachineFile(path.clone()));
    state.drain_actions();
    assert!(machine::of(&state.world).1.is_some());
    state.pending.push_back(CommandKind::NewDocument);
    // The mount is unsaved work: New waits for the prompt's answer (#107).
    state.pending.push_back(CommandKind::ResolveUnsaved(UnsavedChoice::DontSave));
    state.drain_actions();
    assert!(
        machine::of(&state.world).1.is_none(),
        "a fresh blank never inherits the last document's limits"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn new_document_clears_the_component_table() {
    // #4201 review: the table is a document singleton like the machine.
    use camcraft_app::component::{ComponentKind, ToolComponent};
    use camcraft_app::component_geometry::ComponentGeometry;
    use camcraft_app::connection_code::ConnectionCode;
    use camcraft_app::tool_assembly::components;
    let mut state = State::new();
    let code = |t: &str| ConnectionCode::parse(t).expect("connection code");
    let kind = ComponentKind::AdaptiveItem { mcs: code("BT40"), csw: code("CYL 20") };
    let holder = ToolComponent::new("bt40-cyl20", "BT40 CYL 20", kind).expect("holder");
    let geometry = ComponentGeometry::axial("CSW", 50.0, None).expect("geometry");
    let upsert = camcraft_app::commands::UpsertDocumentComponent::new(&state.world, holder, geometry).expect("upsert");
    state.history.execute(&state.world, upsert);
    assert_eq!(components(&state.world).len(), 1, "the row landed");
    state.pending.push_back(CommandKind::NewDocument);
    state.pending.push_back(CommandKind::ResolveUnsaved(UnsavedChoice::DontSave));
    state.drain_actions();
    assert!(components(&state.world).is_empty(), "new document must not retain old components");
}

#[test]
fn the_machine_vote_joins_the_deviate_clause() {
    // The vote is pure (the readout law): no window, and the same
    // program_ops gate the sim walks.
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.pending.push_back(CommandKind::AddTool {
        name: "EM-0400-2FL".into(),
        tool: catalog_tool("EM-0400-2FL"),
    });
    state.drain_actions();
    state.pending.push_back(CommandKind::CreateOperation {
        name: "Face1".into(),
        tool: "EM-0400-2FL".into(),
        src: SrcRef::Stock,
        params: OpParams::Face { floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None,
            tilt: None,
            stepover: 3.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(18.0),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        },
    });
    state.pending.push_back(CommandKind::GenerateOperation("Face1".into()));
    state.drain_actions();

    // No machine: no vote. The line never claims a judgment that was
    // not made (the unstated-limit law in sentence form).
    assert!(actions::machine_vote(&state.world).is_none());

    let ok = tmp_mch("vote", &mch_text("12000"));
    state.pending.push_back(CommandKind::LoadMachineFile(ok.clone()));
    state.drain_actions();
    assert_eq!(
        actions::machine_vote(&state.world).as_deref(),
        Some("; machine: within limits"),
        "the reference program is inside the reference machine"
    );

    // A tighter window: the same program speaks up, one problem per
    // op that outruns it.
    let tight = tmp_mch("tight", &mch_text("10000"));
    state.pending.push_back(CommandKind::LoadMachineFile(tight.clone()));
    state.drain_actions();
    assert_eq!(
        actions::machine_vote(&state.world).as_deref(),
        Some("; machine: 1 limit problem(s)"),
        "12000 rpm against a 10000 ceiling"
    );
    let _ = std::fs::remove_file(&ok);
    let _ = std::fs::remove_file(&tight);
}

#[test]
fn the_machine_gate_refuses_the_post_by_name() {
    // Stage D through the ui's door: the same mounted ceiling that
    // earned its Deviate clause now blocks the write, in the one
    // status sentence the shell prints. Nothing is on disk to read
    // back - a refusal never posts.
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.pending.push_back(CommandKind::AddTool {
        name: "EM-0400-2FL".into(),
        tool: catalog_tool("EM-0400-2FL"),
    });
    state.pending.push_back(CommandKind::CreateOperation {
        name: "Face1".into(),
        tool: "EM-0400-2FL".into(),
        src: SrcRef::Stock,
        params: OpParams::Face { floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None,
            tilt: None,
            stepover: 3.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(19.5),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        },
    });
    state.pending.push_back(CommandKind::GenerateOperation("Face1".into()));
    state.drain_actions();

    let tight = tmp_mch("gate", &mch_text("10000"));
    state.pending.push_back(CommandKind::LoadMachineFile(tight.clone()));
    state.drain_actions();

    let nc = std::env::temp_dir().join(format!("camcraft_ui_gate_{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&nc);
    state.pending.push_back(CommandKind::PostProgramFile(nc.clone()));
    state.drain_actions();
    assert!(
        state.post_refusal.as_ref().is_some_and(|r| r.reason.contains("post blocked - machine TestMill 1: 1 limit problem(s)")),
        "the refusal names the machine and the count: {:?}",
        state.post_refusal
    );
    // #6185: the status line says only the state; the reason is the window's.
    assert_eq!(state.status, "Post refused (nothing was written)");
    assert!(!nc.exists(), "the gate wrote nothing");
    // #6239: the status line says only the state, with no path (owner rule #6176).
    assert!(state.status.ends_with(" (nothing was written)"), "{}", state.status);
    assert!(!state.status.contains(&nc.display().to_string()), "{}", state.status);

    // Within limits the same click posts - the gate opens without
    // re-planning anything.
    let ok = tmp_mch("gate-ok", &mch_text("12000"));
    state.pending.push_back(CommandKind::LoadMachineFile(ok.clone()));
    state.drain_actions();
    state.pending.push_back(CommandKind::PostProgramFile(nc.clone()));
    state.drain_actions();
    assert!(state.status.starts_with("posted "), "{}", state.status);
    assert!(nc.exists());
    let _ = std::fs::remove_file(&nc);
    let _ = std::fs::remove_file(&ok);
    let _ = std::fs::remove_file(&tight);
}

/// #3792: the catalog add says at once that the tool's speed is above the
/// mounted machine's maximum. A tool inside the range adds no such line.
#[test]
fn adding_a_tool_above_the_machines_speed_says_so_in_the_status() {
    let path = tmp_mch("addwarn", &mch_text("10000"));
    let mut state = State::new();
    state.pending.push_back(CommandKind::LoadMachineFile(path.clone()));
    state.pending.push_back(CommandKind::AddTool { name: "EM-0300-2FL".into(), tool: catalog_tool("EM-0300-2FL") });
    state.drain_actions();
    assert!(
        state.status.starts_with("tool EM-0300-2FL added (T1) - ")
            && state.status.contains("EM-0300-2FL runs 15000 rpm, above the ")
            && state.status.ends_with("'s 10000 - the post will be held; set the speed of the tool's row for the material (edit_tool), or the operation's own spindle speed, or apply_cutting_data"),
        "{}",
        state.status
    );
    state.pending.push_back(CommandKind::AddTool { name: "EM-1000-4FL".into(), tool: catalog_tool("EM-1000-4FL") });
    state.drain_actions();
    assert!(state.status.starts_with("tool EM-1000-4FL added (T2)") && !state.status.contains("rpm"), "{}", state.status);
    let _ = std::fs::remove_file(&path);
}

/// #6537: the tool library's Catalog Add holds a catalog speed above the
/// machine's maximum to it, with the feed scaled, and the status says so.
#[test]
fn a_catalog_add_holds_the_speed_to_the_machine_and_says_so() {
    let path = tmp_mch("addclamp", &mch_text("10000"));
    let mut state = State::new();
    state.pending.push_back(CommandKind::LoadMachineFile(path.clone()));
    let catalog = catalog_tool("EM-0300-2FL");
    assert!(catalog.rpm > 10000.0, "the catalog tool starts above the limit: {}", catalog.rpm);
    state.pending.push_back(CommandKind::AddCatalogTool { name: "EM-0300-2FL".into(), tool: catalog.clone() });
    state.drain_actions();
    assert!(
        state.status.starts_with("tool EM-0300-2FL added (T1) - ")
            && state.status.contains("catalog speed 15000 rpm held to the")
            && state.status.contains("feed 900 -> 600")
            && !state.status.contains("will be held"),
        "{}",
        state.status
    );
    let e = camcraft_app::model::find_by_name(&state.world, "EM-0300-2FL").expect("added");
    let tool = camcraft_app::model::tool_of(&state.world, &e).expect("a tool");
    assert_eq!((tool.rpm, tool.feed), (10000.0, 600.0));
    // One undo step takes the tool away: no state of the clamp is left over.
    state.pending.push_back(CommandKind::Undo);
    state.drain_actions();
    assert!(camcraft_app::model::find_by_name(&state.world, "EM-0300-2FL").is_none());
    let _ = std::fs::remove_file(&path);
}

/// #6239: both post doors (one file, a folder) end the status line with the
/// same short state, and the old file at the target stays as it was.
#[test]
fn a_refused_post_ends_the_status_line_with_the_state_only() {
    let dir = std::env::temp_dir().join(format!("camcraft_ui_refusal_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp folder");
    let old = dir.join("job.nc");
    std::fs::write(&old, "OLD").expect("old file");
    let mut state = State::new();
    state.pending.push_back(CommandKind::PostProgramFile(old.clone()));
    state.drain_actions();
    assert_eq!(state.status, "Post refused (nothing was written)", "{}", state.status);
    assert_eq!(std::fs::read_to_string(&old).expect("read"), "OLD");
    state.pending.push_back(CommandKind::PostProgramFolder(dir.clone()));
    state.drain_actions();
    assert_eq!(state.status, "Post refused (nothing was written)", "{}", state.status);
    assert!(state.post_refusal.is_some(), "a per-operation refusal has its window and card row");
    assert!(!state.status.contains(&dir.display().to_string()), "{}", state.status);
    assert_eq!(std::fs::read_to_string(&old).expect("read"), "OLD");
    let _ = std::fs::remove_dir_all(&dir);
}
