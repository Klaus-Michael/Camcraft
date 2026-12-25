//! #8551: when the post refuses the program, `verify` says so: `ok` is
//! false and a finding names the row and the reason. Before, the post's
//! plan of the program was read only after the gate, so `verify` answered
//! `ok: true` for a program that no post wrote.
//! Gate map: covers app::posting (review, streams), app::program_entry and
//! app::mcp (verify).
//! Provenance: our own block, our own numbers.

use super::{job, row, saved, write};
use crate::{Client, tmp_dir};
use serde_json::{Value, json};
use std::path::Path;

/// Generate, verify and post what the client holds. The two doors must
/// agree. The answer of verify, and the refusal of the post.
pub(super) fn doors(c: &mut Client, dir: &Path) -> (Value, Option<String>) {
    c.ok("generate", json!({}));
    let verify = c.ok("verify", json!({}));
    let nc = dir.join("out.nc");
    let (refused, body) = c.call("post", json!({ "output": nc, "post": "Grbl 1.1" }));
    assert_eq!(nc.exists(), !refused, "{body}");
    assert_eq!(verify["ok"], json!(!refused), "verify and the post do not agree: {verify:#} / {body}");
    (verify, refused.then(|| body.as_str().unwrap_or_default().to_owned()))
}

/// Exactly one blocking finding holds `text`, with the gate kind `kind`.
pub(super) fn named(verify: &Value, kind: &str, text: &str) {
    let all = verify["findings"].as_array().expect("findings");
    let hits: Vec<&Value> = all.iter().filter(|f| f["message"].as_str().is_some_and(|m| m.contains(text))).collect();
    assert_eq!(hits.len(), 1, "{text}: {all:#?}");
    assert_eq!((&hits[0]["gate_kind"], &hits[0]["blocks_post"]), (&json!(kind), &json!(true)), "{text}");
}

fn entry(c: &mut Client, action: &str, after: &str) -> String {
    let e = c.ok("add_program_entry", json!({ "action": action, "after": after }));
    e["entry"].as_str().expect("the entry key").to_owned()
}

fn opened(dir: &Path, doc: &Value) -> Client {
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": write(dir, "edited.camproj", doc) }));
    c
}

#[test]
fn verify_names_each_entry_of_a_missing_setup() {
    let dir = tmp_dir("verify-door-entries");
    let mut c = job(&dir);
    let keys = [entry(&mut c, "program-stop", "Finish"), entry(&mut c, "go-home", "Finish")];
    let mut doc = saved(&mut c, &dir);
    for key in &keys {
        row(&mut doc, key)["entry"]["setup"] = json!("Gone");
    }
    let (verify, why) = doors(&mut opened(&dir, &doc), &dir);
    assert!(why.is_some_and(|w| w.contains("its setup \"Gone\" is not in this document")));
    for key in &keys {
        named(&verify, "missing_setup", &format!("{key}: its setup \"Gone\" is not in this document"));
    }
    // A suppressed entry is not in the program: both doors are open.
    for key in &keys {
        row(&mut doc, key)["entry"]["suppressed"] = json!(true);
    }
    let _ = std::fs::remove_file(dir.join("out.nc"));
    assert_eq!(doors(&mut opened(&dir, &doc), &dir).1, None);
}

#[test]
fn verify_names_a_folder_and_a_profile_of_a_missing_setup() {
    let dir = tmp_dir("verify-door-folder");
    let mut c = job(&dir);
    let folder = c.ok("create_pattern_folder", json!({
        "pattern": { "type": "linear", "dir": [1.0, 0.0], "count": 2, "spacing": 10.0 },
        "members": ["Finish"]
    }));
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, folder["key"].as_str().expect("the folder key"))["pattern"]["setup"] = json!("Gone");
    let (verify, _) = doors(&mut opened(&dir, &doc), &dir);
    named(&verify, "pattern_copy", "its setup \"Gone\" is not in this document");

    let dir = tmp_dir("verify-door-profile");
    let mut c = job(&dir);
    let dxf = super::refs::write_plate(&dir);
    c.ok("import_dxf", json!({ "path": dxf, "name": "plate" }));
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, "plate")["sketch"]["setup"] = json!("Gone");
    let (verify, _) = doors(&mut opened(&dir, &doc), &dir);
    named(&verify, "missing_setup", "plate: its setup \"Gone\" is not in this document");
}

/// The other refusals of the gaps: two after-actions in one gap.
#[test]
fn verify_names_a_gap_that_the_post_refuses() {
    let dir = tmp_dir("verify-door-gap");
    let mut c = job(&dir);
    assert_eq!(doors(&mut c, &dir).1, None, "the plain job posts");
    std::fs::remove_file(dir.join("out.nc")).expect("the program");
    entry(&mut c, "program-stop", "Finish");
    assert_eq!(doors(&mut c, &dir).1, None, "one stop in the gap posts");
    std::fs::remove_file(dir.join("out.nc")).expect("the program");
    entry(&mut c, "go-home", "Finish");
    let (verify, why) = doors(&mut c, &dir);
    assert!(why.is_some_and(|w| w.contains("already ends with")));
    named(&verify, "program_plan", "already ends with");
}

/// Two tools of one machine with one number: the post's tool law.
#[test]
fn verify_names_two_tools_with_one_number() {
    let dir = tmp_dir("verify-door-number");
    let mut c = job(&dir);
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0600-4FL", "source": "stock", "name": "Top face" }));
    let mut doc = saved(&mut c, &dir);
    for tool in ["ball", "EM-0600-4FL"] {
        row(&mut doc, tool)["tool"]["number"] = json!(7);
    }
    let (verify, why) = doors(&mut opened(&dir, &doc), &dir);
    let text = "would both post as T7";
    assert!(why.is_some_and(|w| w.contains(text)));
    named(&verify, "program_plan", text);
}
