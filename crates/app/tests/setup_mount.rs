//! #343: each setup's own machine and post. A setup follows the
//! document's mount until it is given its own (`SetSetupMachine` /
//! `SetSetupPost`, undoable); the mounted machine and post are the
//! active setup's. A v54 file opens with every setup following the
//! document and posts byte-identically; a v55 file round-trips the own
//! mounts. Work that crosses mounts is no longer refused (#388): an
//! inactive setup's op generates on its own machine, and a program whose
//! setups disagree on machine or post posts one file per mount (the
//! mill/lathe cases live in `setup_mounts_post.rs`).
//! Provenance: our own fixtures over our own commands; no vendor material.
//!
//! Gate map (#343): covers app::setup_mount, app::commands
//! (SetSetupMachine, SetSetupPost, CreateSetup datum transfer),
//! app::machine, post::machine (of, document_of, kind_of, kind_of_setup), app::posting
//! (post_of, post_setup, post_mounts, verification_report),
//! app::project (SetupDto v55).
//! Lane shape (M4.4): all tests here run in seconds.

#[path = "setup_mount/default_machine.rs"]
mod default_machine;

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::commands::{
    ActivateSetup, AddTool, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History,
    SetSetupMachine, SetSetupPost, SetStock,
};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{machine, posting, setup_mount};

const TOOL: &str = "EM-0400-2FL";

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false, blend_radius: None,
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
    }
}

/// Stock, tool, no document machine (the face sits above a VMC's
/// machine-coordinate stroke), `setups` setups (0 = none), one
/// generated face per setup.
fn doc(setups: usize) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("box stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    if setups == 0 {
        face_op(&world, &mut h, "Face1");
    }
    for i in 1..=setups {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        if i > 1 {
            let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
            h.execute(&world, stock.expect("setup stock"));
        }
        face_op(&world, &mut h, &format!("Face{i}"));
    }
    (world, h)
}

fn face_op(world: &World, h: &mut History, name: &str) {
    let op = CreateOperation::new(world, name, TOOL, SrcRef::Stock, face());
    h.execute(world, op.expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

fn tmp(tag: &str, ext: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("camcraft-343-{tag}-{}.{ext}", std::process::id()));
    path
}

fn saved(world: &World, tag: &str) -> String {
    let path = tmp(tag, "ccam");
    project::save(world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let _ = std::fs::remove_file(&path);
    text
}

fn post(world: &World, tag: &str) -> Result<String, String> {
    let path = tmp(tag, "nc");
    let out = posting::post_setup(world, &path).map(|p| p.program);
    let _ = std::fs::remove_file(&path);
    out
}

#[test]
fn a_v54_file_follows_the_document_mount_and_posts_byte_identically() {
    for setups in [0, 1] {
        let (world, _) = doc(setups);
        let expected = post(&world, &format!("v54-now-{setups}")).expect("posts");
        let now = saved(&world, &format!("v54-{setups}"));
        assert!(!now.contains("\"post\": \"builtin\""), "no own mount is written: {now}");
        let mut v: Value = serde_json::from_str(&now).expect("json");
        v["version"] = json!(54);
        let w = new_world();
        project::open(&w, &serde_json::to_string_pretty(&v).expect("text")).expect("a v54 file opens");
        if setups == 1 {
            assert_eq!(setup_mount::own_machine(&w, Some("Setup1")), None, "follows the document");
            assert_eq!(setup_mount::own_post(&w, Some("Setup1")), None);
        }
        assert_eq!(machine::of(&w), machine::document_of(&w));
        assert_eq!(post(&w, &format!("v54-old-{setups}")).expect("posts"), expected, "byte-identical");
        assert_eq!(saved(&w, &format!("v54-resave-{setups}")), now, "saves as it was, at v55");
    }
}

#[test]
fn a_setups_own_machine_and_post_round_trip_and_undo() {
    let (world, mut h) = doc(1);
    let expected = post(&world, "rt-before").expect("posts");
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770M").expect("own machine"));
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(PostRef::Builtin)).expect("own post"));
    assert_eq!(machine::of(&world).0, posting::builtin_path("Tormach 770M"), "the active setup's machine is mounted");
    assert_eq!(machine::document_of(&world), (String::new(), None), "the document keeps its own");
    let text = saved(&world, "rt");
    assert!(text.contains("\"post\": \"builtin\""), "{text}");
    let w = new_world();
    project::open(&w, &text).expect("a v55 file opens");
    assert_eq!(machine::of(&w).0, posting::builtin_path("Tormach 770M"));
    assert_eq!(setup_mount::own_post(&w, Some("Setup1")), Some(PostRef::Builtin));
    assert_eq!(saved(&w, "rt-resave"), text);
    // Undo both: the setup follows the document again, posting as before.
    h.undo(&world);
    h.undo(&world);
    assert_eq!(setup_mount::own_machine(&world, Some("Setup1")), None);
    assert_eq!(setup_mount::own_post(&world, Some("Setup1")), None);
    assert_eq!(post(&world, "rt-after").expect("posts"), expected);
    // A repeat is refused by name, never a silent no-op in the history.
    let again = SetSetupPost::new(&world, "Setup1", None);
    assert!(again.is_err_and(|e| e.to_string().contains("already follows the document's post")));
    let ghost = SetSetupMachine::builtin(&world, "Setup1", "No such mill");
    assert!(ghost.is_err_and(|e| e.to_string().contains("not in the built-in library")));
    let bad = SetSetupPost::new(&world, "Setup1", Some(PostRef::Named("Nope".into())));
    assert!(bad.is_err_and(|e| e.to_string().contains("not in the registry")));
}

/// Post one file per mount; the texts, files removed.
fn post_mounts(world: &World, tag: &str) -> Vec<String> {
    let files = posting::post_mounts(world, &tmp(tag, "nc")).expect("posts per mount");
    files
        .into_iter()
        .map(|f| {
            let _ = std::fs::remove_file(&f.path);
            f.posted.program
        })
        .collect()
}

fn suppressed(world: &World, h: &mut History, op: &str, on: bool) {
    h.execute(world, EditOperationParams::with_suppressed(world, op, on).expect("suppress"));
}

/// Replaces #343's "two setups on different posts are refused by name":
/// the program posts one file per post, each the setup posted alone, and
/// the inactive setup's op generates without activation.
#[test]
fn two_setups_on_different_posts_post_one_file_each() {
    let (world, mut h) = doc(2);
    let both = post(&world, "two-same").expect("one mount posts");
    h.execute(&world, SetSetupPost::new(&world, "Setup2", Some(PostRef::Named("Haas".into()))).expect("Setup2 posts Haas"));
    // Setup2 is active (the last created): Setup1 follows the Fanuc default.
    // Its op generates where it stands - once "activate 'Setup1' first".
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("an inactive setup's op generates"));
    assert!(
        !posting::verification_gate(&world).iter().any(|p| p.contains("one program is written by one post")),
        "the one-mount clause is retired"
    );
    let files = post_mounts(&world, "two-diff");
    assert_eq!(files.len(), 2, "one file per post");
    // The single-file post names the mounts instead of picking one.
    let why = post(&world, "two-diff-one").expect_err("one file holds one post");
    assert!(why.contains("Setup1 (") && why.contains("Setup2 (") && why.contains("Haas (built-in)"), "{why}");
    // Each file is that setup posted alone, from either side.
    for active in ["Setup1", "Setup2"] {
        h.execute(&world, ActivateSetup::new(&world, Some(active)).expect("activate"));
        assert_eq!(post_mounts(&world, &format!("two-diff-{active}")), files, "activation moves no file");
    }
    suppressed(&world, &mut h, "Face2", true);
    assert_eq!(post(&world, "alone-1").expect("Setup1 alone"), files[0]);
    suppressed(&world, &mut h, "Face2", false);
    suppressed(&world, &mut h, "Face1", true);
    assert_eq!(post(&world, "alone-2").expect("Setup2 alone"), files[1]);
    assert_ne!(files[0], files[1], "Fanuc and Haas write different programs");
    suppressed(&world, &mut h, "Face1", false);
    // Giving it back to the document posts the same program as before.
    h.execute(&world, SetSetupPost::new(&world, "Setup2", None).expect("follow the document"));
    assert_eq!(post(&world, "two-back").expect("posts"), both);
    assert_eq!(post_mounts(&world, "two-back-mounts"), vec![both], "one mount, one file");
}

/// Replaces #343's "two setups on different machines are refused by
/// name": the ribbon reads the active setup's kind, every op law its own.
#[test]
fn two_setups_on_different_machines_are_judged_on_their_own_and_the_ribbon_follows_the_active() {
    let (world, mut h) = doc(2);
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Lathe").expect("Setup2 on a lathe"));
    assert_eq!(machine::kind_of(&world), machine::Kind::Lathe, "Setup2 is active: the ribbon reads a lathe");
    assert_eq!(machine::kind_of_setup(&world, Some("Setup1")), machine::Kind::Mill, "Setup1's op is a mill's");
    assert!(
        !posting::verification_gate(&world).iter().any(|p| p.contains("is machined on")),
        "no setup is refused for its machine"
    );
    // A new op joins the active setup: the family gate reads ITS machine.
    let refused = CreateOperation::new(&world, "Face3", TOOL, SrcRef::Stock, face());
    assert!(refused.is_err_and(|e| e.to_string().contains("milling work")), "a face on the lathe setup");
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    assert_eq!(machine::kind_of(&world), machine::Kind::Mill);
    h.execute(&world, CreateOperation::new(&world, "Face3", TOOL, SrcRef::Stock, face()).expect("a face on the mill"));
    assert_eq!(machine::kind_of_setup(&world, Some("Setup2")), machine::Kind::Lathe);
}

#[test]
fn the_same_own_post_on_every_setup_posts_like_the_document() {
    let (world, mut h) = doc(2);
    let expected = post(&world, "same-before").expect("posts");
    for s in ["Setup1", "Setup2"] {
        h.execute(&world, SetSetupPost::new(&world, s, Some(PostRef::Builtin)).expect("own post"));
    }
    assert_eq!(post(&world, "same-after").expect("one mount posts"), expected);
}

#[test]
fn a_datum_transfer_keeps_the_source_setups_mount() {
    let (world, mut h) = doc(1);
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(PostRef::Named("Haas".into()))).expect("own post"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("datum transfer"));
    assert_eq!(setup_mount::own_post(&world, Some("Setup2")), Some(PostRef::Named("Haas".into())));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("fresh setup"));
    assert_eq!(setup_mount::own_post(&world, Some("Setup3")), None, "a fresh setup follows the document");
}

/// #6570: [`setup_mount::MachineUse`] holds until a fact that decides the
/// machines in use changes, and a new read then states them.
#[test]
fn the_machines_in_use_hold_until_one_of_them_changes() {
    let (world, mut h) = doc(2);
    let mut used = setup_mount::MachineUse::read(&world);
    assert!(used.holds(&world));
    assert!(used.mounted.is_empty() && used.paths.is_empty(), "no machine: {used:?}");
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(PostRef::Builtin)).expect("own post"));
    assert!(used.holds(&world), "a post is no machine");
    let lathe = posting::builtin_path("Lathe");
    type Step<'a> = (&'a str, Box<dyn Fn(&World, &mut History) + 'a>, &'a str, usize);
    let steps: [Step<'_>; 5] = [
        ("an own machine", Box::new(|w, h| h.execute(w, SetSetupMachine::builtin(w, "Setup2", "Lathe").expect("own"))), &lathe, 1),
        ("the active setup", Box::new(|w, h| h.execute(w, ActivateSetup::new(w, Some("Setup1")).expect("activate"))), "", 1),
        ("a new setup", Box::new(|w, h| h.execute(w, CreateSetup::new(w, None, None).expect("create"))), "", 1),
        ("the document's machine", Box::new(|w, _| machine::set(w, "shop.mch", None)), "shop.mch", 2),
        ("an undo", Box::new(|w, h| _ = h.undo(w)), "shop.mch", 2),
    ];
    for (what, step, mounted, paths) in steps {
        step(&world, &mut h);
        assert!(!used.holds(&world), "{what}");
        used = setup_mount::MachineUse::read(&world);
        assert!(used.holds(&world), "{what}");
        assert_eq!((used.mounted.as_str(), used.paths.len()), (mounted, paths), "{what}");
        assert_eq!(used.mounted, machine::of(&world).0, "{what}");
    }
}

/// The setup's own machine record (`path` and `machine`), never the document's.
fn setup_machine_record(v: &mut Value) -> &mut serde_json::Map<String, Value> {
    fn find(v: &Value, at: String, root: bool) -> Option<String> {
        match v {
            Value::Object(o) if !root && o.contains_key("path") && o.get("machine").is_some_and(Value::is_object) => Some(at),
            Value::Object(o) => o
                .iter()
                .filter(|(k, _)| !(root && k.as_str() == "machine"))
                .find_map(|(k, x)| find(x, format!("{at}/{}", k.replace('~', "~0").replace('/', "~1")), false)),
            Value::Array(a) => a.iter().enumerate().find_map(|(i, x)| find(x, format!("{at}/{i}"), false)),
            _ => None,
        }
    }
    let at = find(v, String::new(), true).expect("the setup states its own machine");
    v.pointer_mut(&at).and_then(Value::as_object_mut).expect("the record")
}

/// #8342: a misspelled key in a setup's own machine record refuses the file by
/// name; it never opens as a setup that mounts no machine. The two known keys
/// still open as before.
#[test]
fn a_misspelled_key_in_a_setups_machine_record_refuses_the_file() {
    let (world, mut h) = doc(1);
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770M").expect("own machine"));
    let text = saved(&world, "misspelled");
    let w = new_world();
    project::open(&w, &text).expect("the file as saved opens");
    let mut v: Value = serde_json::from_str(&text).expect("json");
    let record = setup_machine_record(&mut v);
    let machine = record.remove("machine").expect("machine key");
    record.insert("machien".into(), machine);
    let bad = serde_json::to_string_pretty(&v).expect("text");
    let err = project::open(&new_world(), &bad).expect_err("a misspelled key must refuse");
    assert!(err.to_string().contains("machien"), "{err}");
    // `machine` absent (a setup that mounts no machine on purpose) still opens.
    let mut v: Value = serde_json::from_str(&text).expect("json");
    setup_machine_record(&mut v).remove("machine");
    project::open(&new_world(), &serde_json::to_string_pretty(&v).expect("text")).expect("no machine key opens");
}
