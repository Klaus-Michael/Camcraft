//! #3124: a machine file states the coolant new operations start on
//! (`tool_station.default_coolant`); the Grbl, grblHAL, TinyG and Sienci
//! AltMill routers state Off, so a new op there posts no M7 / M8. A
//! project keeps the key in its embedded machine (the shipped router
//! example included), and every machine door judges a stored default.
//! A stated default the coolant list cannot post refuses the file by
//! name; an empty list takes a stated Flood, as `machine_default` does.
//!
//! Provenance: our own tests over our own machine files, fixtures and
//! posts; RS-274 M7 / M8 / M9.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, LoadMachine, SetStock};
use camcraft_app::machine::{parse_mch, Machine};
use camcraft_app::operation::{CoolantMode, Height, OpParams, SrcRef};
use camcraft_app::post::{self, cnc};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

fn face_params(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false, blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A world with `machine` mounted FIRST, then one generated face op
/// (`Face1`), its coolant left as the machine's default unless `ask`.
fn one_face(machine: Machine, ask: Option<CoolantMode>) -> World {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, LoadMachine::new(&world, "default.mch".into(), Some(machine)).expect("sane"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    history.execute(&world, stock.expect("box stock"));
    let t = "EM-0600-4FL";
    let tool = catalog().into_iter().find(|(n, _)| *n == t).map(|(_, t)| t).expect("catalog entry");
    history.execute(&world, AddTool::new(&world, t, tool).expect("catalog tool"));
    let cmd = CreateOperation::new(&world, "Face1", t, SrcRef::Stock, face_params(19.5));
    history.execute(&world, cmd.expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    if let Some(c) = ask {
        history.execute(&world, EditOperationParams::with_coolant(&world, "Face1", c).expect("coolant edit"));
    }
    world
}

fn op_coolant(world: &World) -> CoolantMode {
    camcraft_app::model::find_by_name(world, "Face1")
        .and_then(|e| camcraft_app::model::operation_of(world, &e))
        .map(|o| o.coolant)
        .expect("the op")
}

fn post_with(world: &World, name: &str) -> post::PostOutput {
    let records = posting::stream_records(world).expect("a fresh world streams");
    let script = posting::builtin_post_text(name).expect("a built-in");
    post::post(script, &posting::machine_value(world), &cnc::serialize(&records)).expect("the script runs")
}

fn lines_with(program: &str, code: &str) -> usize {
    program.lines().filter(|l| l.split_whitespace().any(|w| w.trim_end_matches('*') == code)).count()
}

/// #3124: the shipped hobby router files and the post each one names.
const HOBBY: [(&str, &str); 9] = [
    ("Grbl 3-axis", "Grbl 1.1"),
    ("Grbl 4-axis", "Grbl 1.1"),
    ("FluidNC 4-axis", "FluidNC"),
    ("grblHAL 3-axis", "grblHAL"),
    ("grblHAL 4-axis", "grblHAL"),
    ("TinyG 3-axis", "TinyG"),
    ("Sienci AltMill 2x4", "grblHAL"),
    ("Sienci AltMill 4x4", "grblHAL"),
    ("Sienci AltMill 4x8", "grblHAL"),
];

fn shipped(name: &str) -> Machine {
    let text = posting::builtin_machine_text(name).expect("shipped");
    parse_mch(text).expect("the shipped machine parses")
}

#[test]
fn a_new_op_on_a_hobby_router_posts_no_coolant_until_it_asks() {
    // #3124: these routers list Flood M8 and Mist M7 (the controller has
    // the pins), but most have no flood coolant. A new op starts on Off,
    // so its first post writes no M7 and no M8.
    for (machine, post_name) in HOBBY {
        let world = one_face(shipped(machine), None);
        let out = post_with(&world, post_name);
        assert!(out.warnings.is_empty(), "{machine}: {:?}", out.warnings);
        assert_eq!(lines_with(&out.program, "M8"), 0, "{machine}: a new op posts no flood:\n{}", out.program);
        assert_eq!(lines_with(&out.program, "M7"), 0, "{machine}: a new op posts no mist:\n{}", out.program);
        assert_eq!(op_coolant(&world), CoolantMode::Off, "{machine}: the machine's declared default");
        // The coolant stays on offer: an op that asks for flood posts M8.
        let world = one_face(shipped(machine), Some(CoolantMode::Flood));
        let out = post_with(&world, post_name);
        assert!(out.warnings.is_empty(), "{machine}: {:?}", out.warnings);
        assert_eq!(lines_with(&out.program, "M8"), 1, "{machine}: a flood ask:\n{}", out.program);
    }
}

const DECLARED: &str = r#"{
  "general": { "model": "Declared", "kind": "mill" },
  "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
    { "id": "base", "type": "table", "parts": [
      { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -100, "max": 100 }, "parts": [
        { "id": "y", "name": "Y", "type": "linear", "travel": { "min": -300, "max": 300 }, "parts": [
          { "id": "x", "name": "X", "type": "linear", "travel": { "min": -300, "max": 300 } } ] } ] },
      { "id": "head", "type": "head", "spindle": { "min_speed": 1000, "max_speed": 24000 },
        "tool_station": { "coolants": [ { "name": "Flood", "mCode": "M8" }, { "name": "Mist", "mCode": "M7" } ]
        __DEFAULT__ } }
    ] }
  ] } }
}"#;

fn declaring(word: &str) -> String {
    DECLARED.replace("__DEFAULT__", &format!(", \"default_coolant\": \"{word}\""))
}

#[test]
fn a_declared_default_coolant_wins_over_flood_wins() {
    // #3124: a machine file can state the coolant that new operations
    // start on, apart from the codes it can write.
    let undeclared = parse_mch(&DECLARED.replace("__DEFAULT__", "")).expect("parses");
    assert_eq!(one_face_coolant(undeclared), CoolantMode::Flood, "unstated: flood wins, as before");
    for (word, mode) in [("Off", CoolantMode::Off), ("off", CoolantMode::Off), ("Mist", CoolantMode::Mist), ("Flood", CoolantMode::Flood)] {
        let m = parse_mch(&declaring(word)).unwrap_or_else(|e| panic!("{word}: {e}"));
        assert_eq!(one_face_coolant(m), mode, "{word}");
    }
}

#[test]
fn a_default_coolant_the_file_cannot_post_refuses_the_file_by_name() {
    // A garbled word, or a mode the coolant list does not code, is never
    // read as unstated: the file is refused by name.
    for word in ["Brine", "Air", "Through-tool", ""] {
        let err = parse_mch(&declaring(word)).expect_err(word);
        assert!(err.contains("default_coolant"), "{word}: {err}");
    }
    let number = DECLARED.replace("__DEFAULT__", ", \"default_coolant\": 8");
    assert!(parse_mch(&number).expect_err("a number").contains("default_coolant"));
}

fn one_face_coolant(machine: Machine) -> CoolantMode {
    op_coolant(&one_face(machine, None))
}

#[test]
fn industrial_mills_keep_flood_as_the_new_op_coolant() {
    // #3124 changes the hobby routers only: a shipped mill file that
    // states no default still starts new ops on Flood and posts one M8.
    let default_vmc = parse_mch(&posting::default_mch_text().expect("default machine")).expect("parses");
    assert_eq!(default_vmc.default_coolant, None, "the default VMC states no default");
    assert_eq!(op_coolant(&one_face(default_vmc, None)), CoolantMode::Flood, "the default VMC");
    for (label, machine, post_name) in [
        ("Haas VF-2", shipped("Haas VF-2"), "Haas"),
        ("Tormach 770M", shipped("Tormach 770M"), "Tormach PathPilot"),
    ] {
        assert_eq!(machine.default_coolant, None, "{label}: states no default");
        let world = one_face(machine, None);
        assert_eq!(op_coolant(&world), CoolantMode::Flood, "{label}");
        let out = post_with(&world, post_name);
        // The face op's catalog speed passes the VF-2's spindle maximum;
        // that warning is not this suite's law. No coolant warning is.
        assert!(!out.warnings.iter().any(|w| w.contains("coolant")), "{label}: {:?}", out.warnings);
        assert_eq!(lines_with(&out.program, "M8"), 1, "{label}:\n{}", out.program);
    }
}

fn temp_project(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft_3124_{tag}_{}.camproj", std::process::id()))
}

/// A second face op, created in `world` (its machine already mounted).
fn add_face(world: &World, name: &str) -> CoolantMode {
    let mut history = History::default();
    let cmd = CreateOperation::new(world, name, "EM-0600-4FL", SrcRef::Stock, face_params(19.0));
    history.execute(world, cmd.expect("create"));
    camcraft_app::model::find_by_name(world, name)
        .and_then(|e| camcraft_app::model::operation_of(world, &e))
        .map(|o| o.coolant)
        .expect("the new op")
}

#[test]
fn a_saved_project_keeps_the_declared_default_for_new_ops() {
    // #3124: a project embeds its machine. The declared default is saved
    // with it, so a new op in the reopened project still starts on Off
    // and posts no M8.
    let path = temp_project("roundtrip");
    camcraft_app::project::save(&one_face(shipped("Grbl 3-axis"), None), &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("saved");
    assert!(text.contains("\"default_coolant\": \"off\""), "the embedded machine keeps its default:\n{text}");
    let world = new_world();
    camcraft_app::project::load(&world, &path).expect("reopen");
    let _ = std::fs::remove_file(&path);
    assert_eq!(op_coolant(&world), CoolantMode::Off, "the stored op keeps its coolant");
    assert_eq!(add_face(&world, "Face2"), CoolantMode::Off, "a new op after the reopen");
    history_generate(&world, "Face2");
    let out = post_with(&world, "Grbl 1.1");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(lines_with(&out.program, "M8"), 0, "{}", out.program);
    assert_eq!(lines_with(&out.program, "M7"), 0, "{}", out.program);
}

fn history_generate(world: &World, name: &str) {
    History::default().execute(world, GenerateOperation::new(world, name).expect("generate"));
}

#[test]
fn the_shipped_router_example_starts_new_ops_on_off() {
    // #3124: the router guide's example embeds the Sienci AltMill 4x4; a
    // first-time user who opens it and adds an op gets Off, not Flood.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/first-router-part.camproj");
    let world = new_world();
    camcraft_app::project::load(&world, &path).expect("the example opens");
    let (_, m) = camcraft_app::machine::of(&world);
    assert_eq!(m.and_then(|m| m.default_coolant), Some(CoolantMode::Off), "the embedded machine states Off");
    assert_eq!(add_face(&world, "Face9"), CoolantMode::Off);
}

/// A machine with its coolant list (and default) at the tooling root.
const ROOT_LIST: &str = r#"{
  "general": { "model": "RootList", "kind": "mill" },
  "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
    { "id": "base", "type": "table", "parts": [
      { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -100, "max": 100 }, "parts": [
        { "id": "y", "name": "Y", "type": "linear", "travel": { "min": -300, "max": 300 }, "parts": [
          { "id": "x", "name": "X", "type": "linear", "travel": { "min": -300, "max": 300 } } ] } ] },
      { "id": "head", "type": "head", "spindle": { "min_speed": 1000, "max_speed": 24000 } }
    ] }
  ] } },
  "tooling": { "coolants": [ { "name": "Flood", "mCode": "M8" } ], "default_coolant": __WORD__ }
}"#;

#[test]
fn the_default_coolant_reads_at_the_tooling_root_and_follows_the_post_resolution() {
    let root = |word: &str| parse_mch(&ROOT_LIST.replace("__WORD__", word));
    assert_eq!(root("\"Off\"").expect("parses").default_coolant, Some(CoolantMode::Off), "a root list's default");
    let err = root("\"Mist\"").expect_err("no mist on the list");
    assert!(err.contains("tooling.default_coolant") && err.contains("Mist"), "{err}");
    // A shop's own coded name is its flood, as the posts read it.
    let shop = DECLARED
        .replace(r#"{ "name": "Flood", "mCode": "M8" }, { "name": "Mist", "mCode": "M7" }"#, r#"{ "name": "Brine", "mCode": "M51" }"#)
        .replace("__DEFAULT__", ", \"default_coolant\": \"Flood\"");
    assert_eq!(parse_mch(&shop).expect("a shop flood").default_coolant, Some(CoolantMode::Flood));
    // A codeless entry posts nothing, so it cannot be the default.
    let codeless = DECLARED
        .replace(r#"{ "name": "Mist", "mCode": "M7" }"#, r#""Mist""#)
        .replace("__DEFAULT__", ", \"default_coolant\": \"Mist\"");
    let err = parse_mch(&codeless).expect_err("a codeless mist");
    assert!(err.contains("tool_station.default_coolant") && err.contains("Mist"), "{err}");
    // The refusal spells the word the file takes.
    let err = parse_mch(&declaring("Through-tool")).expect_err("no through-tool entry");
    assert!(err.contains("Through-tool:"), "{err}");
    // The machine editor names the key, not a bare file refusal.
    let refusals = camcraft_app::machine::validate::validate_text(&declaring("Air"));
    assert!(refusals.iter().any(|r| r.key == "tool_station.default_coolant"), "{refusals:?}");
}

#[test]
fn a_stored_default_the_list_cannot_post_is_refused_at_every_door() {
    // A project file or an edit_machine patch never passes the .mch
    // reader; the machine door judges the stored default too.
    let mut m = shipped("Grbl 3-axis");
    m.default_coolant = Some(CoolantMode::Air);
    assert!(!m.is_sane());
    let err = m.default_coolant_refusal().expect("refused");
    assert!(err.contains("tool_station.default_coolant") && err.contains("Air"), "{err}");
    let world = new_world();
    let refused = LoadMachine::new(&world, "grbl.mch".into(), Some(m)).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(refused.contains("default_coolant"), "LoadMachine (and so edit_machine) refuses: {refused}");
    let mut ok = shipped("Grbl 3-axis");
    ok.default_coolant = Some(CoolantMode::Mist);
    assert!(ok.is_sane() && ok.default_coolant_refusal().is_none(), "a coded mist reads");
}

/// `DECLARED` with an empty coolant list (`"coolants": []`).
fn empty_list(default: &str) -> String {
    DECLARED
        .replace(r#"{ "name": "Flood", "mCode": "M8" }, { "name": "Mist", "mCode": "M7" }"#, "")
        .replace("__DEFAULT__", default)
}

#[test]
fn a_stated_flood_on_an_empty_list_reads_as_the_unstated_default() {
    // An empty list is a machine that states no coolant: `machine_default`
    // starts it on Flood and the posts refuse no flood ask there, so a
    // stated Flood is accepted and posts exactly what the unstated file
    // does. The posts write no M8 on an empty list (their unstated-list
    // law), with no warning.
    assert_eq!(CoolantMode::machine_default(&[]), CoolantMode::Flood);
    let stated = parse_mch(&empty_list(", \"default_coolant\": \"Flood\"")).expect("a stated flood on an empty list");
    assert!(stated.coolants.is_empty());
    assert_eq!(stated.default_coolant, Some(CoolantMode::Flood));
    let unstated = parse_mch(&empty_list("")).expect("parses");
    for name in ["Grbl 1.1", "grblHAL", "TinyG", "Fanuc", "Haas", "Mazak"] {
        let world = one_face(stated.clone(), None);
        assert_eq!(op_coolant(&world), CoolantMode::Flood, "{name}");
        let out = post_with(&world, name);
        assert!(!out.warnings.iter().any(|w| w.contains("coolant")), "{name}: {:?}", out.warnings);
        let before = post_with(&one_face(unstated.clone(), None), name);
        assert_eq!(out.program, before.program, "{name}: the same program as the unstated file");
        assert_eq!(lines_with(&out.program, "M8"), 0, "{name}: no code stated, none posted:\n{}", out.program);
    }
}

#[test]
fn a_stated_mist_on_an_empty_list_is_still_refused() {
    // `machine_default` never starts an empty-list machine on Mist, and the
    // posts refuse a mist ask there: a stated Mist refuses the file by name.
    let err = parse_mch(&empty_list(", \"default_coolant\": \"Mist\"")).expect_err("no mist on an empty list");
    assert!(err.contains("tool_station.default_coolant") && err.contains("Mist"), "{err}");
    let refusals = camcraft_app::machine::validate::validate_text(&empty_list(", \"default_coolant\": \"Mist\""));
    assert!(refusals.iter().any(|r| r.key == "tool_station.default_coolant"), "{refusals:?}");
    let world = one_face(parse_mch(&empty_list("")).expect("parses"), Some(CoolantMode::Mist));
    let out = post_with(&world, "Grbl 1.1");
    assert!(out.warnings.iter().any(|w| w.contains("no mist coolant code")), "{:?}", out.warnings);
}
