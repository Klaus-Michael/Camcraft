//! Provenance: our own setup creation and catalogue assignment tests for #6570.

use std::io::Write;
use std::process::{Command, Stdio};

use camcraft_app::commands::{CreateSetup, History, LoadMachine, SetSetupMachine};
use camcraft_app::machine::library::MachineSource;
use camcraft_app::schema::PostRef;
use camcraft_app::world::new_world;
use camcraft_app::{posting, prefs, project, recent, setup, setup_mount};
use serde_json::{Value, json};

const NAMED_MACHINE: &str = "grblHAL 3-axis";
const OTHER_MACHINE: &str = "VMC 3-axis";

#[test]
fn first_default_matches_manual_assignment_and_undoes_in_one_step() {
    let world = new_world();
    let mut history = History::default();
    let before = project::save_text(&world).expect("save before creation");
    let mut create = CreateSetup::new(&world, None, None).expect("create first setup");
    create.try_default_machine(&world, || Ok(MachineSource::Builtin(NAMED_MACHINE))).expect("assign default");
    assert_eq!(project::save_text(&world).expect("save before apply"), before);
    history.execute(&world, create);
    assert_eq!(setup_mount::document_machine(&world).0, posting::builtin_path(NAMED_MACHINE));
    assert_eq!(setup_mount::post_of(&world, Some("Setup1")), PostRef::Named("grblHAL".into()));
    let automatic = project::save_text(&world).expect("save default");

    let manual = new_world();
    let mut manual_history = History::default();
    manual_history.execute(&manual, CreateSetup::new(&manual, None, None).expect("create first setup"));
    let pick = LoadMachine::from_catalogue(&manual, &MachineSource::Builtin(NAMED_MACHINE)).expect("manual pick");
    manual_history.execute(&manual, pick);
    assert_eq!(project::save_text(&manual).expect("save manual pick"), automatic);

    assert!(history.undo(&world));
    assert_eq!(project::save_text(&world).expect("save undo"), before);
    assert!(history.redo(&world));
    assert_eq!(project::save_text(&world).expect("save redo"), automatic);
}

#[test]
fn later_default_owns_its_machine_and_post_after_the_source_file_is_gone() {
    let dir = tempfile::tempdir().expect("machine source folder");
    let path = dir.path().join("shop.mch");
    let source_text = posting::builtin_machine_text(NAMED_MACHINE).expect("shipped machine fixture");
    std::fs::write(&path, source_text).expect("write the default .mch");
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, None, None).expect("create first setup"));
    let before = project::save_text(&world).expect("save before second setup");

    let mut create = CreateSetup::new(&world, None, None).expect("create second setup");
    let source = MachineSource::File(path.clone());
    create.try_default_machine(&world, || Ok(source.clone())).expect("assign default");
    history.execute(&world, create);
    assert_eq!(setup_mount::document_machine(&world), (String::new(), None));
    assert_eq!(setup_mount::machine_of(&world, Some("Setup1")), (String::new(), None));
    assert_eq!(setup_mount::own_machine(&world, Some("Setup2")).expect("own machine").path, source.mount_path());
    assert_eq!(setup_mount::own_post(&world, Some("Setup2")), Some(PostRef::Named("grblHAL".into())));
    let automatic = project::save_text(&world).expect("save owned machine and post");

    let manual = new_world();
    project::open(&manual, &before).expect("open before second setup");
    let mut manual_history = History::default();
    manual_history.execute(&manual, CreateSetup::new(&manual, None, None).expect("create second setup"));
    let pick = SetSetupMachine::from_catalogue(&manual, "Setup2", &source).expect("manual pick");
    manual_history.execute(&manual, pick);
    assert_eq!(project::save_text(&manual).expect("save manual pick"), automatic);

    std::fs::remove_file(path).expect("remove original .mch");
    assert!(history.undo(&world));
    assert_eq!(project::save_text(&world).expect("save undo"), before);
    assert!(history.redo(&world));
    assert_eq!(project::save_text(&world).expect("save redo"), automatic);
    let reopened = new_world();
    project::open(&reopened, &automatic).expect("open without the original .mch");
    assert_eq!(setup_mount::machine_of(&reopened, Some("Setup2")), setup_mount::machine_of(&world, Some("Setup2")));
    assert_eq!(project::save_text(&reopened).expect("resave without the original .mch"), automatic);
}

#[test]
fn first_and_later_setups_keep_the_inherited_document_machine() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, LoadMachine::builtin(&world, OTHER_MACHINE).expect("mount document machine"));
    let inherited = setup_mount::document_machine(&world);
    for name in ["Setup1", "Setup2"] {
        let mut create = CreateSetup::new(&world, Some(name), None).expect("create setup");
        create.try_default_machine(&world, || panic!("a setup with an inherited machine does not look up a default"))
            .expect("keep the inherited machine");
        history.execute(&world, create);
        assert_eq!(setup_mount::machine_of(&world, Some(name)), inherited);
        assert!(setup_mount::own_machine(&world, Some(name)).is_none());
    }
}

#[test]
fn datum_transfer_keeps_its_mount_and_fresh_setup_does_not_inherit_the_active_own_mount() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, None, None).expect("create source setup"));
    let mut transfer = CreateSetup::new(&world, None, Some("Setup1")).expect("transfer without a mount");
    transfer.try_default_machine(&world, || panic!("datum transfer never looks up a default"))
        .expect("keep the source without a mount");
    history.execute(&world, transfer);
    assert!(setup_mount::machine_of(&world, Some("Setup2")).1.is_none());

    history.execute(&world, SetSetupMachine::builtin(&world, "Setup2", OTHER_MACHINE).expect("mount source machine"));
    let mut transfer = CreateSetup::new(&world, None, Some("Setup2")).expect("transfer with a mount");
    transfer.try_default_machine(&world, || panic!("datum transfer never changes its own machine"))
        .expect("keep the source mount");
    history.execute(&world, transfer);
    let source = setup_mount::machine_of(&world, Some("Setup2"));
    assert_eq!(setup_mount::machine_of(&world, Some("Setup3")), source);

    let mut fresh = CreateSetup::new(&world, None, None).expect("fresh setup");
    fresh.try_default_machine(&world, || Ok(MachineSource::Builtin(NAMED_MACHINE))).expect("assign default");
    history.execute(&world, fresh);
    assert_eq!(setup_mount::machine_of(&world, Some("Setup4")).0, posting::builtin_path(NAMED_MACHINE));
    assert_eq!(setup_mount::machine_of(&world, Some("Setup3")), source);
}

#[test]
fn mcp_and_cli_script_create_the_same_project_bytes_as_legacy_creation() {
    let dir = tempfile::tempdir().expect("private config and project folder");
    let user = prefs::ViewPrefs {
        library: prefs::LibraryPrefs {
            default_machine: Some(posting::builtin_path(NAMED_MACHINE)),
            ..Default::default()
        },
        ..Default::default()
    };
    prefs::save(&dir.path().join(prefs::FILE_NAME), &user).expect("save the active default");
    let world = new_world();
    let mut history = History::default();
    for name in ["Setup1", "Setup2"] {
        history.execute(&world, CreateSetup::new(&world, Some(name), None).expect("unadorned setup create"));
        assert!(setup_mount::machine_of(&world, Some(name)).1.is_none());
    }
    let expected = project::save_text(&world).expect("legacy project bytes");
    assert_eq!(setup::names(&world), ["Setup1", "Setup2"]);

    let mcp_path = dir.path().join("mcp.camproj");
    let requests = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "add_setup", "arguments": {"name": "Setup1"}}}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "add_setup", "arguments": {"name": "Setup2"}}}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "save_project", "arguments": {"path": mcp_path}}}),
    ];
    let mut child = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .env(recent::ENV_VAR, dir.path())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn().expect("run MCP through the CLI");
    {
        let mut stdin = child.stdin.take().expect("MCP stdin pipe");
        for request in &requests {
            writeln!(stdin, "{request}").expect("write MCP request");
        }
    }
    let output = child.wait_with_output().expect("MCP exits");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).expect("MCP replies");
    let replies: Vec<Value> = stdout.lines().map(|line| serde_json::from_str(line).expect("MCP reply")).collect();
    assert_eq!(replies.len(), requests.len(), "{stdout}");
    for reply in replies {
        assert!(reply["result"].is_object() && reply["result"]["isError"] != true, "{reply}");
    }
    assert_eq!(std::fs::read_to_string(mcp_path).expect("MCP project"), expected);

    let script_path = dir.path().join("job.camscript");
    let script_project = dir.path().join("script.camproj");
    let script = format!(
        "cam.call('add_setup', {{name:'Setup1'}}); cam.call('add_setup', {{name:'Setup2'}}); cam.save({});",
        json!(script_project),
    );
    std::fs::write(&script_path, script).expect("write the creation script");
    let output = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .env(recent::ENV_VAR, dir.path())
        .arg("script")
        .arg(script_path)
        .output().expect("run creation script through the CLI");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(std::fs::read_to_string(script_project).expect("script project"), expected);
}
