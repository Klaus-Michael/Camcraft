//! Tests of a later Post after cancellation, refusal, or a disk change.
//! Gate map: covers ui::post_job and the native post timer.
//! Provenance: CamCraft's shell harness and posting rules.

use super::*;
use std::fs;

#[test]
fn a_post_after_cancel_waits_and_writes_its_own_program() {
    let (mut h, dir) = (postable(), Folder::new("cancel-retry"));
    let gate = held(&mut h, &dir);
    h.run_steps(2);
    h.get_by_label(CANCEL_POST).click();
    h.run_steps(2);
    assert_eq!(h.state().state.status, CANCELLED);
    assert_old(&dir);

    let retry = dir.0.join("retry.nc");
    press(&mut h, &retry);
    assert_eq!(h.state().state.status, WAITING);
    assert!(!retry.exists());
    drop(gate);
    let st = &mut h.state_mut().state;
    st.settle();
    assert_eq!(fs::read_to_string(dir.nc()).unwrap(), "OLD");
    let program = fs::read_to_string(&retry).unwrap_or_else(|err| panic!("{}: {err}", st.status));
    assert!(program.contains("M30"));
    assert!(st.post_refusal.is_none());
    assert!(st.post_view.as_ref().is_some_and(|view| view.path == retry && view.program == program));
    assert!(st.post_jobs.ended().is_some_and(|(end, _)| end == PostEnd::Written));
}

#[test]
fn correcting_a_refused_post_reuses_the_dialog_and_clears_the_refusal() {
    let (mut h, dir) = (shell_harness(), Folder::new("refusal-retry"));
    fs::write(dir.nc(), "OLD").unwrap();
    let apply = || CommandKind::ApplyPostDialog {
        edit: Default::default(),
        post_path: Some(dir.nc()),
        per_op_dir: None,
        program_prefix: None,
    };
    let st = &mut h.state_mut().state;
    st.post_jobs.background = true;
    let mut dialog = PostDialogState::open(st);
    dialog.file_name = "part.nc".to_owned();
    st.post_dialog = Some(dialog);
    st.pending.push_back(apply());
    st.settle();
    assert_old(&dir);
    let refused_version = st.post_refusal.as_ref().unwrap().doc_version;
    assert!(st.post_dialog.as_ref().is_some_and(|dialog| dialog.error.is_some() && dialog.file_name == "part.nc"));

    make_the_seed_postable(&mut h);
    let st = &mut h.state_mut().state;
    assert!(st.doc_version > refused_version);
    assert_eq!(st.post_refusal.as_ref().map(|refusal| refusal.doc_version), Some(refused_version));
    st.pending.push_back(apply());
    st.settle();
    assert!(fs::read_to_string(dir.nc()).unwrap().contains("M30"), "{}", st.status);
    assert!(st.post_refusal.is_none() && st.post_dialog.is_none());
    assert_eq!(st.post_last_name.as_deref(), Some("part.nc"));
}

#[test]
fn an_external_post_edit_refuses_the_previous_result_and_can_be_retried() {
    let (mut h, dir) = (postable(), Folder::new("external-edit-retry"));
    let script = dir.0.join("external.cps");
    let original = posting::builtin_post_text("Fanuc").unwrap();
    fs::write(&script, original).unwrap();
    let st = &mut h.state_mut().state;
    let selected = camcraft_app::schema::PostRef::File(script.to_string_lossy().into_owned());
    let select = camcraft_app::commands::SelectPost::new(&st.world, selected).unwrap();
    st.history.execute(&st.world, select);
    let gate = held(&mut h, &dir);
    fs::write(&script, format!("// edited while checking\n{original}")).unwrap();
    drop(gate);
    let st = &mut h.state_mut().state;
    st.settle();
    let refusal = st.post_refusal.as_ref().unwrap();
    assert!(refusal.reason.contains("external.cps changed while"), "{}", refusal.reason);
    assert_eq!(fs::read_to_string(dir.nc()).unwrap(), "OLD");

    press(&mut h, &dir.nc());
    let st = &mut h.state_mut().state;
    st.settle();
    assert!(fs::read_to_string(dir.nc()).unwrap().contains("M30"), "{}", st.status);
    assert!(st.post_refusal.is_none());
}

#[cfg(unix)]
#[test]
fn replacing_the_output_folder_refuses_the_previous_result_and_can_be_retried() {
    let (mut h, dir) = (postable(), Folder::new("folder-replaced"));
    let folder = dir.0.join("selected");
    let previous = dir.0.join("previous");
    fs::create_dir(&folder).unwrap();
    let file = folder.join("part.nc");
    fs::write(&file, "OLD").unwrap();
    let gate = hold(&mut h);
    press(&mut h, &file);
    assert!(h.state().state.post_jobs.busy());
    fs::rename(&folder, &previous).unwrap();
    fs::create_dir(&folder).unwrap();
    fs::write(&file, "OTHER").unwrap();
    drop(gate);
    let st = &mut h.state_mut().state;
    st.settle();
    let refusal = st.post_refusal.as_ref().unwrap();
    assert!(refusal.reason.contains("selected changed while"), "{}", refusal.reason);
    assert_eq!(fs::read_to_string(&file).unwrap(), "OTHER");
    assert_eq!(fs::read_to_string(previous.join("part.nc")).unwrap(), "OLD");

    press(&mut h, &file);
    let st = &mut h.state_mut().state;
    st.settle();
    assert!(fs::read_to_string(&file).unwrap().contains("M30"), "{}", st.status);
    assert_eq!(fs::read_to_string(previous.join("part.nc")).unwrap(), "OLD");
    assert!(st.post_refusal.is_none());
}

#[test]
fn a_planner_choice_posts_in_the_window_and_says_why() {
    let (mut h, dir) = (postable(), Folder::new("planner-choice"));
    let st = &mut h.state_mut().state;
    assert!(Staged::of(&st.world).is_ok());
    crate::egui_app::settings_planner::set_debug_v2_paths(st, true);
    crate::egui_app::settings_planner::set_debug_v2_paths(st, false);

    press(&mut h, &dir.nc());
    let st = &h.state().state;
    assert!(!st.post_jobs.busy());
    assert!(st.status.contains("the post ran in the window: the copy cannot hold the session value of PlannerChoice"), "{}", st.status);
    let program = fs::read_to_string(dir.nc()).unwrap_or_else(|err| panic!("{}: {err}", st.status));
    assert!(program.contains("M30"));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_pending_post_uses_the_planner_preference_without_a_redraw() {
    use camcraft_app::operation::planner_choice::planner_choice;

    for reopen in [false, true] {
        let (mut h, dir) = (postable(), Folder::new(&format!("pending-planner-{reopen}")));
        let ctx = h.ctx.clone();
        let st = &mut h.state_mut().state;
        assert!(Staged::of(&st.world).is_ok());
        st.debug_v2_paths = true;
        let project = dir.0.join("saved.camproj");
        if reopen {
            fs::write(&project, camcraft_app::project::save_text(&st.world).unwrap()).unwrap();
            st.discard_confirmed = true;
            st.pending.push_back(CommandKind::OpenProjectFile(project.clone()));
        }
        st.pending.push_back(CommandKind::PostProgramFile(dir.nc()));
        st.advance_post_without_draw_test(&ctx, &mut Vec::new());

        assert_eq!(st.project_path.as_ref(), reopen.then_some(&project), "reopen {reopen}: {}", st.status);
        assert!(planner_choice(&st.world), "reopen {reopen}: {}", st.status);
        assert!(!st.post_jobs.busy(), "reopen {reopen}: {}", st.status);
        let written = dir.nc().exists();
        match posting::post_mounts(&st.world, &dir.nc()) {
            Ok(_) => {
                assert!(written, "reopen {reopen}: {}", st.status);
                assert!(st.status.contains("the post ran in the window: the copy cannot hold the session value of PlannerChoice"), "reopen {reopen}: {}", st.status);
            }
            Err(reason) => {
                assert!(!written, "reopen {reopen}: {}", st.status);
                assert_eq!(st.post_refusal.as_ref().map(|refusal| refusal.reason.as_str()), Some(reason.as_str()),
                    "reopen {reopen}: {}", st.status);
            }
        }
    }
}

#[test]
fn changing_the_planner_refuses_a_waiting_window_post() {
    let (mut h, dir) = (postable(), Folder::new("waiting-planner-change"));
    let gate = held(&mut h, &dir);
    camcraft_app::operation::planner_choice::set_planner_choice(&h.state().state.world, false);
    let second = dir.0.join("second.nc");
    press(&mut h, &second);
    assert_eq!(h.state().state.status, WAITING);

    crate::egui_app::settings_planner::set_debug_v2_paths(&mut h.state_mut().state, true);
    drop(gate);
    h.state_mut().state.settle();
    assert_stale(&h, &dir);
    assert!(!second.exists());
    assert_eq!(h.state().state.post_refusal.as_ref().map(|refusal| &refusal.path), Some(&second));
}
