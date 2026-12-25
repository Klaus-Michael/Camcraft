//! The job that the `process` lane runs, and what a finished run prints.
//! Moved out of `cli.rs` to keep that file from growing (#5859).
//! Provenance: our own CLI shape, as `cli.rs`.

use crate::script;

use serde_json::{json, Map, Value};
use std::path::Path;

/// The process lane's generated job: the verbs a headless project
/// run always means, spelled exactly as a hand-written script would.
/// No second code path: the CLI's project processing IS a script run.
pub(crate) fn process_script(
    proj: &Path,
    out: Option<&Path>,
    cps: Option<&str>,
    post_options: &Map<String, Value>,
    planner: Option<&str>,
) -> String {
    let mut opts = json!({ "to": out.map(|p| p.display().to_string()) });
    if let Some(c) = cps {
        opts["cps"] = json!(c);
    }
    if !post_options.is_empty() {
        opts["options"] = Value::Object(post_options.clone());
    }
    let mut s = format!("cam.load({});\n", json!(proj.display().to_string()));
    // #8180: the planner of the run, after the load and before the generate.
    if let Some(p) = planner {
        s.push_str(&format!("cam.call(\"set_planner\", {});\n", json!({ "planner": p })));
    }
    s.push_str("cam.generate();\n");
    if out.is_some() {
        // #5859: the answer is verify's report, and the findings of the
        // written post ride it under their own key.
        s.push_str(&format!("var posted = cam.post({opts});\nvar report = cam.verify();\n"));
        s.push_str("report.post_findings = posted.findings;\nreport");
        return s;
    }
    s.push_str("cam.verify()");
    s
}

/// One finished run on the streams: logs, then the parked answer
/// (stdout), refusals (stderr). The returned code is the verdict.
pub(crate) fn report(out: &script::ScriptOutcome, post_requested: bool) -> i32 {
    for line in &out.logs {
        println!("{line}");
    }
    for line in &out.errors {
        eprintln!("camcraft-cli: {line}");
    }
    if !out.result.is_null() {
        println!("{}", out.result);
    }
    // #5859: a post that refused ended the run, so there is no answer;
    // its findings go to stdout as data. The text stays on stderr.
    if let Some(refusal) = &out.refusal {
        println!("{refusal}");
    }
    if !out.ok {
        return 1;
    }
    // No post asked for: the verify report is the verdict, and a
    // stale or gated job does not exit clean (verify is a question,
    // the CLI's contract is the answer).
    if !post_requested && out.result.get("ok") == Some(&json!(false)) {
        eprintln!("camcraft-cli: the job is not clean - see the verify report");
        return 1;
    }
    0
}
