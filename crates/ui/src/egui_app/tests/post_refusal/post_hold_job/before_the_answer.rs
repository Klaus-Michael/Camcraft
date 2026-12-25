//! #7054: what the window may do before the check has answered. No program
//! is on the disk before its own check has passed, also when Post is
//! pressed while the dialog still checks; an edit during the check makes
//! that check void, and the check runs again for the edited document.
//! Gate map: covers ui::post_job::hold, ui::post_job.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;

/// The dialog's check runs, and Post is pressed over an older file. The
/// file stands while the post's own check runs. Then a program that posts
/// replaces it, and a refused one leaves it as it was.
#[test]
fn a_press_of_post_during_the_check_writes_nothing_before_its_own_check_passed() {
    for posts in [true, false] {
        let mut h = shell_harness();
        if posts {
            make_the_seed_postable(&mut h);
        }
        background(&mut h, Duration::ZERO);
        let hold = gate(&mut h);
        open(&mut h);
        until_running(&mut h);
        assert_eq!(line(&h), "Verification: checking");
        let path = std::env::temp_dir().join(format!("camcraft-7054-early-{posts}-{}.nc", std::process::id()));
        std::fs::write(&path, "OLD").expect("the older file");
        let read = || std::fs::read_to_string(&path).expect("the file");
        let (post, rx) = mpsc::channel::<()>();
        let st = &mut h.state_mut().state;
        st.post_jobs.before = Some(Box::new(move || { let _ = rx.recv(); }));
        st.pending.push_back(CommandKind::PostProgramFile(path.clone()));
        st.drain_actions();
        drop(hold);
        h.run_steps(5);
        assert!(h.state().state.post_jobs.busy(), "the post checks: {}", *h.state().state.status);
        assert_eq!(read(), "OLD", "nothing is written while the check runs");
        drop(post);
        h.state_mut().state.settle();
        let (text, refused) = (read(), h.state().state.post_refusal.is_some());
        let _ = std::fs::remove_file(&path);
        assert_eq!(refused, !posts, "{}", *h.state().state.status);
        assert_eq!(text == "OLD", !posts, "only a program that passed replaces the file");
    }
}

/// The worker holds a document that posts; the edit makes one that does
/// not. The pass of the older document is never shown, and one new check
/// gives the answer of the edited document.
#[test]
fn an_edit_during_the_check_voids_it_and_the_check_runs_again() {
    let mut h = postable();
    let release = gate(&mut h);
    open(&mut h);
    until_running(&mut h);
    background(&mut h, LONG);
    depth(&mut h, 28.0);
    let hold = &h.state().state.post_jobs.hold;
    assert!(!hold.running() && hold.waiting() && hold.reading().is_none(), "the running check is void, a new one waits");
    drop(release);
    h.run_steps(5);
    assert_eq!((starts(&h), line(&h).as_str()), (1, "Verification: checking"));
    h.state_mut().state.post_jobs.hold.debounce = Duration::ZERO;
    settle_hold(&mut h);
    assert_eq!(starts(&h), 2, "the check ran again");
    assert!(line(&h) != "Verification: checking" && line(&h) != "Verification: passed", "{}", line(&h));
}
