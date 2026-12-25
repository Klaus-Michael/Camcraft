//! #2074: the MCP post tools - `list_posts`, `select_post` through the
//! undo history, the read-only `preview_post`, and `save_post_script`
//! into the user posts folder with a plain file name only.
//! Provenance: our own tests over the MCP surface of `SelectPost`, the
//! post engine and the user posts folder.

use super::Client;
use camcraft_app::posting::BUILTINS;
use serde_json::{Value, json};

/// A script that writes one line at open and one per linear move, and
/// logs one message.
const SMALL: &str = "description = \"Small test post\";\nprogramUnits = \"mm\";\nextension = \"tap\";\nfunction onOpen() { writeln(\"%\"); message(\"hello\"); }\nfunction onLinear(x, y, z) { writeln(\"G1\"); }\n";

const PREVIEW_HEADER: &str = r#"
var declaredOptions = { safeZ: { type: "number", default: 1 } };
function onOpen() {
    writeln("ID=" + program.number + " NUMBERED=" + program.numbered + " COMMENT=" + program.comment);
    writeln("SAFEZ=" + postOptions.safeZ);
}
"#;

fn client_with_face() -> Client {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    let block = dir.path().join("block.stl");
    super::write_box_stl(&block);
    c.ok("import_model", json!({ "path": block }));
    c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL" }));
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    c
}

fn names(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|r| r["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

#[test]
fn list_posts_lists_every_builtin_post_with_what_it_declares() {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    c.server.set_user_posts_dir(dir.path().to_path_buf());
    let got = c.ok("list_posts", json!({}));
    let want: Vec<String> = BUILTINS.iter().map(|(n, _)| (*n).to_owned()).collect();
    assert_eq!(names(&got["builtin"]), want);
    for row in got["builtin"].as_array().expect("rows") {
        assert!(row.get("problem").is_none(), "{row}");
        assert!(row["extension"].as_str().is_some_and(|e| !e.is_empty()), "{row}");
        assert!(row["serves"].as_array().is_some_and(|s| !s.is_empty()), "each shipped post serves a kind: {row}");
        assert!(row["options"].is_array(), "{row}");
    }
    assert_eq!(got["user"], json!([]), "an empty folder lists no user post");
    assert_eq!(got["user_folder"], json!(dir.path().display().to_string()));
    assert!(got["selected"].as_str().is_some(), "{got}");
}

#[test]
fn select_post_is_one_undo_step_and_refuses_a_stranger() {
    let mut c = Client::new();
    let before = c.ok("list_posts", json!({}))["selected"].clone();
    let name = BUILTINS.get(1).map(|(n, _)| *n).expect("two shipped posts");
    let set = c.ok("select_post", json!({ "post": name }));
    assert_eq!(set["previous"], before);
    let after = set["post"].clone();
    assert_ne!(after, before, "{set}");
    assert_eq!(c.ok("list_posts", json!({}))["selected"], after);

    c.ok("undo", json!({}));
    assert_eq!(c.ok("list_posts", json!({}))["selected"], before, "undo restores the post");
    c.ok("redo", json!({}));
    assert_eq!(c.ok("list_posts", json!({}))["selected"], after, "redo selects it again");

    let why = c.refused("select_post", json!({ "post": "No Such Post" }));
    assert!(why.contains("not in the registry"), "{why}");
    let why = c.refused("select_post", json!({ "post": name }));
    assert!(why.contains("already selected"), "{why}");
    let why = c.refused("select_post", json!({}));
    assert!(why.contains("required"), "{why}");
    assert_eq!(c.ok("list_posts", json!({}))["selected"], after, "a refusal changes nothing");
}

#[test]
fn preview_post_runs_a_script_on_a_sample_and_writes_no_file() {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    c.server.set_user_posts_dir(dir.path().to_path_buf());
    let got = c.ok("preview_post", json!({ "source": SMALL, "sample": "Contour" }));
    assert_eq!(got["ok"], json!(true), "{got}");
    let program = got["program"].as_str().expect("program");
    assert!(program.starts_with('%'), "{program}");
    assert!(program.lines().filter(|l| *l == "G1").count() > 4, "a contour has feed moves: {program}");
    assert!(got["warnings"].as_array().is_some_and(|w| w.iter().any(|m| m == "[script message] hello")), "{got}");
    assert_eq!(got["swallowed"], json!(0));
    assert_eq!(std::fs::read_dir(dir.path()).map(Iterator::count).unwrap_or(0), 0, "a preview writes no file");

    // Without a sample the stream is the document's: an empty one has none.
    let why = c.refused("preview_post", json!({ "source": SMALL }));
    assert!(why.contains("no operations"), "{why}");

    let why = c.refused("preview_post", json!({ "source": SMALL, "sample": "Nope" }));
    assert!(why.contains("Contour"), "the refusal names the samples: {why}");
    let why = c.refused("preview_post", json!({ "sample": "Contour" }));
    assert!(why.contains("exactly one"), "{why}");
}

#[test]
fn preview_post_returns_the_1_based_line_of_a_syntax_error_and_stops_a_loop() {
    let mut c = Client::new();
    let bad = "description = \"x\";\nfunction onOpen() {\n  writeln(\"%\";\n}\n";
    let got = c.ok("preview_post", json!({ "source": bad, "sample": "Facing" }));
    assert_eq!(got["ok"], json!(false), "{got}");
    let err = &got["errors"][0];
    assert_eq!(err["line"], json!(3), "the error is on line 3: {err}");

    let looping = "function onOpen() { while (true) {} }\n";
    let got = c.ok("preview_post", json!({ "source": looping, "sample": "Facing" }));
    assert_eq!(got["ok"], json!(false), "{got}");
    assert!(got["errors"][0]["message"].as_str().is_some_and(|m| !m.is_empty()), "{got}");
}

#[test]
fn document_preview_uses_stored_options_for_the_script_path() {
    let mut c = client_with_face();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("header.cps");
    std::fs::write(&path, PREVIEW_HEADER).expect("post script");
    c.ok("select_post", json!({ "post": path }));
    c.ok("set_post_options", json!({ "script_options": { "safeZ": 25 } }));

    let got = c.ok("preview_post", json!({ "path": path }));
    assert_eq!(got["ok"], json!(true), "{got}");
    assert!(got["program"].as_str().expect("program").lines().any(|line| line == "SAFEZ=25"), "{got}");

    let overridden = c.ok("preview_post", json!({ "path": path, "post_options": { "safeZ": 37 } }));
    assert!(overridden["program"].as_str().expect("program").lines().any(|line| line == "SAFEZ=37"), "{overridden}");
    let sample = c.ok("preview_post", json!({ "path": path, "sample": "Facing" }));
    assert!(sample["program"].as_str().expect("program").lines().any(|line| line == "SAFEZ=1"), "{sample}");
}

/// S1 owns the only operation, follows the document's `safeZ`, and posts
/// through a script file that writes the machine. Returns the script path.
fn s1_face_with_script(c: &mut Client, dir: &std::path::Path) -> std::path::PathBuf {
    let block = dir.join("block.stl");
    super::write_box_stl(&block);
    c.ok("import_model", json!({ "path": block }));
    c.ok("add_setup", json!({ "name": "S1" }));
    c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL" }));
    c.ok("generate", json!({}));
    let path = dir.join("header.cps");
    let script = format!("{PREVIEW_HEADER}function onClose() {{ writeln(\"MACHINE=\" + JSON.stringify(machine)); }}\n");
    std::fs::write(&path, script).expect("post script");
    c.ok("select_post", json!({ "post": path }));
    c.ok("set_post_options", json!({ "script_options": { "safeZ": 25 } }));
    path
}

/// S1 owns the only operation. An empty, active S2 has its own machine.
/// The preview reads the options and the machine of S1, as `post` does.
#[test]
fn document_preview_reads_the_setup_that_owns_the_operations() {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = s1_face_with_script(&mut c, dir.path());
    let owner = c.ok("preview_post", json!({ "path": path }));
    assert!(owner["program"].as_str().expect("program").lines().any(|l| l == "SAFEZ=25"), "{owner}");

    c.ok("add_setup", json!({ "name": "S2" }));
    c.ok("load_machine", json!({ "builtin": "Lathe", "setup": "S2" }));
    let got = c.ok("preview_post", json!({ "path": path }));
    assert_eq!(got["program"], owner["program"], "the empty active S2 changes nothing");
}

/// A program that `post` blocks gives no preview program. Here the empty,
/// active S2 has other script options than S1, which `post` blocks. The
/// document preview refuses with the same text.
#[test]
fn document_preview_refuses_a_program_that_post_blocks() {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = s1_face_with_script(&mut c, dir.path());
    c.ok("add_setup", json!({ "name": "S2" }));
    c.ok("set_post_options", json!({ "setup": "S2", "script_options": { "safeZ": 75 } }));
    let out = dir.path().join("job.nc");
    let blocked = c.refused("post", json!({ "output": out.display().to_string(), "post": path }));
    assert!(blocked.starts_with("post: post blocked - "), "{blocked}");
    let why = c.refused("preview_post", json!({ "path": path }));
    // #6239: `post` adds one clause on the target file; the reason is the same.
    let reason = why.strip_prefix("preview_post: ").expect("preview prefix");
    assert!(blocked.strip_prefix("post: ").is_some_and(|b| b.starts_with(reason)), "the same refusal as post: {blocked}");
}

/// S1 and S2 keep different saved posts on one machine. A document
/// preview groups the setups by machine, as `post` with an explicit script
/// does, so it holds the same re-clamp stop before S2 as the posted file.
#[test]
fn document_preview_matches_post_with_the_same_script_over_two_saved_posts() {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    let block = dir.path().join("block.stl");
    super::write_box_stl(&block);
    c.ok("import_model", json!({ "path": block }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    for (setup, post) in [("S1", "Fanuc"), ("S2", "Haas")] {
        c.ok("add_setup", json!({ "name": setup }));
        c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } }));
        c.ok("set_setup_post", json!({ "setup": setup, "post": post }));
        c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL" }));
    }
    c.ok("generate", json!({}));
    let fanuc = camcraft_app::posting::builtin_post_text("Fanuc").expect("Fanuc post");
    let preview = c.ok("preview_post", json!({ "source": fanuc }));
    let out = dir.path().join("job.nc");
    c.ok("post", json!({ "output": out.display().to_string(), "post": "Fanuc" }));
    let posted = std::fs::read_to_string(&out).expect("posted file");
    let program = preview["program"].as_str().expect("program");
    assert_eq!(program.lines().collect::<Vec<_>>(), posted.lines().collect::<Vec<_>>(), "{preview}");
    assert!(program.lines().any(|l| l.split_whitespace().any(|w| w == "M0" || w == "M00")), "the re-clamp stop: {program}");
}

/// `post` writes no program with engine warnings. The document preview
/// gives the warnings and no program. A sample keeps its program.
#[test]
fn document_preview_gives_no_program_with_engine_warnings() {
    let mut c = client_with_face();
    let face = c.ok("get_job", json!({}))["operations"][0]["name"].clone();
    c.ok("set_operation_coolant", json!({ "name": face, "coolant": "air" }));
    c.ok("generate", json!({}));
    let got = c.ok("preview_post", json!({ "source": PREVIEW_HEADER }));
    assert_eq!(got["ok"], json!(false), "{got}");
    assert!(got.get("program").is_none(), "{got}");
    let message = got["errors"][0]["message"].as_str().expect("message");
    assert!(message.starts_with("post blocked - 1 warning(s): ") && message.contains("coolantModes"), "{got}");
    assert_eq!(got["warnings"].as_array().map(Vec::len), Some(1), "{got}");
    let sample = c.ok("preview_post", json!({ "source": PREVIEW_HEADER, "sample": "Facing" }));
    assert_eq!(sample["ok"], json!(true), "{sample}");
}

/// `post` takes no machine: the gate judges the machine of the mount. A
/// document preview with `machine` would run the engine for a machine
/// that the gate did not judge, so it is refused. A sample keeps it.
#[test]
fn document_preview_refuses_a_machine_that_post_does_not_take() {
    let mut c = client_with_face();
    let fanuc = camcraft_app::posting::builtin_post_text("Fanuc").expect("Fanuc post");
    let why = c.refused("preview_post", json!({ "source": fanuc, "machine": "Lathe" }));
    assert!(why.contains("\"machine\" applies to a sample only"), "{why}");
    let got = c.ok("preview_post", json!({ "source": fanuc, "machine": null }));
    assert_eq!(got["ok"], json!(true), "a null machine is no machine: {got}");
    c.ok("preview_post", json!({ "source": fanuc, "sample": "Facing", "machine": "Lathe" }));
}

#[test]
fn document_preview_uses_the_program_number_and_comment() {
    let mut c = client_with_face();
    c.ok("set_program", json!({ "number": 4321, "comment": "PREVIEW CHECK" }));

    let got = c.ok("preview_post", json!({ "source": PREVIEW_HEADER }));
    let program = got["program"].as_str().expect("program");
    assert_eq!(program.lines().next(), Some("ID=4321 NUMBERED=true COMMENT=PREVIEW CHECK"), "{got}");

    let sample = c.ok("preview_post", json!({ "source": PREVIEW_HEADER, "sample": "Facing" }));
    assert_eq!(
        sample["program"].as_str().expect("program").lines().next(),
        Some("ID=1 NUMBERED=false COMMENT="),
        "{sample}"
    );
}

#[test]
fn preview_line_count_includes_output_from_on_open() {
    let mut c = client_with_face();
    let got = c.ok("preview_post", json!({ "source": PREVIEW_HEADER }));
    assert_eq!(got["program"].as_str().expect("program").lines().count(), 2, "{got}");
    assert_eq!(got["lines"], 2, "{got}");
}

#[test]
fn save_post_script_without_overwrite_keeps_the_existing_file() {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    c.server.set_user_posts_dir(dir.path().to_path_buf());
    c.server.allow_post_save();
    let path = dir.path().join("mine.cps");
    std::fs::write(&path, PREVIEW_HEADER).expect("existing post");

    let why = c.refused("save_post_script", json!({ "file": "mine", "source": SMALL, "overwrite": false }));
    assert!(why.contains("already exists"), "{why}");
    assert_eq!(std::fs::read_to_string(&path).expect("existing post"), PREVIEW_HEADER);
    assert_eq!(std::fs::read_dir(dir.path()).expect("posts folder").count(), 1, "the staged file is removed");
}

#[test]
fn save_post_script_writes_a_plain_name_into_the_user_posts_folder_only() {
    let mut c = Client::new();
    let root = tempfile::tempdir().expect("temp dir");
    let dir = root.path().join("posts");
    c.server.set_user_posts_dir(dir.clone());
    c.server.allow_post_save();

    let saved = c.ok("save_post_script", json!({ "file": "mine", "source": SMALL }));
    let path = dir.join("mine.cps");
    assert_eq!(saved["path"], json!(path.display().to_string()));
    assert_eq!(saved["replaced"], json!(false));
    assert_eq!(std::fs::read_to_string(&path).expect("saved"), SMALL);

    let listed = c.ok("list_posts", json!({}));
    let user = &listed["user"][0];
    assert_eq!(user["file"], json!("mine.cps"), "{listed}");
    assert_eq!(user["extension"], json!("tap"));
    assert_eq!(user["description"], json!("Small test post"));
    assert_eq!(user["serves"], Value::Null, "no serves stated");

    let set = c.ok("select_post", json!({ "post": path.display().to_string() }));
    assert!(set["post"].as_str().is_some_and(|p| p.contains("mine.cps")), "{set}");

    let why = c.refused("save_post_script", json!({ "file": "mine.cps", "source": SMALL }));
    assert!(why.contains("already exists"), "{why}");
    let again = c.ok("save_post_script", json!({ "file": "mine.cps", "source": SMALL, "overwrite": true }));
    assert_eq!(again["replaced"], json!(true));

    for bad in ["../escape.cps", "sub/x.cps", "..\\x.cps", ".hidden.cps", ""] {
        let why = c.refused("save_post_script", json!({ "file": bad, "source": SMALL }));
        assert!(why.contains("plain file name") || why.contains("empty"), "{bad:?}: {why}");
    }
    let why = c.refused("save_post_script", json!({ "file": "broken", "source": "function onOpen( {" }));
    assert!(why.contains("not saved"), "{why}");
    assert!(!dir.join("broken.cps").exists(), "a script that does not run is not written");
    assert!(!root.path().join("escape.cps").exists(), "nothing lands outside the folder");
    let files: Vec<_> = std::fs::read_dir(&dir).expect("folder").filter_map(Result::ok).map(|e| e.file_name()).collect();
    assert_eq!(files, vec![std::ffi::OsString::from("mine.cps")], "no temp file is left");
}

/// #4688: a headless session without the opt-in refuses the post file
/// write by name, and writes nothing.
#[test]
fn a_headless_session_refuses_save_post_script_without_the_opt_in() {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    c.server.set_user_posts_dir(dir.path().to_path_buf());
    let why = c.refused("save_post_script", json!({ "file": "mine", "source": SMALL }));
    assert!(why.contains("save_post_script") && why.contains("--allow-post-save"), "{why}");
    assert_eq!(std::fs::read_dir(dir.path()).expect("posts folder").count(), 0, "no file is written");
}

/// #4688: the real `camcraft-cli mcp` lane saves a post script only when
/// the person who starts it gives `--allow-post-save`.
#[test]
fn the_cli_mcp_lane_saves_a_post_script_only_with_the_opt_in() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let dir = tempfile::tempdir().expect("temp dir");
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "save_post_script", "arguments": { "file": "mine", "source": SMALL } } });
    let run = |extra: &[&str]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
            .arg("mcp")
            .args(extra)
            .env("CAMCRAFT_POSTS", dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the CLI binary runs");
        if let Some(mut pipe) = child.stdin.take() {
            let _ = pipe.write_all(format!("{call}\n").as_bytes());
        }
        let out = child.wait_with_output().expect("the CLI finishes");
        assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        let line = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or_default().to_owned();
        serde_json::from_str::<Value>(&line).expect("one JSON-RPC answer")
    };
    let saved = dir.path().join("mine.cps");

    let refused = run(&[]);
    assert_eq!(refused["result"]["isError"], json!(true), "{refused}");
    assert!(!saved.exists(), "no opt-in, no file");

    let done = run(&["--allow-post-save"]);
    assert_eq!(done["result"]["isError"], json!(false), "{done}");
    assert_eq!(std::fs::read_to_string(&saved).expect("saved"), SMALL);
}

/// A live app session asks the user before an agent writes a post file
/// or changes the post that the program posts with.
#[test]
fn a_live_session_asks_before_a_post_file_write_or_a_post_choice() {
    use camcraft_app::mcp::{requires_approval, GateKind};
    assert_eq!(requires_approval("save_post_script", &json!({ "file": "a", "source": "" })), Some(GateKind::FileWrite));
    assert_eq!(requires_approval("select_post", &json!({ "post": "Haas" })), Some(GateKind::LimitEdit));
    assert_eq!(requires_approval("preview_post", &json!({ "path": "/x.cps" })), Some(GateKind::FilePathAccess));
    assert_eq!(requires_approval("preview_post", &json!({ "source": "" })), None);
    assert_eq!(requires_approval("list_posts", &json!({})), None);
}
#[path = "post_refusal.rs"]
mod refusal;
