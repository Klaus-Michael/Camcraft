//! #5859 I4: the CLI prints the findings of a refused post as one JSON
//! line on stdout, next to the unchanged text on stderr, and `process -o`
//! names the warnings of the written post in its JSON answer.
//! Provenance: our own CLI contract; the job is made here.
//!
//! Gate map: covers app::cli_run (report, process_script).

use camcraft_app::script;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A saved job: one face over a box, on a machine, by a tool that turns at `rpm`.
fn job(dir: &Path, rpm: f64) -> PathBuf {
    let path = dir.join("job.cc");
    let tool = json!({
        "kind": "end_mill", "diameter": 3.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0,
        "nose_radius": 0.0, "width": 0.0, "flute_len": 9.0, "shank_d": 4.0, "shank_len": 40.0,
        "holder_d": 44.0, "holder_len": 35.0, "material_group": "aluminum", "rpm": rpm,
        "feed": 900.0, "tool_material": "carbide", "flutes": 2
    });
    let out = script::run(&format!(
        "cam.call('load_machine', {{ builtin: 'Tormach 770MX (ML)' }});\n\
         cam.call('set_stock', {{ box: {{ dx: 40, dy: 40, dz: 10 }} }});\n\
         cam.call('add_tool', {{ name: 'EM', definition: {tool} }});\n\
         cam.call('add_operation', {{ kind: 'Face', tool: 'EM', name: 'Face1' }});\n\
         cam.save({})",
        json!(path.display().to_string())
    ));
    assert!(out.ok, "{:?}", out.errors);
    path
}

fn process(job: &Path, nc: &Path, more: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"));
    cmd.arg("process").arg(job).arg("-o").arg(nc).args(more);
    cmd.output().expect("the CLI runs")
}

/// The last line of stdout as JSON.
fn answer(o: &Output) -> Value {
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    serde_json::from_str(text.lines().last().unwrap_or_default()).unwrap_or_else(|e| panic!("{e}: {text}"))
}

#[test]
fn a_refused_post_prints_its_findings_on_stdout_and_its_text_on_stderr() {
    let dir = tempfile::tempdir().expect("temp dir");
    let nc = dir.path().join("out.nc");
    let o = process(&job(dir.path(), 12000.0), &nc, &[]);
    assert_eq!(o.status.code(), Some(1), "refused");
    assert!(!nc.exists(), "nothing written");
    let got = answer(&o);
    let reason = got["reason"].as_str().expect("the reason");
    assert!(String::from_utf8_lossy(&o.stderr).contains(&format!("camcraft-cli: {reason}\n")), "the same text on stderr");
    let limits = got["findings"].as_array().expect("findings").iter().find(|f| f["gate_kind"] == "machine_limits");
    let limits = limits.unwrap_or_else(|| panic!("{got}"));
    assert_eq!((&limits["kind"], &limits["blocks_post"]), (&json!("post_gate"), &json!(true)));
}

#[test]
fn a_written_post_names_its_warnings_in_the_answer() {
    let dir = tempfile::tempdir().expect("temp dir");
    let nc = dir.path().join("out.nc");
    let o = process(&job(dir.path(), 5000.0), &nc, &["--cps", "Fanuc"]);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(nc.exists());
    let got = answer(&o);
    assert_eq!(got["ok"], json!(true), "verify's report, as before: {got}");
    assert_eq!(got["post_findings"][0]["kind"], json!("post_mismatch"), "{got}");
    assert_eq!(got["post_findings"][0]["blocks_post"], json!(false), "{got}");
}

/// #8206: the script door of the CLI gives the missing-setup refusal as data.
#[test]
fn a_missing_setup_refusal_reaches_stdout_of_the_script_lane() {
    let dir = tempfile::tempdir().expect("temp dir");
    let proj = job(dir.path(), 5000.0);
    let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&proj).expect("saved")).expect("JSON");
    let rows = doc["entities"].as_array_mut().expect("entities");
    rows.iter_mut().find(|e| e["name"] == "Face1").expect("the operation")["operation"]["setup"] = json!("Gone");
    let edited = dir.path().join("gone.camproj");
    std::fs::write(&edited, doc.to_string()).expect("write");
    let q = |p: &Path| json!(p.display().to_string()).to_string();
    let run = dir.path().join("run.js");
    let nc = dir.path().join("out.nc");
    std::fs::write(&run, format!("cam.load({}); cam.post({{ to: {} }})", q(&edited), q(&nc))).expect("script");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"));
    let o = cmd.arg("script").arg(&run).output().expect("the CLI runs");
    assert_eq!(o.status.code(), Some(1), "refused");
    assert!(!nc.exists(), "nothing written");
    let got = answer(&o);
    let gone = got["findings"].as_array().expect("findings").iter().find(|f| f["gate_kind"] == "missing_setup");
    let gone = gone.unwrap_or_else(|| panic!("{got}"));
    assert_eq!((&gone["kind"], &gone["blocks_post"]), (&json!("post_gate"), &json!(true)));
}
