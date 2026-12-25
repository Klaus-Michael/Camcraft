//! One NC file per operation (#111): the Output option, its command
//! and undo, its file key, and the per-op post - standalone programs,
//! suppressed ops skipped, sanitised names, counted O-words, and a
//! refusal anywhere writing nothing.
//!
//! Gate map (M4.4): covers app::posting (post_per_op, file_stem,
//! op_streams, stream_records), app::commands (SetPostOptions),
//! app::project, app::schema (PostOptions), app::post_run (run_post,
//! PostTarget, the --post-option overrides), post::engine
//! (run_numbered, extension_of), assets/posts/*.cps (oWord).

use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, SelectPost, SetPostOptions,
    SetStock,
};
use camcraft_app::operation::{AfterOperation, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::{PostOptions, PostRef};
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

/// Two generated face ops on two tools, named as given.
fn two_faces(names: [&str; 2]) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    history.execute(&world, stock.expect("box stock"));
    for t in ["EM-0400-2FL", "EM-0600-4FL"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == t).map(|(_, t)| t).expect("catalog entry");
        history.execute(&world, AddTool::new(&world, t, tool).expect("catalog tool"));
    }
    for (name, tool, z) in [(names[0], "EM-0400-2FL", 19.5), (names[1], "EM-0600-4FL", 19.0)] {
        let cmd = CreateOperation::new(&world, name, tool, SrcRef::Stock, face_params(z));
        history.execute(&world, cmd.expect("create"));
        history.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    (world, history)
}

/// A fresh, empty folder for one test.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-per-op-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp folder");
    dir
}

/// Every entry in the folder, sorted by name.
fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("folder")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn words(line: &str) -> Vec<&str> {
    line.split_whitespace().collect()
}

#[test]
fn a_two_op_job_writes_two_standalone_programs() {
    let (world, _h) = two_faces(["Face1", "Face2"]);
    let dir = folder("two");
    let files = posting::post_per_op(&world, &dir, "job").expect("the gate releases both");
    assert_eq!(listing(&dir), vec!["job_01_Face1.nc", "job_02_Face2.nc"], "no scratch left behind");
    assert_eq!(files.len(), 2);
    for (k, f) in files.iter().enumerate() {
        let text = std::fs::read_to_string(&f.path).expect("written");
        assert_eq!(text, f.posted.program, "the disk holds what was posted");
        let lines: Vec<&str> = text.lines().collect();
        // Header: the tape mark, then the program's own O-word.
        assert_eq!(lines.first(), Some(&"%"), "{text}");
        assert!(lines[1].starts_with(&format!("O000{}", k + 1)), "{text}");
        // Safe start: absolute, the work offset stated, comp and
        // cycles cancelled - before the tool change.
        let start = lines.iter().position(|l| words(l).contains(&"G54")).expect("the work offset");
        assert!(words(lines[start]).contains(&"G90") && words(lines[start]).contains(&"G80"), "{text}");
        let tool = format!("T0{}", k + 1);
        let m6 = lines.iter().position(|l| words(l) == [tool.as_str(), "M6"]).expect("its own tool change");
        assert!(start < m6, "{text}");
        let spin = lines.iter().position(|l| words(l).contains(&"M3")).expect("its spindle");
        assert!(m6 < spin, "{text}");
        // Its own end: spindle off, home, program end, tape mark.
        let m5 = lines.iter().position(|l| words(l).contains(&"M5")).expect("spindle stop");
        let m30 = lines.iter().position(|l| words(l).contains(&"M30")).expect("program end");
        assert!(spin < m5 && m5 < m30, "{text}");
        assert!(lines[m5..m30].iter().any(|l| words(l) == ["G91", "G28", "Z0"]), "home before the end: {text}");
        assert_eq!(lines.last(), Some(&"%"), "{text}");
        // Only its own operation.
        let other = format!("T0{}", 2 - k);
        assert!(!text.contains(&other), "{other} is the other file's tool: {text}");
        assert_eq!(text.matches("M6").count(), 1, "{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_combined_program_still_numbers_o0001_and_is_unchanged_by_the_split() {
    let (world, _h) = two_faces(["Face1", "Face2"]);
    let records = posting::stream_records(&world).expect("streams");
    let text = camcraft_app::post::cnc::serialize(&records);
    let out = camcraft_app::post::post(camcraft_app::posting::shipped_posts().expect("the shipped posts read")[0].1, &posting::machine_value(&world), &text).expect("runs");
    assert_eq!(out.program.lines().nth(1).map(|l| l.starts_with("O0001")), Some(true), "{}", out.program);
    let joined: usize = posting::op_streams(&world).expect("per op").iter().map(|(_, r)| r.len()).sum();
    assert_eq!(joined, records.len(), "the combined stream is the op streams joined");
}

#[test]
fn a_suppressed_op_writes_no_file() {
    let (world, mut history) = two_faces(["Face1", "Face2"]);
    // The LAST op: nothing posted after it was generated against its
    // cut (suppressing Face1 would refuse - #110 review B1).
    history.execute(&world, EditOperationParams::with_suppressed(&world, "Face2", true).expect("suppress"));
    let dir = folder("suppressed");
    let files = posting::post_per_op(&world, &dir, "job").expect("posts");
    assert_eq!(files.len(), 1);
    assert_eq!(listing(&dir), vec!["job_01_Face1.nc"], "numbered in the program that posts");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_names_are_sanitised() {
    assert_eq!(posting::file_stem("my job", 3, "Face #1 / top"), "my_job_03_Face_1_top");
    assert_eq!(posting::file_stem("..", 1, "***"), "program_01_op");
    assert_eq!(posting::file_stem("p", 12, "Rough-2"), "p_12_Rough-2");
    assert_eq!(posting::file_stem("p", 1, "Ä:\\b"), "p_01_b", "only portable characters");
    let (world, _h) = two_faces(["Face 1", "Face#2"]);
    let dir = folder("names");
    posting::post_per_op(&world, &dir, "a b").expect("posts");
    assert_eq!(listing(&dir), vec!["a_b_01_Face_1.nc", "a_b_02_Face_2.nc"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_numbering_dialect_counts_its_o_word_per_file() {
    for post in ["Fanuc", "Mazak"] {
        let (world, mut history) = two_faces(["Face1", "Face2"]);
        history.execute(&world, SelectPost::new(&world, PostRef::Named(post.into())).expect("select"));
        let dir = folder(&format!("onum-{post}"));
        let files = posting::post_per_op(&world, &dir, "job").expect("posts");
        let heads: Vec<String> = files
            .iter()
            .map(|f| f.posted.program.lines().nth(1).unwrap_or_default().split_whitespace().next().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(heads, vec!["O0001", "O0002"], "{post}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_refusal_in_op_two_writes_nothing() {
    // Heidenhain cannot trust a home: a home after op 2 is a counted
    // refusal in op 2's file alone - and no file is written at all.
    let (world, mut history) = two_faces(["Face1", "Face2"]);
    history.execute(&world, SelectPost::new(&world, PostRef::Named("Heidenhain".into())).expect("select"));
    history.execute(&world, EditOperationParams::with_after(&world, "Face2", AfterOperation::GoHome).expect("after"));
    let dir = folder("refused");
    let err = posting::post_per_op(&world, &dir, "job").expect_err("op 2 refuses");
    assert!(err.contains("Face2") && err.contains("home"), "named: {err}");
    assert!(listing(&dir).is_empty(), "nothing written, not even op 1: {:?}", listing(&dir));
    // A missing folder refuses by name too.
    let gone = dir.join("nope");
    assert!(posting::post_per_op(&world, &gone, "job").expect_err("no folder").contains("not a folder"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_output_option_undoes_and_redoes() {
    let (world, mut history) = two_faces(["Face1", "Face2"]);
    assert!(!posting::post_options(&world).per_op, "one program is the default");
    let cmd = SetPostOptions::new(&world, PostOptions { per_op: true, ..Default::default() }).expect("switch");
    history.execute(&world, cmd);
    assert!(posting::post_options(&world).per_op);
    assert!(SetPostOptions::new(&world, PostOptions { per_op: true, ..Default::default() }).is_err(), "a no-op is refused");
    history.undo(&world);
    assert!(!posting::post_options(&world).per_op, "undo restores one program");
    history.redo(&world);
    assert!(posting::post_options(&world).per_op, "redo reapplies it");
}

#[test]
fn the_output_option_round_trips_and_old_files_load_one_program() {
    let (world, mut history) = two_faces(["Face1", "Face2"]);
    let path = std::env::temp_dir().join(format!("camcraft-per-op-{}.json", std::process::id()));
    camcraft_app::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("written");
    assert!(!text.contains("per_op_files"), "the default writes no key: {text}");
    let cmd = SetPostOptions::new(&world, PostOptions { per_op: true, ..Default::default() }).expect("switch");
    history.execute(&world, cmd);
    camcraft_app::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("written");
    assert!(text.contains("\"per_op_files\": true"), "{text}");
    let back = new_world();
    camcraft_app::project::load(&back, &path).expect("load");
    let _ = std::fs::remove_file(&path);
    assert_eq!(posting::post_options(&back), PostOptions { per_op: true, ..PostOptions::default() });
}

#[test]
fn the_lathe_post_numbers_its_programs_the_same_way() {
    let lathe = camcraft_app::posting::shipped_posts().expect("the shipped posts read")
        .iter()
        .find(|(n, _)| n.to_lowercase().contains("lathe"))
        .map(|(_, s)| *s)
        .expect("a lathe post");
    let mch = posting::machine_value(&new_world());
    for (n, word) in [(1, "O0001"), (3, "O0003")] {
        let out = camcraft_app::post::engine::run_numbered(lathe, &mch, "", n).expect("runs");
        assert!(out.program.lines().any(|l| l.split_whitespace().next() == Some(word)), "{}", out.program);
    }
    assert_eq!(camcraft_app::post::engine::extension_of(lathe).ok().as_deref(), Some("nc"));
}

#[test]
fn leftover_files_lists_earlier_matching_nc_files_without_removing_them() {
    use camcraft_app::commands::DeleteEntity;
    use camcraft_app::mcp::Server;
    use serde_json::{json, Value};

    let (world, mut history) = two_faces(["Face1", "Face2"]);
    let dir = folder("leftover");
    let first = posting::post_per_op(&world, &dir, "job").expect("first two-op post");
    assert!(posting::leftover_files(&dir, "job", &first).is_empty());

    // Unrelated files in the same folder must never be reported as leftovers.
    std::fs::write(dir.join("notes.txt"), "user notes").expect("write notes");
    std::fs::write(dir.join("other_02_Op.nc"), "other program").expect("write other");
    std::fs::write(dir.join("readme.nc"), "plain nc").expect("write readme");

    // Delete Face2, re-post with 1 op: job_02_Face2.nc is listed as leftover and kept on disk.
    history.execute(&world, DeleteEntity::new(&world, "Face2").expect("delete Face2"));
    let second = posting::post_per_op(&world, &dir, "job").expect("second one-op post");
    let leftovers = posting::leftover_files(&dir, "job", &second);
    let names: Vec<String> = leftovers
        .iter()
        .filter_map(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_owned))
        .collect();
    assert_eq!(names, vec!["job_02_Face2.nc"]);
    assert!(dir.join("job_02_Face2.nc").exists(), "leftover file must not be removed");

    // MCP `post` with `per_op: true` reports `leftover_files` in JSON without removing anything.
    let mut server = Server::new();
    let call = |srv: &mut Server, id: i64, name: &str, args: Value| -> Value {
        let req = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let resp: Value = serde_json::from_str(&srv.handle_line(&req.to_string()).expect("resp")).expect("json");
        assert!(!resp["result"]["isError"].as_bool().unwrap_or(false), "{name}: {resp}");
        serde_json::from_str(resp["result"]["content"][0]["text"].as_str().unwrap_or("{}")).expect("body")
    };
    call(&mut server, 1, "set_stock", json!({ "box": { "dx": 80.0, "dy": 80.0, "dz": 20.0 } }));
    call(&mut server, 2, "add_tool", json!({ "name": "T1", "catalog": "EM-0600-4FL" }));
    call(&mut server, 3, "add_operation", json!({ "kind": "face", "tool": "T1", "name": "Face1" }));
    call(&mut server, 4, "set_post_options", json!({ "per_op": true }));
    call(&mut server, 5, "generate", json!({}));
    let target = dir.join("job.nc");
    let out = call(&mut server, 6, "post", json!({ "output": target.display().to_string() }));
    assert_eq!(out["readback"]["verdict"], json!("not-checked"), "{out}");
    assert_eq!(out["readback"]["findings"][0]["rule"], json!("read-back"), "{out}");
    assert!(out["readback"]["findings"][0]["message"].as_str().is_some_and(|m| m.contains("each operation")), "{out}");
    let mcp_leftovers: Vec<String> = out["leftover_files"]
        .as_array()
        .expect("leftover_files array")
        .iter()
        .filter_map(|v| v.as_str().and_then(|s| std::path::Path::new(s).file_name()).and_then(|s| s.to_str()).map(str::to_owned))
        .collect();
    assert_eq!(mcp_leftovers, vec!["job_02_Face2.nc"]);
    assert!(dir.join("job_02_Face2.nc").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

/// #6896 (partial): the shared post orchestration (`cam.post` and the
/// UI's post in the window; not yet the background post job) writes what the per-op and per-mount writers write, and
/// says no unapplied-options warning without a named post.
#[test]
fn the_one_post_orchestration_writes_what_each_writer_writes() {
    use camcraft_app::post_run::{run_post, PostTarget};
    let (world, _h) = two_faces(["Face1", "Face2"]);
    let (direct, shared) = (folder("run-direct"), folder("run-shared"));
    let want = posting::post_per_op(&world, &direct, "job").expect("direct per-op post");
    let run = run_post(&world, PostTarget::PerOp { dir: &shared, program: "job" }, None, None)
        .expect("shared per-op post");
    assert_eq!(run.warning, None);
    let got = run.files.into_per_op().expect("per-op files");
    assert_eq!(listing(&shared), listing(&direct));
    let programs = |f: &[posting::PostedFile]| f.iter().map(|f| f.posted.program.clone()).collect::<Vec<_>>();
    assert_eq!(programs(&got), programs(&want));

    let mounts = folder("run-mounts");
    let want = posting::post_mounts(&world, &mounts.join("direct.nc")).expect("direct mount post");
    let run = run_post(&world, PostTarget::Mounts(&mounts.join("shared.nc")), None, None)
        .expect("shared mount post");
    assert_eq!(run.warning, None);
    let got = run.files.into_mounts().expect("mount files");
    assert_eq!(got.len(), want.len());
    let names: Vec<_> = got.iter().map(|f| f.path.file_name().map(|n| n.to_os_string())).collect();
    assert_eq!(names, vec![Some("shared.nc".into())]);
    assert_eq!(got[0].posted.program, want[0].posted.program);
}

/// #7417: two output names that are links to one file are refused by
/// name before any write, and the old file keeps its program.
#[cfg(unix)]
#[test]
fn two_outputs_that_are_links_to_one_file_are_refused_by_name() {
    let (world, _h) = two_faces(["Face1", "Face2"]);
    let dir = folder("shared-file");
    let shared = dir.join("machine_share.nc");
    std::fs::write(&shared, "OLD").expect("old program");
    let names = ["job_01_Face1.nc", "job_02_Face2.nc"];
    for name in names {
        std::os::unix::fs::symlink(&shared, dir.join(name)).expect("link");
    }
    let why = posting::post_per_op(&world, &dir, "job").expect_err("two outputs, one file");
    assert!(why.contains(names[0]) && why.contains(names[1]), "names the two: {why}");
    assert!(why.contains("both names reach one file"), "says why: {why}");
    assert_eq!(std::fs::read_to_string(&shared).expect("read"), "OLD", "the old file stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #6896 with #7417: the one post orchestration (`cam.post`, UI Post)
/// goes through the same writer, so it refuses two outputs that are
/// links to one file by name, and the old file keeps its program.
#[cfg(unix)]
#[test]
fn the_one_post_orchestration_refuses_two_outputs_that_reach_one_file() {
    use camcraft_app::post_run::{run_post, PostTarget};
    let (world, _h) = two_faces(["Face1", "Face2"]);
    let dir = folder("run-shared-file");
    let shared = dir.join("machine_share.nc");
    std::fs::write(&shared, "OLD").expect("old program");
    let names = ["job_01_Face1.nc", "job_02_Face2.nc"];
    for name in names {
        std::os::unix::fs::symlink(&shared, dir.join(name)).expect("link");
    }
    let why = run_post(&world, PostTarget::PerOp { dir: &dir, program: "job" }, None, None)
        .expect_err("two outputs, one file")
        .reason;
    assert!(why.contains(names[0]) && why.contains(names[1]), "names the two: {why}");
    assert!(why.contains("both names reach one file"), "says why: {why}");
    assert_eq!(std::fs::read_to_string(&shared).expect("read"), "OLD", "the old file stays");
    let _ = std::fs::remove_dir_all(&dir);
}

// #7820: a record onCommand swallows refuses each app post, with the reason.
#[path = "posting/swallowed_on_command.rs"]
mod swallowed_on_command;

// #7999: a stored tool name with a line break is refused by each post.
#[path = "posting/one_line_names.rs"]
mod one_line_names;

// #6896 (review of PR #7333): a named post keeps the per-run options.
#[path = "posting/run_post_options.rs"]
mod run_post_options;

// #8435: deferred record-stream construction parity tests.
#[path = "posting/post_peak_memory.rs"]
mod post_peak_memory;
