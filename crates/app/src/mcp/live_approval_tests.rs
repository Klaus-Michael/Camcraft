//! #7033: the approval request of a live call, state by state. Each arm
//! asserts the value the caller or the window sees, and that nothing runs
//! without the operator's click.

use super::*;
use crate::commands::History;
use crate::mcp::{answer_live_with, LiveGate, LiveOptions};
use crate::world::new_world;

fn line(id: u64, tool: &str, args: &Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": tool, "arguments": args } })
        .to_string()
}

fn text(verdict: Verdict) -> String {
    let Verdict::Answer(Some(reply)) = verdict else { panic!("expected an answer, got {verdict:?}") };
    let reply: Value = serde_json::from_str(&reply).expect("json");
    assert_eq!(reply["result"]["isError"], json!(true), "{reply}");
    reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned()
}

/// A folder that does not exist: its paths resolve by name only.
fn root() -> PathBuf {
    std::env::temp_dir().join(format!("camcraft-7033-none-{}", std::process::id()))
}

fn at(name: &str) -> String {
    root().join(name).display().to_string()
}

fn save(path: &str) -> Value {
    json!({ "path": path })
}

const WIN: Window<'static> = Window { document: None, base: None, can_ask: true };

fn doc(path: &Path) -> Window<'_> {
    Window { document: Some(path), ..WIN }
}

/// Approve the pending request as the window's button does.
fn click(a: &mut LiveApproval, document: Option<&Path>, now: Instant) -> bool {
    let serial = a.pending().map(ApprovalRequest::serial).expect("a request waits");
    a.approve(serial, document, now)
}

#[test]
fn a_gated_call_opens_one_request_and_tells_the_caller_what_to_do() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let path = at("a.camproj");
    let said = text(a.gate(&line(1, "save_project", &save(&path)), &WIN, now));
    assert!(said.contains("approval pending"), "{said}");
    assert!(said.contains("in the CamCraft window"), "{said}");
    assert!(said.contains("\"Approve save_project?\""), "{said}");
    assert!(said.contains(&path), "{said}");
    assert!(said.contains("Nothing was written"), "{said}");
    assert!(said.contains("Approve it there, then send the same call again with the same arguments"), "{said}");
    assert!(
        said.contains(&format!("covers that one call and expires after {} s", LIFETIME.as_secs())),
        "{said}"
    );
    let request = a.pending().expect("the window has a request");
    assert_eq!(request.tool(), "save_project");
    assert_eq!(request.target(), Some(path.as_str()));
    let lines = request.lines();
    assert_eq!(lines[0], "Operation: save_project");
    assert_eq!(lines[1], format!("Path: {path}"));
    assert_eq!(lines[2], "Document: not saved yet");
    assert_eq!(lines[3], "Arguments: {}", "the path is its own line: {lines:?}");
}

#[test]
fn the_caller_cannot_approve_its_own_request() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save(&at("a.camproj")));
    for n in 0..5 {
        let said = text(a.gate(&call, &WIN, now + Duration::from_secs(n)));
        assert!(said.contains("approval pending"), "repeat {n}: {said}");
    }
    assert!(a.pending().is_some(), "the request still waits for the window");
}

#[test]
fn an_approval_covers_one_call_with_the_same_arguments_once() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let (one, two) = (at("a.camproj"), at("b.camproj"));
    let call = line(1, "save_project", &save(&one));
    text(a.gate(&call, &WIN, now));
    assert!(click(&mut a, None, now));
    assert!(a.pending().is_none());
    // A changed path is a new request, not a run.
    let other = text(a.gate(&line(2, "save_project", &save(&two)), &WIN, now));
    assert!(other.contains(&two) && other.contains("approval pending"), "{other}");
    assert_eq!(a.pending().and_then(ApprovalRequest::target), Some(two.as_str()));
    // The approved call still runs, with exactly its approval.
    let Verdict::Run(Some(approved)) = a.gate(&call, &WIN, now) else { panic!("approved call must run") };
    let gate = LiveGate { approved: Some(approved), auto_approve_non_critical: false };
    assert!(gate.check("save_project", &save(&one)).is_ok());
    assert!(gate.check("save_project", &save(&two)).is_err());
}

#[test]
fn a_second_call_never_replaces_the_request_on_screen() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let path = at("a.camproj");
    text(a.gate(&line(1, "save_project", &save(&path)), &WIN, now));
    let shown = a.pending().map(ApprovalRequest::serial).expect("request");
    assert!(!a.drawn(shown), "the first frame of a request is not yet seen");
    for (id, tool, args) in [(2, "post", json!({ "output": at("x.nc") })), (3, "save_project", save(&at("b.camproj")))] {
        let said = text(a.gate(&line(id, tool, &args), &WIN, now));
        assert!(said.contains("another approval request (save_project) waits"), "{said}");
        assert!(said.contains("Nothing was written"), "{said}");
    }
    let request = a.pending().expect("the first request stays");
    assert_eq!((request.serial(), request.target()), (shown, Some(path.as_str())));
    assert!(a.drawn(shown), "the same request in the next frame is seen");
    // A click bound to another serial grants nothing.
    assert!(!a.approve(shown + 1, None, now));
    assert!(a.approve(shown, None, now));
    assert!(matches!(a.gate(&line(4, "post", &json!({ "output": at("x.nc") })), &WIN, now), Verdict::Answer(_)));
}

#[test]
fn a_refused_request_writes_nothing_and_is_told_once() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save(&at("a.camproj")));
    text(a.gate(&call, &WIN, now));
    let serial = a.pending().map(ApprovalRequest::serial).expect("request");
    a.refuse(serial + 1, now);
    assert!(a.pending().is_some(), "a refusal of another serial changes nothing");
    a.refuse(serial, now);
    let said = text(a.gate(&call, &WIN, now));
    assert!(said.contains("the operator refused this request"), "{said}");
    assert!(said.contains("Nothing was written"), "{said}");
    assert!(a.pending().is_none(), "a refusal opens no new request");
    let again = text(a.gate(&call, &WIN, now));
    assert!(again.contains("approval pending"), "asking again is allowed: {again}");
}

#[test]
fn an_expired_request_cannot_be_approved_and_an_old_approval_runs_nothing() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save(&at("a.camproj")));
    let late = now + LIFETIME + Duration::from_secs(1);
    // The window shows a request nobody answered for too long: no expire()
    // ran, and the click still grants nothing.
    text(a.gate(&call, &WIN, now));
    assert!(!click(&mut a, None, late), "a stale request is not granted");
    assert!(text(a.gate(&call, &WIN, late)).contains("approval pending"));
    // An approval ends after its lifetime too.
    assert!(click(&mut a, None, late));
    let said = text(a.gate(&call, &WIN, late + LIFETIME + Duration::from_secs(1)));
    assert!(said.contains("approval pending"), "an old approval is gone: {said}");
    a.expire(None, late + LIFETIME * 3);
    assert!(a.pending().is_none(), "the window drops the stale request");
}

#[test]
fn an_approval_is_for_the_document_that_asked() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save(&at("a.camproj")));
    let (one, two) = (root().join("one.camproj"), root().join("two.camproj"));
    text(a.gate(&call, &doc(&one), now));
    assert!(!click(&mut a, Some(&two), now), "a click with another document open grants nothing");
    assert!(click(&mut a, Some(&one), now));
    let said = text(a.gate(&call, &doc(&two), now));
    assert!(said.contains("approval pending"), "{said}");
    let shown = a.pending().map(|r| r.lines().to_vec()).unwrap_or_default();
    assert_eq!(shown[2], format!("Document: {}", two.display()));
}

#[test]
fn a_new_unsaved_document_drops_the_approval_of_the_old_one() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save(&at("a.camproj")));
    text(a.gate(&call, &WIN, now));
    assert!(click(&mut a, None, now));
    a.new_document();
    let said = text(a.gate(&call, &WIN, now));
    assert!(said.contains("approval pending"), "File > New ends the approval: {said}");
    a.new_document();
    assert!(a.pending().is_none(), "and the request");
}

#[test]
fn calls_that_need_no_approval_and_the_live_refusals_pass_through() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    assert!(matches!(a.gate(&line(1, "list_tools", &json!({})), &WIN, now), Verdict::Run(None)));
    assert!(matches!(a.gate("{\"jsonrpc\":\"2.0\",\"method\":\"ping\",\"id\":2}", &WIN, now), Verdict::Run(None)));
    assert!(matches!(a.gate("not json", &WIN, now), Verdict::Run(None)));
    // open_project keeps its own refusal (the live session answers it).
    assert!(matches!(a.gate(&line(3, "open_project", &save(&at("a.camproj"))), &WIN, now), Verdict::Run(None)));
    assert!(a.pending().is_none());
}

#[test]
fn a_notification_or_malformed_call_opens_no_request() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let params = json!({ "name": "save_project", "arguments": save(&at("a.camproj")) });
    for msg in [
        json!({ "jsonrpc": "2.0", "method": "tools/call", "params": params }),
        json!({ "jsonrpc": "2.0", "id": null, "method": "tools/call", "params": params }),
        json!({ "jsonrpc": "2.0", "id": [1], "method": "tools/call", "params": params }),
        json!({ "id": 1, "method": "tools/call", "params": params }),
    ] {
        assert!(matches!(a.gate(&msg.to_string(), &WIN, now), Verdict::Run(None)), "{msg}");
        assert!(a.pending().is_none(), "{msg} must not open or replace a request");
    }
}

#[test]
fn when_another_prompt_covers_the_window_no_request_is_opened() {
    let mut a = LiveApproval::default();
    let busy = Window { can_ask: false, ..WIN };
    let call = line(1, "save_project", &save(&at("a.camproj")));
    let said = text(a.gate(&call, &busy, Instant::now()));
    assert!(said.contains("approval unavailable") && said.contains("no approval request is pending"), "{said}");
    assert!(said.contains("Close the open CamCraft dialog first, then retry"), "{said}");
    assert!(!said.contains("waiting for approval in the CamCraft window"), "{said}");
    assert!(!said.contains("\"Approve save_project?\""), "{said}");
    assert!(said.contains("File > Save As"), "the window's own way is named: {said}");
    assert!(a.pending().is_none());

    // Even if a request was already opened before another dialog covered it,
    // retrying while covered reports the blocked-dialog refusal rather than
    // claiming it is waiting cleanly in the window.
    let now = Instant::now();
    let opened = text(a.gate(&call, &WIN, now));
    assert!(opened.contains("waiting for approval in the CamCraft window"), "{opened}");
    let covered = text(a.gate(&call, &busy, now));
    assert!(covered.contains("approval unavailable"), "{covered}");
    assert!(covered.contains("Close the open CamCraft dialog first, then retry"), "{covered}");
    assert!(!covered.contains("waiting for approval in the CamCraft window"), "{covered}");
}

#[test]
fn a_post_asks_the_same_way_and_runs_only_after_the_click() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let out = at("job.nc");
    let call = line(1, "post", &json!({ "output": out }));
    let said = text(a.gate(&call, &WIN, now));
    assert!(said.contains("post: approval pending") && said.contains(&out), "{said}");
    assert!(click(&mut a, None, now));
    assert!(matches!(a.gate(&call, &WIN, now), Verdict::Run(Some(_))));
}

#[test]
fn only_the_approved_call_writes_its_file() {
    let dir = std::env::temp_dir().join(format!("camcraft-7033-app-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let (one, two) = (dir.join("one.camproj"), dir.join("two.camproj"));
    let world = new_world();
    let mut history = History::default();
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let run = |a: &mut LiveApproval, history: &mut History, id: u64, path: &Path| {
        let wire = line(id, "save_project", &save(&path.display().to_string()));
        let approved = match a.gate(&wire, &WIN, now) {
            Verdict::Run(approved) => approved,
            Verdict::Answer(_) => return false,
        };
        let options = LiveOptions { gate: LiveGate { approved, auto_approve_non_critical: false }, ..LiveOptions::default() };
        answer_live_with(&world, history, None, &wire, &options);
        true
    };
    assert!(!run(&mut a, &mut history, 1, &one));
    assert!(!one.exists(), "nothing is written before the click");
    a.refuse(a.pending().map(ApprovalRequest::serial).unwrap_or_default(), now);
    assert!(!run(&mut a, &mut history, 2, &two), "a different path is a new request");
    assert!(click(&mut a, None, now));
    assert!(run(&mut a, &mut history, 3, &two), "the approved path runs");
    assert!(two.exists() && !one.exists(), "only the approved path was written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_grant_is_refused_when_the_resolved_target_changes_after_approval() {
    let dir_a = std::env::temp_dir().join(format!("camcraft-8343-a-{}", std::process::id()));
    let dir_b = std::env::temp_dir().join(format!("camcraft-8343-b-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
    std::fs::create_dir_all(&dir_a).expect("dir_a");
    std::fs::create_dir_all(&dir_b).expect("dir_b");
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save("out.camproj"));
    let win_a = Window { document: None, base: Some(&dir_a), can_ask: true };
    let win_b = Window { document: None, base: Some(&dir_b), can_ask: true };
    let pending = text(a.gate(&call, &win_a, now));
    assert!(pending.contains("approval pending"), "{pending}");
    assert!(click(&mut a, None, now));
    // Same raw path text, different resolved target: must refuse and consume grant.
    let refused = text(a.gate(&call, &win_b, now));
    assert!(refused.contains("resolved target path changed"), "{refused}");
    let again = text(a.gate(&call, &win_a, now));
    assert!(again.contains("approval pending"), "grant must have been consumed: {again}");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

#[path = "live_approval_paths_tests.rs"]
mod paths;
