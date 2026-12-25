//! Regression coverage for posting across window input and disk changes.
//! Gate map: covers ui::post_job and the shell’s post card.
//! Provenance: CamCraft’s own post-job review and harness.

use super::*;

#[test]
fn ready_result_does_not_beat_a_real_cancel_click() {
    let (mut h, dir) = (postable(), Folder::new("review-click"));
    let gate = held(&mut h, &dir);
    h.run_steps(3);
    h.get_by_label(CANCEL_POST).click();
    drop(gate);
    h.state().state.post_jobs.wait_checked();
    h.run_steps(2);
    assert_eq!(std::fs::read_to_string(dir.nc()).unwrap(), "OLD",
        "queued Cancel click lost to landing; status={}", h.state().state.status);
}

#[test]
fn accepted_quit_does_not_publish() {
    let (mut h, dir) = (postable(), Folder::new("review-quit"));
    drop(held(&mut h, &dir));
    let st = &mut h.state_mut().state;
    st.post_jobs.wait_checked();
    st.discard_confirmed = true;
    crate::actions::quit(st);
    st.drain_actions();
    assert!(st.request_quit, "the native close command was accepted");
    assert_eq!(std::fs::read_to_string(dir.nc()).unwrap(), "OLD",
        "post landed after Quit was accepted; status={}", st.status);
}

#[test]
fn an_external_post_file_removed_before_landing_invalidates_the_result() {
    let (mut h, dir) = (postable(), Folder::new("review-external"));
    let script = dir.0.join("external.cps");
    std::fs::write(&script, posting::builtin_post_text("Fanuc").unwrap()).unwrap();
    let st = &mut h.state_mut().state;
    let cmd = camcraft_app::commands::SelectPost::new(
        &st.world, camcraft_app::schema::PostRef::File(script.to_string_lossy().into_owned()),
    ).unwrap();
    st.history.execute(&st.world, cmd);
    drop(held(&mut h, &dir));
    let st = &mut h.state_mut().state;
    st.post_jobs.wait_checked();
    std::fs::remove_file(&script).unwrap();
    let sync = posting::post_mounts(&st.world, &dir.0.join("sync.nc")).unwrap_err();
    eprintln!("synchronous verdict after removal: {sync}");
    st.drain_actions();
    assert_eq!(std::fs::read_to_string(dir.nc()).unwrap(), "OLD",
        "posted with a removed script; status={}", st.status);
}

#[test]
fn a_fallback_post_waits_for_the_cancelled_worker() {
    let (mut h, dir) = (postable(), Folder::new("review-fallback"));
    let gate = held(&mut h, &dir);
    camcraft_app::session_files::add_post("review-fallback.cps", "// unused").unwrap();
    let second = dir.0.join("second.nc");
    press(&mut h, &second);
    let st = &mut h.state_mut().state;
    assert_eq!(st.status, WAITING);
    assert!(!second.exists(), "the window fallback waits for the worker");
    drop(gate);
    st.settle();
    assert!(second.exists(), "{}", st.status);
    assert_eq!(std::fs::read_to_string(dir.nc()).unwrap(), "OLD");
}

#[test]
fn stale_dialog_post_returns_the_dialog() {
    let (mut h, dir) = (postable(), Folder::new("review-stale-dialog"));
    let gate = hold(&mut h);
    let st = &mut h.state_mut().state;
    let mut dialog = PostDialogState::open(st);
    dialog.file_name = "bracket.nc".to_owned();
    st.post_dialog = Some(dialog);
    st.pending.push_back(CommandKind::ApplyPostDialog {
        edit: Default::default(), post_path: Some(dir.nc()), per_op_dir: None, program_prefix: None,
    });
    st.drain_actions();
    assert!(st.post_jobs.busy() && st.post_dialog.is_none());
    silent_change(st);
    drop(gate);
    st.settle();
    let refusal = st.post_refusal.as_ref().unwrap();
    assert_eq!(refusal.path, dir.nc());
    assert_eq!(refusal.reason, STALE);
    assert!(st.post_dialog.as_ref().is_some_and(|d| d.error.is_some() && d.file_name == "bracket.nc"),
        "stale refusal lost its original dialog, status={}", st.status);
}

#[test]
fn undo_redo_and_generation_landing_invalidate_the_post() {
    for generation in [false, true] {
        let (mut h, dir) = (postable(), Folder::new(&format!("review-history-{generation}")));
        let gate = held(&mut h, &dir);
        let st = &mut h.state_mut().state;
        if generation {
            let outcome = camcraft_app::commands::GenerateOperation::new(&st.world, "Contour1");
            assert!(outcome.is_ok(), "{outcome:?}", outcome = outcome.as_ref().err());
            let (send, receive) = mpsc::channel();
            st.gen_jobs.run_with("Contour1", receive);
            assert!(send.send(outcome).is_ok());
        } else {
            st.pending.push_back(CommandKind::Undo);
            st.pending.push_back(CommandKind::Redo);
        }
        st.drain_actions();
        drop(gate);
        st.settle();
        assert_stale(&h, &dir);
    }
}

#[test]
fn a_post_uses_the_valid_cache_while_a_generation_is_running() {
    let (mut h, dir) = (postable(), Folder::new("review-gen-busy"));
    let (send, receive) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", receive);
    drop(held(&mut h, &dir));
    let st = &mut h.state_mut().state;
    st.post_jobs.wait_checked();
    st.drain_actions();
    assert!(st.gen_jobs.busy());
    drop(send);
    assert!(std::fs::read_to_string(dir.nc()).unwrap().contains("M30"),
        "main permits posting a valid cache while a generation is outstanding: {}", st.status);
}

#[test]
fn worker_poison_returns_a_visible_refusal() {
    let (mut h, dir) = (postable(), Folder::new("review-poison"));
    let lock = Arc::new(std::sync::Mutex::new(()));
    let poison = Arc::clone(&lock);
    assert!(std::thread::spawn(move || {
        let _guard = poison.lock().unwrap();
        panic!("probe poison");
    }).join().is_err());
    std::fs::write(dir.nc(), "OLD").unwrap();
    h.state_mut().state.post_jobs.before = Some(Box::new(move || {
        let _guard = lock.lock().unwrap();
    }));
    press(&mut h, &dir.nc());
    let st = &mut h.state_mut().state;
    st.settle();
    assert_eq!(st.post_refusal.as_ref().map(|r| r.reason.as_str()), Some(posting::job::STOPPED));
    assert_old(&dir);
}

#[test]
fn an_open_project_cancels_even_a_completed_post() {
    let (mut h, dir) = (postable(), Folder::new("review-open"));
    drop(held(&mut h, &dir));
    let st = &mut h.state_mut().state;
    st.post_jobs.wait_checked();
    let other = Folder::new("review-other-doc");
    let path = other.0.join("other.camproj");
    let blank = camcraft_app::world::blank_document();
    std::fs::write(&path, camcraft_app::project::save_text(&blank).unwrap()).unwrap();
    st.discard_confirmed = true;
    st.pending.push_back(CommandKind::OpenProjectFile(path.clone()));
    st.drain_actions();
    assert_eq!(st.project_path.as_ref(), Some(&path), "{}", st.status);
    assert!(!st.post_jobs.busy());
    assert_old(&dir);
}

#[cfg(unix)]
#[test]
fn a_redirected_destination_is_not_overwritten() {
    let (mut h, dir) = (postable(), Folder::new("review-redirect"));
    let first = dir.0.join("approved.nc");
    let other = dir.0.join("different.nc");
    std::fs::write(&first, "APPROVED").unwrap();
    std::fs::write(&other, "DIFFERENT").unwrap();
    std::os::unix::fs::symlink(&first, dir.nc()).unwrap();
    let gate = hold(&mut h);
    press(&mut h, &dir.nc());
    let st = &mut h.state_mut().state;
    assert!(st.post_jobs.busy());
    drop(gate);
    st.post_jobs.wait_checked();
    std::fs::remove_file(dir.nc()).unwrap();
    std::os::unix::fs::symlink(&other, dir.nc()).unwrap();
    st.drain_actions();
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "APPROVED");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "DIFFERENT",
        "the destination was redirected between press and publish; status={}", st.status);
}

#[test]
fn confirming_unsaved_quit_retires_running_and_queued_posts() {
    for queued in [false, true] {
        let (mut h, dir) = (postable(), Folder::new(&format!("quit-confirm-{queued}")));
        let gate = held(&mut h, &dir);
        let second = dir.0.join("second.nc");
        if queued {
            press(&mut h, &second);
            assert_eq!(h.state().state.status, WAITING);
        }
        let st = &mut h.state_mut().state;
        assert!(st.history.is_dirty());
        crate::actions::quit(st);
        st.drain_actions();
        assert!(!st.request_quit && st.unsaved_prompt.is_some());
        assert!(st.post_jobs.busy());
        drop(gate);
        if queued {
            st.post_jobs.join_stopped();
        } else {
            st.post_jobs.wait_checked();
        }
        st.pending.push_back(CommandKind::ResolveUnsaved(crate::unsaved::UnsavedChoice::DontSave));
        st.drain_actions();
        assert!(st.request_quit && !st.post_jobs.busy());
        assert_old(&dir);
        assert!(!second.exists());
    }
}

#[test]
fn a_compact_post_card_shows_the_file_name() {
    let (mut h, dir) = (postable(), Folder::new("compact-card"));
    h.set_size(egui::vec2(1024.0, 640.0));
    let gate = hold(&mut h);
    press(&mut h, &dir.0.join("bracket.nc"));
    h.run_steps(4);
    fn shows_full_name(shape: &egui::Shape) -> bool {
        match shape {
            egui::Shape::Text(text) => text.galley.text() == "Posting bracket.nc" && !text.galley.elided,
            egui::Shape::Vec(shapes) => shapes.iter().any(shows_full_name),
            _ => false,
        }
    }
    assert!(h.output().shapes.iter().any(|item| shows_full_name(&item.shape)));
    assert!(h.query_all_by_role(egui::accesskit::Role::ProgressIndicator).next().is_some(), "and its meter");
    h.get_by_label(CANCEL_POST);
    h.state_mut().state.cancel_post();
    drop(gate);
}

#[test]
fn holding_the_cancel_button_keeps_a_ready_post_unwritten() {
    let (mut h, dir) = (postable(), Folder::new("held-cancel"));
    let gate = held(&mut h, &dir);
    h.run_steps(3);
    let at = h.get_by_label(CANCEL_POST).rect().center();
    let pointer = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(at));
    h.event(pointer(true));
    h.run_steps(1);
    assert_eq!(h.state().state.status, CANCELLED);
    drop(gate);
    h.state_mut().state.post_jobs.join_stopped();
    h.run_steps(4);
    assert_old(&dir);
    h.event(pointer(false));
    h.run_steps(2);
    assert_eq!(h.state().state.status, CANCELLED);
    assert_old(&dir);
}

fn checked_post_without_redraw(tag: &str) -> (Shell, Folder) {
    let (mut h, dir) = (postable(), Folder::new(tag));
    drop(held(&mut h, &dir));
    h.state().state.post_jobs.wait_checked();
    (h, dir)
}

#[test]
fn a_hidden_window_lands_a_checked_post_without_a_redraw() {
    let (mut h, dir) = checked_post_without_redraw("hidden");
    let mut timer = std::mem::take(&mut h.state_mut().state).post_timer_test_shell(true);
    let (next, busy) = timer(std::time::Instant::now(), false);
    assert!(busy);
    let (next, busy) = timer(next.unwrap(), false);
    assert!(busy);
    assert_old(&dir);
    timer(next.unwrap(), false);
    assert!(std::fs::read_to_string(dir.nc()).unwrap().contains("M30"));
}

#[test]
fn the_native_timer_disarms_after_landing_without_an_occlusion_event() {
    let (mut h, _dir) = checked_post_without_redraw("timer-stops");
    let mut timer = std::mem::take(&mut h.state_mut().state).post_timer_test_shell(false);
    let (next, _) = timer(std::time::Instant::now(), false);
    let (next, _) = timer(next.unwrap(), false);
    let settled = next.unwrap();
    assert_eq!(timer(settled, false), (None, false));
    assert_eq!(timer(settled + std::time::Duration::from_secs(1), false), (None, false));
}

#[test]
fn the_native_timer_runs_queued_quit_before_landing() {
    let (mut h, dir) = checked_post_without_redraw("timer-quit");
    let state = &mut h.state_mut().state;
    let mut timer = std::mem::take(state).post_timer_test_shell(true);
    let (next, _) = timer(std::time::Instant::now(), false);
    let (next, busy) = timer(next.unwrap(), false);
    assert!(busy);
    let (next, busy) = timer(next.unwrap(), true);
    assert_eq!((next, busy), (None, false));
    assert_old(&dir);
}

#[test]
fn a_cancel_press_wins_in_the_native_timer() {
    let (mut h, dir) = (postable(), Folder::new("timer-cancel-press"));
    let gate = held(&mut h, &dir);
    h.run_steps(3);
    let at = h.get_by_label(CANCEL_POST).rect().center();
    let ctx = h.ctx.clone();
    drop(gate);
    let state = &mut h.state_mut().state;
    state.post_jobs.wait_checked();

    let press = |pos| egui::Event::PointerButton {
        pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE,
    };
    let mut away = vec![press(egui::pos2(1.0, 1.0))];
    state.advance_post_without_draw_test(&ctx, &mut away);
    assert_eq!(away.len(), 1);
    assert!(state.post_jobs.busy());
    let mut on = vec![press(at)];
    state.advance_post_without_draw_test(&ctx, &mut on);
    assert!(on.is_empty() && !state.post_jobs.busy());
    assert_eq!(state.status, CANCELLED);
    assert_old(&dir);
}

#[test]
fn a_focused_cancel_button_takes_space_and_enter_in_the_native_timer() {
    for key in [egui::Key::Space, egui::Key::Enter] {
        let (mut h, dir) = (postable(), Folder::new(&format!("timer-cancel-{key:?}")));
        let gate = held(&mut h, &dir);
        h.run_steps(3);
        h.get_by_label(CANCEL_POST).focus();
        h.step();
        let ctx = h.ctx.clone();
        drop(gate);
        let state = &mut h.state_mut().state;
        state.post_jobs.wait_checked();
        state.advance_post_without_draw_test(&ctx, &mut Vec::new());
        assert!(state.post_jobs.busy());
        let mut events = vec![egui::Event::Key {
            key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE,
        }];
        state.advance_post_without_draw_test(&ctx, &mut events);
        assert!(events.is_empty() && !state.post_jobs.busy());
        assert_eq!(state.status, CANCELLED);
        assert_old(&dir);
    }
}

#[test]
fn a_pending_post_arms_the_native_timer_without_a_redraw() {
    let (mut h, dir) = (postable(), Folder::new("timer-pending"));
    let gate = hold(&mut h);
    let state = &mut h.state_mut().state;
    state.pending.push_back(CommandKind::PostProgramFile(dir.nc()));
    let mut timer = std::mem::take(state).post_timer_test_shell(true);
    let (deadline, busy) = timer(std::time::Instant::now(), false);
    assert!(!busy);
    assert!(timer(deadline.unwrap(), false).1);
    drop(gate);
}

#[test]
fn a_tool_view_follows_a_rename_drained_by_the_native_timer() {
    let (mut h, dir) = checked_post_without_redraw("timer-tool-rename");
    let ctx = h.ctx.clone();
    let state = &mut h.state_mut().state;
    let from = state.tool_names().into_iter().next().unwrap();
    let to = format!("{from} renamed");
    state.ui_target = crate::state::UiTarget::Tool(from.clone());
    state.pending.push_back(CommandKind::RenameTool { from, to: to.clone() });
    state.advance_post_without_draw_test(&ctx, &mut Vec::new());
    assert!(matches!(&state.ui_target, crate::state::UiTarget::Tool(name) if *name == to));
    assert_old(&dir);
}
