//! #8193: a V2 path is held at each route that writes NC. The 2D Contour of
//! the roughed round pocket is planned under DEBUGGING V2 PATHS; then the
//! window post (program and one file), the post of each operation, the
//! preview, the script `cam.post`, the CLI, the MCP `post` tool (with and
//! without `between_setups`) and a project saved with the V2 path and
//! opened again with the switch off each refuse with the one hold line that
//! names the operation and the switch, and write no NC text.
//! Provenance: our own tests, specced from the issue's "Wanted" list.

use super::{OP, cached, pocket_block, pocket_job};
use camcraft_app::commands::{GenerateOperation, History, SetPostOptions};
use camcraft_app::document_copy::Staged;
use camcraft_app::operation::planner_choice::{DEBUG_V2_PATHS, planner_choice, planner_env_override, set_planner_choice};
use camcraft_app::posting::job::{self, Checked, PostRequest};
use camcraft_app::posting::{self, refusal, verification_gate};
use camcraft_app::schema::PostOptions;
use camcraft_app::world::new_world;
use camcraft_app::{mcp, post_preview, project, script};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The one hold line of a V2 path (`posting_review::experimental_problem`).
fn hold() -> String {
    format!(
        "{OP}: the path is experimental ({DEBUG_V2_PATHS}) and cannot be posted - turn {DEBUG_V2_PATHS} off and generate again"
    )
}

/// The roughed round pocket, its 2D Contour planned on V2. The roughing
/// (`Op0`) is a v1 path that alone would post.
fn v2_job() -> World {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = pocket_job(Some(super::TOOL), pocket_block());
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 generates"));
    let path = cached(&world).expect("the V2 path");
    assert!(path.notes.iter().any(|n| n.contains("experimental")), "a V2 path: {:?}", path.notes);
    world
}

/// The job saved to a fresh folder: (folder, project file).
fn saved(world: &World, tag: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join(format!("{tag}.camproj"));
    project::save(world, &file).expect("save");
    (dir, file)
}

/// `text` names the operation and the switch with the one hold line.
fn assert_held(route: &str, text: &str) {
    assert!(text.contains(&hold()), "{route}: not the V2 hold: {text}");
}

/// No file in `dir` but the project file `keep`.
fn assert_no_nc(route: &str, dir: &Path, keep: Option<&Path>) {
    let left: Vec<_> = std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.expect("entry").path())
        .filter(|p| Some(p.as_path()) != keep)
        .collect();
    assert!(left.is_empty(), "{route}: a held post writes no NC text: {left:?}");
}

/// The window's post job on a world with the switch set. Today (#7480) a
/// copy cannot hold the switch, so the window posts in place (`refusal::*`,
/// read by the tests); when a copy carries it (#7054 S3), the job must hold.
fn window_job(world: &World, request: PostRequest) {
    match Staged::of(world) {
        Err(why) => assert!(why.cause.contains("PlannerChoice"), "{}", why.cause),
        Ok(staged) => match job::check(staged, request, None) {
            Checked::Refused(why) => assert_held("post job", &why.reason),
            other => panic!("the V2 hold refuses the post job: {other:?}"),
        },
    }
}

fn checked(world: &World, request: PostRequest) -> String {
    let staged = Staged::of(world).unwrap_or_else(|e| panic!("not copyable: {e}"));
    match job::check(staged, request, None) {
        Checked::Refused(why) => why.reason,
        other => panic!("the V2 hold refuses the post job: {other:?}"),
    }
}

/// Route 1: the window post: the whole program (in place, as the window posts
/// with the switch on), the unwritten (download) post and one file for the
/// setup.
#[test]
fn the_window_post_holds_a_v2_path() {
    let world = v2_job();
    let dir = tempfile::tempdir().expect("temp dir");
    let nc = dir.path().join("prog.nc");
    assert_held("program", &posting::post_mounts(&world, &nc).expect_err("held"));
    assert_held("program (window)", &refusal::post_mounts(&world, &nc).expect_err("held").reason);
    window_job(&world, PostRequest::Program(nc.clone()));
    assert_held("download", &refusal::post_setup_unwritten(&world).expect_err("held").reason);
    assert_held("single file", &posting::post_setup(&world, &nc).expect_err("held"));
    assert_no_nc("window", dir.path(), None);
}

/// Route 2: the post of each operation, and the preview of the program.
#[test]
fn the_post_of_each_operation_and_the_preview_hold_a_v2_path() {
    let world = v2_job();
    let dir = tempfile::tempdir().expect("temp dir");
    assert_held("each operation", &posting::post_per_op(&world, dir.path(), "prog").expect_err("held"));
    assert_held("each operation (window)", &refusal::post_per_op(&world, dir.path(), "prog").expect_err("held").reason);
    window_job(&world, PostRequest::PerOp { dir: dir.path().to_path_buf(), program: "prog".into() });
    assert_no_nc("each operation", dir.path(), None);

    let cps = posting::resolve_cps_text("Fanuc").expect("Fanuc");
    let Err(context) = posting::program_context(&world, &cps, None) else { panic!("the preview holds a V2 path") };
    assert_held("preview", &context);
    let req = post_preview::PreviewRequest { cps: &cps, path: None, sample: None, machine: None, options: None };
    assert_held("preview (MCP)", &post_preview::preview(&world, req).expect_err("held"));
}

/// `cam.post` with `post` (`cps: "Fanuc"`, or `null` for the document's
/// own post) on the saved job: refused with the hold line.
fn script_post(file: &Path, nc: &Path, post: &str) {
    let out = script::run(&format!(
        "cam.load({}); cam.post({{ to: {}, cps: {post} }})",
        json!(file.display().to_string()),
        json!(nc.display().to_string()),
    ));
    assert!(!out.ok, "the script post ({post}) is refused: {:?}", out.result);
    assert_held(&format!("script, cps {post}"), &out.errors.join("\n"));
}

/// Route 3: the script function `cam.post`, on the saved job: a named post
/// and the document's post, one program and (with "one file per operation"
/// set) each operation. The MCP `post` and the CLI share this function.
#[test]
fn the_script_post_holds_a_v2_path() {
    let world = v2_job();
    let (dir, file) = saved(&world, "script");
    for post in ["\"Fanuc\"", "null"] {
        script_post(&file, &dir.path().join("script.nc"), post);
    }
    let per_op = PostOptions { per_op: true, ..PostOptions::default() };
    History::default().execute(&world, SetPostOptions::new(&world, per_op).expect("one file per operation"));
    let each = dir.path().join("each.camproj");
    project::save(&world, &each).expect("save");
    for post in ["\"Fanuc\"", "null"] {
        script_post(&each, &dir.path().join("each.nc"), post);
    }
    let kept: Vec<_> = std::fs::read_dir(dir.path()).expect("dir").map(|e| e.expect("entry").path()).collect();
    assert!(kept.iter().all(|p| *p == file || *p == each), "a held post writes no NC text: {kept:?}");
}

/// Route 4: the CLI `process` (generate what is stale, post, verify). #8181:
/// under v1, the default of a new session, the saved V2 path reads stale,
/// so the CLI generates it again under v1 and posts that path. The V2 path
/// itself is never posted.
#[test]
fn the_cli_generates_a_saved_v2_path_again_under_v1_and_posts_no_v2_path() {
    let (dir, file) = saved(&v2_job(), "cli");
    let nc = dir.path().join("cli.nc");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .args(["process", &file.display().to_string(), "--cps", "Fanuc", "-o", &nc.display().to_string()])
        .env_remove("CAMCRAFT_PLANNER")
        .output()
        .expect("the CLI runs");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
    assert!(out.status.success(), "the CLI posts the path that it generated under v1: {text}");
    assert!(!text.contains(&hold()) && nc.is_file(), "a v1 program, not the V2 hold: {text}");
    let back = camcraft_app::world::new_world();
    project::load(&back, &file).expect("load");
    let e = camcraft_app::model::find_by_name(&back, OP).expect("op");
    assert_eq!(camcraft_app::operation::status_of(&back, &e), camcraft_app::operation::OpStatus::Stale, "the saved V2 path stays stale under v1");
}

fn call(server: &mut mcp::Server, name: &str, args: Value) -> (bool, String) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("a request gets a response");
    let result = &reply["result"];
    (result["isError"] == json!(true), result["content"][0]["text"].as_str().unwrap_or_default().to_owned())
}

/// Route 5: the MCP `post` tool, with and without `between_setups`.
#[test]
fn the_mcp_post_holds_a_v2_path() {
    let (dir, file) = saved(&v2_job(), "mcp");
    let mut server = mcp::Server::new();
    let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    server.handle(&init).expect("initialize");
    let (refused, text) = call(&mut server, "open_project", json!({ "path": file.to_string_lossy() }));
    assert!(!refused, "{text}");
    let out = dir.path().join("mcp.nc").to_string_lossy().into_owned();
    let (refused, text) = call(&mut server, "post", json!({ "output": out, "post": "Fanuc" }));
    assert!(refused, "the MCP post is refused: {text}");
    assert_held("mcp post", &text);
    for between in ["continue", "file-per-setup"] {
        let args = json!({ "output": out, "post": "Fanuc", "between_setups": between });
        let (refused, text) = call(&mut server, "post", args);
        assert!(refused, "the MCP post ({between}) is refused: {text}");
        assert_held(&format!("mcp post, between_setups {between}"), &text);
    }
    assert_no_nc("mcp", dir.path(), Some(&file));
}

/// Route 6: a project saved with a V2 path and opened again with the switch off:
/// the path on record is still the V2 path, and it is still held - in place
/// and by the window's post job, which copies this world.
#[test]
fn a_v2_path_saved_and_opened_with_the_switch_off_stays_held() {
    let (dir, file) = saved(&v2_job(), "reopen");
    let world = new_world();
    project::load(&world, &file).expect("open");
    assert!(!planner_choice(&world), "the switch is off in the opened world");
    let path = cached(&world).expect("the saved path");
    assert!(path.notes.iter().any(|n| n.contains("experimental")), "the saved path is the V2 path: {:?}", path.notes);
    assert!(verification_gate(&world).contains(&hold()), "{:?}", verification_gate(&world));
    let nc = dir.path().join("reopen.nc");
    assert_held("reopened program", &posting::post_mounts(&world, &nc).expect_err("held"));
    assert_held("reopened each operation", &posting::post_per_op(&world, dir.path(), "prog").expect_err("held"));
    // The window's post job copies this world (it never had the switch set).
    assert_held("reopened program (job)", &checked(&world, PostRequest::Program(nc.clone())));
    let request = PostRequest::PerOp { dir: dir.path().to_path_buf(), program: "prog".into() };
    assert_held("reopened each operation (job)", &checked(&world, request));
    assert_no_nc("reopened", dir.path(), Some(&file));
}
