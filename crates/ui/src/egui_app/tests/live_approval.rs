//! #7033: a live `save_project` from the CLI that the gate refuses meets
//! an approval request in the window. The caller is told what to do; only
//! the operator's click in the window approves it, and only for the request
//! that the window showed.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;
use camcraft_app::mcp::{Inbox, Request};
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, Sender};

struct Rig {
    harness: Harness<'static, ShellUi>,
    tx: Sender<Request>,
    next_id: u64,
}

impl Rig {
    fn new() -> Self {
        let mut harness = Harness::builder()
            .with_size(Vec2::new(1280.0, 720.0))
            .build_ui_state(frame, ShellUi::blank());
        let (tx, inbox) = Inbox::channel();
        harness.state_mut().state.ui_link = Some(inbox);
        Self { harness, tx, next_id: 1 }
    }

    fn send(&mut self, tool: &str, args: &Value) -> Receiver<Option<String>> {
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": tool, "arguments": args } })
        .to_string();
        let (request, rx) = Request::pair(line);
        self.tx.send(request).expect("the window's inbox is open");
        rx
    }

    /// One call and the window's answer text (the tool's own text).
    fn call(&mut self, tool: &str, args: &Value) -> String {
        let rx = self.send(tool, args);
        self.harness.run();
        reply_text(&rx)
    }

    fn pending_target(&self) -> Option<String> {
        self.harness.state().state.live_approval.pending().and_then(|r| r.target()).map(str::to_owned)
    }
}

fn reply_text(rx: &Receiver<Option<String>>) -> String {
    let reply = rx.try_recv().expect("the window answered").expect("a reply line");
    let reply: Value = serde_json::from_str(&reply).expect("json");
    reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned()
}

fn target(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft-7033-{}-{name}.camproj", std::process::id()))
}

/// The path as the request shows it: its existing folder resolved by the system.
fn shown(path: &std::path::Path) -> String {
    let dir = path.parent().and_then(|d| std::fs::canonicalize(d).ok()).unwrap_or_default();
    dir.join(path.file_name().unwrap_or_default()).display().to_string()
}

#[test]
fn a_refused_live_save_tells_the_caller_that_approval_is_pending_in_the_window() {
    let path = target("pending");
    let _ = std::fs::remove_file(&path);
    let mut rig = Rig::new();
    let text = rig.call("save_project", &json!({ "path": path }));
    assert!(text.contains("approval pending"), "the caller learns what is open: {text}");
    assert!(text.contains("in the CamCraft window"), "{text}");
    assert!(text.contains("\"Approve save_project?\""), "{text}");
    assert!(text.contains(&shown(&path)), "the answer names the exact path: {text}");
    assert!(text.contains("Nothing was written"), "{text}");
    assert!(text.contains("Approve it there, then send the same call again with the same arguments"), "{text}");
    assert!(
        text.contains(&format!(
            "covers that one call and expires after {} s",
            camcraft_app::mcp::APPROVAL_LIFETIME.as_secs()
        )),
        "{text}"
    );
    assert!(!path.exists(), "nothing is written before the operator answers");
}

#[test]
fn the_window_shows_the_exact_path_with_approve_and_refuse() {
    let path = target("shown");
    let mut rig = Rig::new();
    assert!(rig.harness.query_by_label("Approve").is_none(), "no request, no prompt");
    rig.call("save_project", &json!({ "path": path }));
    let h = &rig.harness;
    h.get_by_label("Approve");
    h.get_by_label("Refuse");
    h.get_by_label("Operation: save_project");
    h.get_by_label(&format!("Path: {}", shown(&path)));
    h.get_by_label("Document: not saved yet");
    assert_eq!(rig.pending_target(), Some(shown(&path)));
    assert_eq!(h.state().state.status, "agent: a call waits for your approval");
    assert!(!path.exists());
}

#[test]
fn the_click_approves_one_repeat_of_that_call_and_the_caller_cannot_click() {
    let path = target("approved");
    let _ = std::fs::remove_file(&path);
    let args = json!({ "path": path });
    let mut rig = Rig::new();
    for _ in 0..3 {
        let text = rig.call("save_project", &args);
        assert!(text.contains("approval pending"), "{text}");
        assert!(!path.exists(), "repeating the call is not an approval");
    }
    rig.harness.get_by_label("Approve").click();
    rig.harness.run();
    assert!(rig.harness.query_by_label("Approve").is_none(), "the prompt is answered");
    assert!(!path.exists(), "the click alone writes nothing: the caller repeats the call");
    let rx = rig.send("save_project", &args);
    rig.harness.run();
    let reply: Value = serde_json::from_str(&rx.try_recv().expect("answer").expect("line")).expect("json");
    assert_eq!(reply["result"]["isError"], json!(false), "{reply}");
    assert!(path.exists(), "the approved call wrote the exact path");
    // A replay of the same call asks again and writes nothing new.
    let _ = std::fs::remove_file(&path);
    let text = rig.call("save_project", &args);
    assert!(text.contains("approval pending"), "{text}");
    assert!(!path.exists(), "an approval covers one call");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn two_queued_requests_show_one_at_a_time_and_the_click_goes_to_the_shown_one() {
    let (one, two) = (target("queue-a"), target("queue-b"));
    let _ = (std::fs::remove_file(&one), std::fs::remove_file(&two));
    let mut rig = Rig::new();
    rig.call("save_project", &json!({ "path": one }));
    let text = rig.call("post", &json!({ "output": two }));
    assert!(text.contains("another approval request (save_project) waits"), "{text}");
    rig.harness.get_by_label(&format!("Path: {}", shown(&one)));
    assert!(rig.harness.query_by_label("Operation: post").is_none(), "the second call is not shown");
    rig.harness.get_by_label("Approve").click();
    rig.harness.run();
    rig.call("save_project", &json!({ "path": one }));
    assert!(one.exists(), "the shown call ran");
    let text = rig.call("post", &json!({ "output": two }));
    assert!(text.contains("post: approval pending"), "the second call asks only now: {text}");
    rig.harness.get_by_label("Operation: post");
    assert!(!two.exists());
    let _ = std::fs::remove_file(&one);
}

#[test]
fn a_click_in_the_frame_a_new_request_appears_answers_nothing() {
    let (one, two) = (target("swap-a"), target("swap-b"));
    let mut rig = Rig::new();
    rig.call("save_project", &json!({ "path": one }));
    let approve = rig.harness.get_by_label("Approve").rect().center();
    rig.harness.get_by_label("Refuse").click();
    rig.harness.step();
    assert!(rig.harness.state().state.live_approval.pending().is_none(), "A was refused");
    // B arrives in the very next frame, under the operator's next click.
    rig.send("save_project", &json!({ "path": two }));
    let events = &mut rig.harness.input_mut().events;
    events.push(egui::Event::PointerMoved(approve));
    for pressed in [true, false] {
        events.push(egui::Event::PointerButton {
            pos: approve,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
    }
    rig.harness.step();
    rig.harness.run();
    assert_eq!(rig.pending_target(), Some(shown(&two)), "B still waits: the click was aimed at A");
    let text = rig.call("save_project", &json!({ "path": two }));
    assert!(text.contains("approval pending"), "nothing was granted: {text}");
    assert!(!two.exists());
}

#[test]
fn escape_answers_only_the_prompt_on_top_and_a_held_save_stays() {
    let path = target("over-held");
    let mut rig = Rig::new();
    rig.harness.state_mut().state.save_guard.held = Some(std::path::PathBuf::from("job.camproj"));
    rig.harness.run();
    rig.call("save_project", &json!({ "path": path }));
    rig.harness.key_press(egui::Key::Escape);
    rig.harness.run();
    let st = &rig.harness.state().state;
    assert!(st.live_approval.pending().is_none(), "Escape refused the visible approval");
    assert!(st.save_guard.held.is_some(), "the held Save under it stays");
    let text = rig.call("save_project", &json!({ "path": path }));
    assert!(text.contains("the operator refused this request"), "{text}");
}

#[test]
fn approve_works_while_a_prompt_under_it_is_open() {
    let path = target("over-click");
    let _ = std::fs::remove_file(&path);
    let mut rig = Rig::new();
    rig.harness.state_mut().state.save_guard.held = Some(std::path::PathBuf::from("job.camproj"));
    rig.harness.run();
    rig.call("save_project", &json!({ "path": path }));
    rig.harness.get_by_label("Approve").click();
    rig.harness.run();
    assert!(rig.harness.state().state.live_approval.pending().is_none(), "the visible prompt took the click");
    rig.call("save_project", &json!({ "path": path }));
    assert!(path.exists(), "the approved call ran");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn with_the_unsaved_prompt_open_the_caller_learns_that_no_request_is_pending() {
    let path = target("covered");
    let mut rig = Rig::new();
    rig.harness.state_mut().state.unsaved_prompt = Some(crate::state::CommandKind::NewDocument);
    rig.harness.run();
    let text = rig.call("save_project", &json!({ "path": path }));
    assert!(text.contains("approval unavailable") && text.contains("File > Save As"), "{text}");
    assert!(text.contains("Close the open CamCraft dialog first, then retry"), "{text}");
    assert!(!text.contains("waiting for approval in the CamCraft window"), "{text}");
    assert!(!text.contains("\"Approve save_project?\""), "{text}");
    assert!(rig.harness.state().state.live_approval.pending().is_none());

    let import_text = rig.call("import_model", &json!({ "path": target("model").with_extension("step") }));
    assert!(import_text.contains("approval unavailable"), "{import_text}");
    assert!(import_text.contains("Close the open CamCraft dialog first, then retry"), "{import_text}");
    assert!(!import_text.contains("waiting for approval in the CamCraft window"), "{import_text}");
    assert!(rig.harness.state().state.live_approval.pending().is_none());
}

#[test]
fn file_new_ends_the_approval_of_an_unsaved_document() {
    let path = target("new-doc");
    let _ = std::fs::remove_file(&path);
    let args = json!({ "path": path });
    let mut rig = Rig::new();
    rig.call("save_project", &args);
    rig.harness.get_by_label("Approve").click();
    rig.harness.run();
    rig.harness.state_mut().state.pending.push_back(crate::state::CommandKind::NewDocument);
    rig.harness.run();
    let text = rig.call("save_project", &args);
    assert!(text.contains("approval pending"), "the new document needs its own approval: {text}");
    assert!(!path.exists());
}

#[test]
fn the_window_drops_a_request_of_another_document_without_a_new_call() {
    let mut rig = Rig::new();
    rig.call("save_project", &json!({ "path": target("doc-change") }));
    rig.harness.get_by_label("Approve");
    rig.harness.state_mut().state.project_path = Some(target("other-doc"));
    rig.harness.run();
    assert!(rig.harness.query_by_label("Approve").is_none(), "the stale request left the window");
    assert!(rig.harness.state().state.live_approval.pending().is_none());
}

#[test]
fn refuse_and_escape_write_nothing_and_the_caller_is_told() {
    for escape in [false, true] {
        let path = target(if escape { "escape" } else { "refuse" });
        let args = json!({ "path": path });
        let mut rig = Rig::new();
        rig.call("save_project", &args);
        if escape {
            rig.harness.key_press(egui::Key::Escape);
        } else {
            rig.harness.get_by_label("Refuse").click();
        }
        rig.harness.run();
        assert!(rig.harness.query_by_label("Approve").is_none(), "the prompt is answered");
        let text = rig.call("save_project", &args);
        assert!(text.contains("the operator refused this request"), "escape={escape}: {text}");
        assert!(!path.exists(), "escape={escape}: a refusal writes nothing");
    }
}

#[test]
fn an_approved_call_still_meets_the_tools_own_refusals() {
    let path = std::env::temp_dir().join(format!("camcraft-7033-{}-missing-dir", std::process::id())).join("x.camproj");
    let args = json!({ "path": path });
    let mut rig = Rig::new();
    rig.call("save_project", &args);
    rig.harness.get_by_label("Approve").click();
    rig.harness.run();
    let text = rig.call("save_project", &args);
    assert!(!text.contains("approval pending"), "the approval was used: {text}");
    assert!(!text.is_empty() && !path.exists(), "the save refused by name and wrote nothing: {text}");
}

#[test]
fn a_post_asks_in_the_window_too() {
    let out = target("post").with_extension("nc");
    let mut rig = Rig::new();
    let text = rig.call("post", &json!({ "output": out }));
    assert!(text.contains("post: approval pending"), "{text}");
    rig.harness.get_by_label("Operation: post");
    rig.harness.get_by_label(&format!("Path: {}", shown(&out)));
    assert!(!out.exists());
}

#[test]
fn live_mcp_post_does_not_publish_while_a_window_post_checks() {
    let dir = std::env::temp_dir().join(format!("camcraft-post-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let output = dir.join("part.nc");
    let mut rig = Rig::new();
    rig.harness = super::super::shell_harness();
    super::super::post_refusal::make_the_seed_postable(&mut rig.harness);
    let (tx, inbox) = Inbox::channel();
    rig.tx = tx;
    let st = &mut rig.harness.state_mut().state;
    st.ui_link = Some(inbox);
    let (release, hold) = std::sync::mpsc::channel::<()>();
    st.post_jobs.background = true;
    st.post_jobs.before = Some(Box::new(move || { let _ = hold.recv(); }));
    st.pending.push_back(CommandKind::PostProgramFile(output.clone()));
    st.drain_actions();
    assert!(st.post_jobs.busy());
    let request = dir.join("mcp.nc");
    let args = json!({ "output": request });
    for stopping in [false, true] {
        if stopping {
            rig.harness.state_mut().state.cancel_post();
        }
        let text = rig.call("post", &args);
        assert!(text.contains("refused") && text.contains("still running or stopping"), "{text}");
        assert!(text.contains("part.nc") && text.contains("mcp.nc"), "{text}");
        assert!(!output.exists() && !request.exists());
    }
    drop(release);
    rig.harness.state_mut().state.post_jobs.join_stopped();
    let text = rig.call("post", &args);
    assert!(text.contains("approval pending"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
