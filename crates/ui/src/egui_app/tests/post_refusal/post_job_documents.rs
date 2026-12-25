//! Multi-document post and Quit ownership regressions (#7030).
//! Gate map: covers ui::post_job and ui::state::documents_ui.
//! Provenance: CamCraft's own shell tests and post-job lifecycle.

use super::*;

fn dirty(st: &mut State) {
    let command = camcraft_app::commands::SetUnits::new(&st.world, camcraft_app::units::Unit::Inches).unwrap();
    st.history.execute(&st.world, command);
}

#[test]
fn multi_document_quit_keeps_the_post_active_until_it_finishes() {
    let (mut h, dir) = (postable(), Folder::new("multi-document-quit"));
    let first = h.state().state.document_id();
    let st = &mut h.state_mut().state;
    st.new_document();
    let second = st.document_id();
    dirty(st);
    assert!(st.activate_document(first));
    st.history.mark_clean();
    let gate = held(&mut h, &dir);
    let st = &mut h.state_mut().state;
    assert!(!st.activate_document(second));
    assert_eq!(st.document_id(), first);
    st.request_quit_documents();
    assert!(st.unsaved_prompt.is_none());
    assert!(st.status.contains("quit waits"), "{}", st.status);
    assert_eq!(st.document_id(), first);
    assert!(st.post_jobs.busy());
    let (tx, inbox) = camcraft_app::mcp::Inbox::channel();
    st.mcp = Some(inbox);
    let mut replies = Vec::new();
    for (id, name, args) in [
        (1, "activate_document", serde_json::json!({ "id": second.value() })),
        (2, "close_document", serde_json::json!({ "id": second.value() })),
        (3, "list_documents", serde_json::json!({})),
    ] {
        let line = serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": name, "arguments": args } }).to_string();
        let (request, reply) = camcraft_app::mcp::Request::pair(line);
        tx.send(request).unwrap();
        replies.push(reply);
    }
    crate::mcp_host::pump(st);
    for (index, reply) in replies.iter().enumerate() {
        let value: serde_json::Value = serde_json::from_str(&reply.try_recv().unwrap().unwrap()).unwrap();
        assert_eq!(value["result"]["isError"], serde_json::json!(index < 2), "{value}");
    }
    drop(gate);
    st.settle();
    assert_eq!(st.document_id(), second);
    assert!(matches!(st.unsaved_prompt, Some(CommandKind::Quit)));
    assert!(!st.request_quit);
    assert!(!st.post_jobs.busy());
    assert_ne!(std::fs::read_to_string(dir.nc()).unwrap(), "OLD");
    st.run(CommandKind::ResolveUnsaved(crate::unsaved::UnsavedChoice::DontSave));
    assert!(st.request_quit);
}

#[test]
fn cancel_quit_keeps_the_post_active_and_new_cancels_it() {
    let (mut h, dir) = (postable(), Folder::new("multi-document-quit-cancel"));
    let gate = held(&mut h, &dir);
    let st = &mut h.state_mut().state;
    let id = st.document_id();
    st.request_quit_documents();
    assert!(st.unsaved_prompt.is_some());
    assert!(st.post_jobs.busy());
    st.run(CommandKind::ResolveUnsaved(crate::unsaved::UnsavedChoice::Cancel));
    assert!(!st.request_quit);
    assert!(st.post_jobs.busy());
    st.new_document();
    assert_ne!(st.document_id(), id);
    assert_eq!(st.document_count(), 2);
    assert!(!st.post_jobs.busy());
    drop(gate);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while st.active_document_post_target().is_some() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(st.active_document_post_target().is_none());
    assert_old(&dir);
}

#[test]
fn quit_waits_for_the_active_post_and_cancel_can_reach_it() {
    let (mut h, dir) = (postable(), Folder::new("multi-document-quit-wait"));
    let first = h.state().state.document_id();
    let st = &mut h.state_mut().state;
    st.new_document();
    dirty(st);
    assert!(st.activate_document(first));
    st.history.mark_clean();
    let gate = held(&mut h, &dir);
    let st = &mut h.state_mut().state;
    st.request_quit_documents();
    assert_eq!(st.document_id(), first);
    st.cancel_post();
    assert!(st.unsaved_prompt.is_some());
    assert_ne!(st.document_id(), first);
    st.run(CommandKind::ResolveUnsaved(crate::unsaved::UnsavedChoice::Cancel));
    assert!(!st.request_quit);
    assert!(st.activate_document(first));
    drop(gate);
    st.post_jobs.join_stopped();
    assert_old(&dir);
}

#[test]
fn opening_an_already_open_tab_cancels_the_active_post_and_switches() {
    let (mut h, dir) = (postable(), Folder::new("multi-document-open-duplicate"));
    let first = h.state().state.document_id();
    let st = &mut h.state_mut().state;
    st.new_document();
    let second = st.document_id();
    let path = dir.0.join("already.camproj");
    st.project_path = Some(path.clone());
    assert!(st.activate_document(first));
    let gate = held(&mut h, &dir);
    let st = &mut h.state_mut().state;
    assert!(!st.open_project_path(path));
    assert_eq!(st.document_id(), second);
    assert!(!st.post_jobs.busy());
    assert!(st.status.contains("already open") && st.status.contains("(post cancelled)"), "{}", st.status);
    drop(gate);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while st.active_document_post_target().is_some() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(st.active_document_post_target().is_none());
    assert_old(&dir);
}

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7184_SHOTS_OUT"]
fn render_multi_document_post_before_and_after_new() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_7184_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&out).expect("evidence folder");
    let (mut h, dir) = (postable(), Folder::new("multi-document-evidence"));
    h.set_size(egui::vec2(1024.0, 640.0));
    let gate = held(&mut h, &dir);
    h.run_steps(4);
    let before = h.render().expect("render before");
    image::imageops::crop_imm(&before, 260, 440, 460, 140).to_image().save(out.join("before.png")).expect("save before");
    h.state_mut().state.new_document();
    h.run_steps(4);
    let after = h.render().expect("render after");
    image::imageops::crop_imm(&after, 260, 440, 460, 140).to_image().save(out.join("after.png")).expect("save after");
    drop(gate);
}
