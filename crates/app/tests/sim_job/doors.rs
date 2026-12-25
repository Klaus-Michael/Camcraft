//! #2588: the destination of a sim job, and the CLI and MCP doors that write
//! the same files as the function.
//! Provenance: the documents of `../sim_job.rs`.
//!
//! Gate map (#2588): covers app::sim_job, app::cli_exports,
//! app::mcp::sim_job_tools.

use std::path::Path;

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::commands::{CreateOperation, CreateSetup, History};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::sim_job::export_sim_job;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use camcraft_app::{mcp, project};

use super::{EM, Tmp, add_tool, catalog_tool, document, export, files, generate, stock};

#[test]
fn an_empty_directory_is_filled_and_a_used_one_is_left_alone() {
    let (world, _h) = document();
    let tmp = Tmp::new("dest");
    let empty = tmp.join("empty");
    std::fs::create_dir(&empty).expect("dir");
    export(&world, &empty);

    let used = tmp.join("used");
    std::fs::create_dir(&used).expect("dir");
    std::fs::write(used.join("keep.txt"), "mine").expect("file");
    let why = export_sim_job(&world, None, &used).expect_err("refused");
    assert!(why.contains("used") && why.contains("give a new or empty directory"), "{why}");
    assert_eq!(files(&used).keys().collect::<Vec<_>>(), ["keep.txt"]);

    let file = tmp.join("file");
    std::fs::write(&file, "mine").expect("file");
    let why = export_sim_job(&world, None, &file).expect_err("refused");
    assert!(why.contains("not a directory"), "{why}");
    assert_eq!(std::fs::read_to_string(&file).expect("kept"), "mine");

    let why = export_sim_job(&world, None, &tmp.join("no/such/job")).expect_err("refused");
    assert!(why.contains("could not write"), "{why}");
    assert_eq!(tmp.names(), ["empty", "file", "used"]);
}

/// One Face on box stock: a document with no part model.
fn partless() -> World {
    let world = new_world();
    let mut h = History::default();
    stock(&world, &mut h, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Point3::new(0.0, 0.0, 0.0));
    add_tool(&world, &mut h, EM, catalog_tool(EM));
    let face = OpParams::Face {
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
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face1", EM, SrcRef::Stock, face).expect("face"));
    generate(&world, &mut h, "Face1");
    world
}

#[test]
fn a_document_without_operations_or_a_part_is_refused() {
    let tmp = Tmp::new("bare");
    let why = export_sim_job(&new_world(), None, &tmp.join("job")).expect_err("nothing to export");
    assert!(why.contains("no operations"), "{why}");
    let why = export_sim_job(&partless(), None, &tmp.join("job")).expect_err("no part");
    assert!(why.contains("no part model"), "{why}");
    assert!(tmp.names().is_empty());
}

#[test]
fn the_cli_verb_writes_the_files_of_the_function() {
    let (world, mut h) = document();
    let tmp = Tmp::new("cli");
    let cc = tmp.join("job.camproj");
    project::save(&world, &cc).expect("save");
    export_sim_job(&world, None, &tmp.join("direct")).expect("exports");
    let cli = |project: &Path, rest: &[&str]| {
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_camcraft-cli"));
        cmd.arg("sim-job").arg(project).args(rest);
        let o = cmd.output().expect("the CLI runs");
        (o.status.code(), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    let out = tmp.join("cli");
    let out = out.to_str().expect("utf8");
    let (code, err) = cli(&cc, &["-o", out]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(files(&tmp.join("cli")), files(&tmp.join("direct")));

    let (code, err) = cli(&cc, &["-o", out]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("not empty"), "{err}");
    assert_eq!(cli(&cc, &[]).0, Some(2));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    let two = tmp.join("two.camproj");
    project::save(&world, &two).expect("save");
    let other = tmp.join("other");
    let other = other.to_str().expect("utf8");
    let (code, err) = cli(&two, &["-o", other]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("Setup1, Setup2"), "{err}");
    assert!(!tmp.join("other").exists());
    let (code, err) = cli(&two, &["--setup", "Setup1", "-o", other]);
    assert_eq!(code, Some(0), "{err}");
}

#[test]
fn the_mcp_tool_writes_the_files_of_the_function() {
    let (world, _h) = document();
    let tmp = Tmp::new("mcp");
    let cc = tmp.join("job.camproj");
    project::save(&world, &cc).expect("save");
    export_sim_job(&world, None, &tmp.join("direct")).expect("exports");

    let mut server = mcp::Server::new();
    let mut call = |name: &str, args: Value| {
        let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": args } });
        server.handle(&request).expect("a reply").to_string()
    };
    let reply = call("open_project", json!({ "path": cc }));
    assert!(!reply.contains("\"isError\":true"), "{reply}");
    let reply = call("export_sim_job", json!({ "directory": tmp.join("tool") }));
    assert!(!reply.contains("\"isError\":true"), "{reply}");
    assert_eq!(files(&tmp.join("tool")), files(&tmp.join("direct")));

    let reply = call("export_sim_job", json!({ "directory": tmp.join("tool") }));
    assert!(reply.contains("\"isError\":true") && reply.contains("not empty"), "{reply}");
}
