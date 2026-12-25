//! #5859 I4: `post` and `preview_post` give the findings of a refusal and
//! the warnings of a written post as data, in the shape of verify's
//! findings, next to the texts, which stay as they were.
//! Provenance: our own MCP contract; the jobs and scripts are made here.
//!
//! Gate map: covers app::posting::refusal, app::mcp::rpc (tool_refused),
//! app::mcp::post_tools, app::post_preview, app::script (cam.post).

use super::deep_contour;
use crate::Client;
use camcraft_app::script;
use serde_json::{json, Value};
use std::path::Path;

/// A label with the join separator and the count words of a refusal in it.
const HOSTILE: &str = "Wall; 2 warning(s): Plain";
/// A script's own warning, with the separator in it.
const SCRIPT: &str = "custom: this post refuses; Face1: shank/holder at move 3";

/// The whole tool result, text and data.
fn result(c: &mut Client, tool: &str, args: Value) -> Value {
    c.request("tools/call", json!({ "name": tool, "arguments": args }))["result"].clone()
}

/// A refused tool's text and findings; the result repeats the text as `reason`.
fn refused(c: &mut Client, tool: &str, args: Value) -> (String, Vec<Value>) {
    let r = result(c, tool, args);
    assert_eq!(r["isError"], json!(true), "{r}");
    let text = r["content"][0]["text"].as_str().expect("the text").to_owned();
    assert_eq!(r["structuredContent"]["reason"], json!(text), "{r}");
    (text, r["structuredContent"]["findings"].as_array().expect("findings").clone())
}

/// A finding without its message: verify and the post word it differently
/// (the post names the operation first).
fn key(f: &Value) -> [Value; 4] {
    ["op", "move", "kind", "blocks_post"].map(|k| f[k].clone())
}

fn blocking(ver: &Value) -> Vec<&Value> {
    ver["findings"].as_array().expect("findings").iter().filter(|f| f["blocks_post"] == json!(true)).collect()
}

/// One face, posted by a tool that turns faster than the machine: a gate
/// problem of the machine clause.
fn over_the_spindle(c: &mut Client) {
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX (ML)" }));
    face(c, 12000.0);
}

fn face(c: &mut Client, rpm: f64) {
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 10.0 } }));
    let tool = json!({
        "kind": "end_mill", "diameter": 3.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0,
        "nose_radius": 0.0, "width": 0.0, "flute_len": 9.0, "shank_d": 4.0, "shank_len": 40.0,
        "holder_d": 44.0, "holder_len": 35.0, "material_group": "aluminum", "rpm": rpm,
        "feed": 900.0, "tool_material": "carbide", "flutes": 2
    });
    c.ok("add_tool", json!({ "name": "EM; 3", "definition": tool }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM; 3", "name": "Face1" }));
    c.ok("generate", json!({}));
}

#[test]
fn a_gate_refusal_keeps_its_text_and_gives_the_findings_of_verify() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("gate.nc");
    let mut c = Client::new();
    over_the_spindle(&mut c);
    let ver = c.ok("verify", json!({}));
    let problems: Vec<&str> = ver["gate"]["problems"].as_array().expect("problems").iter().filter_map(Value::as_str).collect();

    let (text, findings) = refused(&mut c, "post", json!({ "output": target.display().to_string() }));
    let head = format!("post: post blocked - {}", problems.join("; "));
    assert_eq!(text, format!("{head} (nothing was written to {})", target.display()));
    let gate: Vec<Value> = ver["findings"].as_array().expect("findings").iter().filter(|f| f["kind"] == "post_gate").cloned().collect();
    assert_eq!(findings, gate, "the same objects as verify gives, one for each problem");
    assert!(findings.iter().any(|f| f["gate_kind"] == "machine_limits"), "{findings:?}");
    assert!(!target.exists(), "nothing written");

    // The preview passes the same gate, and so refuses with the same data.
    let path = dir.path().join("own.cps");
    std::fs::write(&path, "function onLinear() { writeln(\"G1\"); }\n").expect("script");
    let (text, preview) = refused(&mut c, "preview_post", json!({ "path": path.display().to_string() }));
    assert!(text.starts_with("preview_post: post blocked - "), "{text}");
    assert!(preview.iter().any(|f| f["gate_kind"] == "machine_limits" && f["kind"] == "post_gate"), "{preview:?}");

    // The data belongs to its own refusal: the next one has only a text.
    let next = result(&mut c, "post", json!({ "output": "x.nc", "post": "no such post" }));
    assert_eq!(next["isError"], json!(true), "{next}");
    assert_eq!(next.get("structuredContent"), None, "{next}");
}

/// Thousands of characters of warnings on an operation with a hostile
/// label: the text is grouped, the data is not, and no text is split.
#[test]
fn each_engine_warning_is_a_finding_with_the_operation_move_and_kind_of_verify() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = deep_contour(dir.path());
    c.ok("rename_operation", json!({ "name": "C1", "new_name": HOSTILE }));
    let ver = c.ok("verify", json!({}));
    let held: Vec<[Value; 4]> = blocking(&ver).into_iter().filter(|f| f["kind"] != "post_gate").map(key).collect();
    assert!(held.iter().any(|k| k[2] == "shank_hit" && k[0] == HOSTILE), "{ver}");

    let target = dir.path().join("held.nc");
    let (text, findings) = refused(&mut c, "post", json!({ "post": "Fanuc", "output": target.display().to_string() }));
    assert!(text.contains(&format!("post blocked - {} warning(s) in ", findings.len())), "the text stays grouped: {text}");
    assert_eq!(findings.iter().map(key).collect::<Vec<_>>(), held, "one finding for each warning, as verify gives it");
    assert!(findings.iter().all(|f| f["message"].as_str().is_some_and(|m| m.starts_with("C1: "))), "the text keeps the key");
    assert!(!target.exists(), "nothing written");

    // The document preview gives the same findings, next to its texts.
    let cps = dir.path().join("own.cps");
    std::fs::write(&cps, "function onLinear() { writeln(\"G1\"); }\n").expect("script");
    let got = c.ok("preview_post", json!({ "path": cps.display().to_string() }));
    assert_eq!(got["ok"], json!(false), "{got}");
    let shown = got["findings"].as_array().expect("findings");
    assert_eq!(shown.iter().map(key).collect::<Vec<_>>(), held);
    let texts: Vec<Value> = shown.iter().map(|f| f["message"].clone()).collect();
    assert_eq!(json!(texts), got["warnings"], "the same texts in the same order");
}

/// A post script's own warning has no data. It still refuses, and its text
/// is one finding with no kind, the separator in it included.
#[test]
fn a_script_warning_stays_raw_text_and_still_refuses() {
    let dir = tempfile::tempdir().expect("temp dir");
    let cps = dir.path().join("own.cps");
    std::fs::write(&cps, format!("function onLinear() {{ writeln(\"G1\"); }}\nfunction onClose() {{ message(\"{SCRIPT}\"); }}\n")).expect("script");
    // #8341: the finding's text is marked as the refusal marks it.
    let shown = format!("[script message] {SCRIPT}");
    let raw = json!({ "op": null, "move": null, "kind": null, "message": shown, "blocks_post": true });
    let mut c = Client::new();
    face(&mut c, 5000.0);

    let target = dir.path().join("script.nc");
    let (text, findings) = refused(&mut c, "post", json!({ "post": cps.display().to_string(), "output": target.display().to_string() }));
    assert_eq!(text, format!("post: post blocked - 1 warning(s): {shown} (nothing was written to {})", target.display()));
    assert_eq!(json!(findings), json!([raw]));
    assert!(!target.exists(), "nothing written");
    let got = c.ok("preview_post", json!({ "path": cps.display().to_string() }));
    assert_eq!((&got["ok"], &got["findings"]), (&json!(false), &json!([raw])), "{got}");
    assert!(got["errors"][0]["message"].as_str().is_some_and(|m| m.contains(&shown)), "{got}");
}

/// A swallowed record refuses with its own reason (#7820). The clients get
/// the run's warnings as findings, a script's text marked as in the reason.
#[test]
fn a_swallowed_record_gives_the_script_warning_marked_in_each_door() {
    let dir = tempfile::tempdir().expect("temp dir");
    let cps = dir.path().join("swallow.cps");
    let script = "function onLinear() { writeln(\"G1\"); }\nfunction onCommand() { return false; }\n";
    std::fs::write(&cps, format!("{script}function onClose() {{ message(\"{SCRIPT}\"); }}\n")).expect("script");
    let shown = format!("[script message] {SCRIPT}");
    let mut c = Client::new();
    face(&mut c, 5000.0);
    let target = dir.path().join("swallow.nc");
    let (text, findings) = refused(&mut c, "post", json!({ "post": cps.display().to_string(), "output": target.display().to_string() }));
    assert!(text.contains("onCommand swallowed"), "{text}");
    assert!(findings.iter().any(|f| f["message"] == shown.as_str()), "{findings:?}");
    let got = c.ok("preview_post", json!({ "path": cps.display().to_string() }));
    assert!(got["errors"][0]["message"].as_str().is_some_and(|m| m.contains("onCommand swallowed")), "{got}");
    assert!(got["findings"].as_array().is_some_and(|f| f.iter().any(|f| f["message"] == shown.as_str())), "{got}");
    assert!(!target.exists(), "nothing written");
}

#[test]
fn a_written_post_gives_its_non_blocking_warnings_with_their_kinds() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("written.nc");
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX (ML)" }));
    face(&mut c, 5000.0);
    let out = c.ok("post", json!({ "post": "Fanuc", "output": target.display().to_string() }));
    assert!(target.exists(), "the warnings hold nothing: {out}");
    let warning = out["warning"].as_str().expect("the text of before");
    let findings = out["findings"].as_array().expect("findings");
    assert_eq!(findings[0]["kind"], json!("post_mismatch"), "{out}");
    assert!(findings.iter().all(|f| f["blocks_post"] == json!(false) && f["op"].is_null() && f["move"].is_null()), "{out}");
    let texts: Vec<&str> = findings.iter().filter_map(|f| f["message"].as_str()).collect();
    assert_eq!(texts.join("; "), warning, "each warning once, in order");
}

/// The job script door: the thrown Error has the findings, and a run that
/// the refusal ends gives them with its line of `errors`.
#[test]
fn a_refused_cam_post_throws_the_same_findings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("script.nc");
    let job = dir.path().join("job.cc");
    let mut c = Client::new();
    over_the_spindle(&mut c);
    let (text, findings) = refused(&mut c, "post", json!({ "output": target.display().to_string() }));
    c.ok("save_project", json!({ "path": job.display().to_string() }));
    let q = |p: &Path| json!(p.display().to_string()).to_string();
    let post = format!("cam.load({}); cam.generate(); cam.post({{ to: {} }})", q(&job), q(&target));

    let out = script::run(&post);
    assert_eq!((out.ok, &out.errors), (false, &vec![text.clone()]), "the same line as before");
    assert_eq!(out.refusal, Some(json!({ "reason": text, "findings": findings })));

    let caught = script::run(&format!("var f; try {{ {post} }} catch (e) {{ f = e.findings }} f"));
    assert_eq!(caught.result, json!(findings));
    assert_eq!((caught.ok, caught.errors, caught.refusal), (false, vec![text], None), "recorded, and the run did not end there");

    // A later error of the script is not that refusal.
    let later = script::run(&format!("try {{ {post} }} catch (e) {{}} throw new Error('later')"));
    assert_eq!(later.refusal, None, "{later:?}");
    assert!(!target.exists(), "nothing written");
}

/// One file per operation is refused with the same data, its text unchanged.
#[test]
fn a_refused_post_per_operation_gives_its_findings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = Client::new();
    over_the_spindle(&mut c);
    c.ok("set_post_options", json!({ "per_op": true }));
    let (text, findings) = refused(&mut c, "post", json!({ "output": dir.path().join("each.nc").display().to_string() }));
    assert!(text.starts_with("post: post blocked - ") && text.ends_with(&format!("(nothing was written to {})", dir.path().display())), "{text}");
    assert!(findings.iter().any(|f| f["gate_kind"] == "machine_limits" && f["kind"] == "post_gate"), "{findings:?}");
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0, "nothing written");
}

/// #8206 refuses an operation whose setup is not in the document. Each
/// door gives that refusal as data too, not only as its text.
#[test]
fn a_missing_setup_refusal_is_a_finding_in_each_door() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (saved, edited) = (dir.path().join("job.camproj"), dir.path().join("gone.camproj"));
    let target = dir.path().join("gone.nc");
    let mut c = Client::new();
    face(&mut c, 5000.0);
    c.ok("save_project", json!({ "path": saved.display().to_string() }));
    let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&saved).expect("saved")).expect("JSON");
    let rows = doc["entities"].as_array_mut().expect("entities");
    rows.iter_mut().find(|e| e["name"] == "Face1").expect("the operation")["operation"]["setup"] = json!("Gone");
    std::fs::write(&edited, doc.to_string()).expect("write");
    c.ok("open_project", json!({ "path": edited.display().to_string() }));

    let why = "Face1: its setup \"Gone\" is not in this document";
    // The shape of a gate finding of verify, which names no operation.
    let held = |findings: &[Value]| {
        let gone = findings.iter().find(|f| f["gate_kind"] == "missing_setup");
        let gone = gone.unwrap_or_else(|| panic!("{findings:?}"));
        assert_eq!((&gone["kind"], &gone["blocks_post"]), (&json!("post_gate"), &json!(true)), "{gone}");
        assert!(gone["message"].as_str().is_some_and(|m| m.starts_with(why)), "{gone}");
    };
    let out = json!({ "output": target.display().to_string() });
    held(&refused(&mut c, "post", out.clone()).1);
    let cps = dir.path().join("own.cps");
    std::fs::write(&cps, "function onLinear() { writeln(\"G1\"); }\n").expect("script");
    held(&refused(&mut c, "preview_post", json!({ "path": cps.display().to_string() })).1);
    c.ok("set_post_options", json!({ "per_op": true }));
    held(&refused(&mut c, "post", out).1);

    let q = |p: &Path| json!(p.display().to_string()).to_string();
    let got = script::run(&format!("cam.load({}); cam.post({{ to: {} }})", q(&edited), q(&target)));
    let refusal = got.refusal.unwrap_or_else(|| panic!("{:?}", got.errors));
    held(refusal["findings"].as_array().expect("findings"));
    assert!(!target.exists(), "nothing written");
}

/// A wrong-arity verb is its own error: it does not take the findings of a
/// post that the script caught before it.
#[test]
fn an_arity_error_after_a_caught_refusal_has_no_findings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("arity.nc");
    let job = dir.path().join("job.cc");
    let mut c = Client::new();
    over_the_spindle(&mut c);
    c.ok("save_project", json!({ "path": job.display().to_string() }));
    let q = |p: &Path| json!(p.display().to_string()).to_string();
    let post = format!("cam.load({}); cam.generate(); cam.post({{ to: {} }})", q(&job), q(&target));
    let got = script::run(&format!("try {{ {post} }} catch (e) {{}} cam.post()"));
    assert_eq!(got.errors.last().map(String::as_str), Some("post: takes 1 argument(s), got 0"), "{got:?}");
    assert_eq!(got.refusal, None, "{got:?}");
}
