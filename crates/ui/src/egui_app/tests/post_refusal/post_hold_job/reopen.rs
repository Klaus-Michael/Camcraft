//! #7054 S4: a dialog that opens holds the program again. Nothing that the
//! window compares sees the text of the user's own post file, so an answer
//! from before the opening may be about another script.
//! Gate map: covers ui::post_job::hold, ui::state_per_op.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;
use camcraft_app::posting;

/// The user's post file changes on the disk between two dialogs, from a
/// good script to a broken one and back: the line is about the file as it
/// is, on the job and in the window.
#[test]
fn a_reopened_dialog_reads_the_post_file_again() {
    let good = posting::builtin_post_text("Fanuc").expect("the shipped post");
    let bad = format!("{good}\nfunction onSection() {{ throw new Error(\"broken\"); }}\n");
    for background in [true, false] {
        for order in [[true, false], [false, true]] {
            let mut h = postable();
            h.state_mut().state.post_jobs.background = background;
            let file = std::env::temp_dir().join(format!("camcraft-7054-reopen-{}.cps", std::process::id()));
            std::fs::write(&file, good).expect("script");
            let post = camcraft_app::schema::PostRef::File(file.to_string_lossy().into_owned());
            posting::post_set(&h.state_mut().state.world, &post);
            for ok in order {
                std::fs::write(&file, if ok { good } else { bad.as_str() }).expect("script");
                open(&mut h);
                settle_hold(&mut h);
                let passed = line(&h) == "Verification: passed";
                assert_eq!(passed, ok, "background {background}, {order:?}, the file is good: {ok}: {}", line(&h));
                assert_eq!(hold_rows(&h), usize::from(!ok), "the card agrees");
                h.state_mut().state.post_dialog = None;
                h.run_steps(2);
            }
            let _ = std::fs::remove_file(&file);
        }
    }
}

/// A hold that still runs for the closed dialog read the older file: its
/// answer is not the one of the new dialog.
#[test]
fn a_reopened_dialog_drops_the_hold_of_the_closed_one() {
    let mut h = postable();
    let release = gate(&mut h);
    open(&mut h);
    until_running(&mut h);
    h.state_mut().state.post_dialog = None;
    h.run_steps(2);
    background(&mut h, LONG);
    open(&mut h);
    assert!(!h.state().state.post_jobs.hold.running(), "the older hold is dropped");
    drop(release);
    assert_eq!(line(&h), "Verification: checking");
    h.state_mut().state.post_jobs.hold.debounce = Duration::ZERO;
    settle_hold(&mut h);
    assert_eq!((starts(&h), line(&h).as_str()), (2, "Verification: passed"));
}

/// #8720: a post that is refused brings its dialog back. The post file can have changed on
/// the disk since the last reading, and no key sees it: the old "Verification: passed" must not
/// stay on the dialog that comes back.
#[test]
fn a_refused_post_brings_the_dialog_back_without_the_last_reading() {
    let good = posting::builtin_post_text("Fanuc").expect("the shipped post");
    let bad = format!("{good}\nfunction onSection() {{ throw new Error(\"broken\"); }}\n");
    let mut h = postable();
    let file = std::env::temp_dir().join(format!("camcraft-8720-{}.cps", std::process::id()));
    let out = std::env::temp_dir().join(format!("camcraft-8720-{}.nc", std::process::id()));
    std::fs::write(&file, good).expect("script");
    posting::post_set(&h.state_mut().state.world, &camcraft_app::schema::PostRef::File(file.to_string_lossy().into_owned()));
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!(line(&h), "Verification: passed");
    std::fs::write(&file, bad).expect("script");
    background(&mut h, LONG);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::PostProgramFile(out.clone()));
    st.drain_actions();
    st.hold_post_dialog();
    st.settle();
    assert!(st.post_dialog.is_some(), "the refused post brought the dialog back: {}", *st.status);
    assert!(st.post_jobs.hold.reading().is_none(), "and the reading of the older file is gone");
    h.run_steps(3);
    assert_ne!(line(&h), "Verification: passed", "the dialog does not read the older file");
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&out);
}

/// #8720: a reading counts only while its key AND its stamp are the document's. A change that only
/// the stamp sees (a tool added through the history: the Checks key reads the operations, the
/// machines and the edit revision, none of which it moves) and one that only the key sees (the
/// machine of the document, written past the history) each drop it.
#[test]
fn a_reading_needs_both_the_key_and_the_stamp() {
    use camcraft_app::commands::AddTool;
    let mut h = postable();
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!(line(&h), "Verification: passed");
    background(&mut h, LONG);
    let tool = camcraft_app::tools::catalog().into_iter().next().map(|(_, t)| t).expect("catalog tool");
    {
        let st = &mut h.state_mut().state;
        let (key, stamp) = (crate::egui_app::issues_card::checks_cache::Key::of(st), st.post_stamp());
        st.history.execute(&st.world, AddTool::new(&st.world, "Stamp-8720", tool).expect("tool"));
        assert_eq!(crate::egui_app::issues_card::checks_cache::Key::of(st), key, "the key did not move");
        assert_ne!(st.post_stamp(), stamp, "the stamp did");
    }
    h.run_steps(3);
    assert_eq!(line(&h), "Verification: checking", "the stamp moved alone: the reading is dropped");
    background(&mut h, Duration::ZERO);
    settle_hold(&mut h);
    assert_eq!(line(&h), "Verification: passed");
    background(&mut h, LONG);
    let (stamp, key) = (h.state().state.post_stamp(), crate::egui_app::issues_card::checks_cache::Key::of(&h.state().state));
    let world = &h.state().state.world;
    let mut machine = camcraft_app::setup_mount::document_machine(world);
    machine.0.push_str("-8720");
    let (path, machine) = machine;
    world.set(camcraft_app::schema::MachineDef { path, machine });
    assert_eq!(h.state().state.post_stamp(), stamp, "the stamp did not move");
    assert_ne!(crate::egui_app::issues_card::checks_cache::Key::of(&h.state().state), key, "the key did");
    h.run_steps(3);
    assert_eq!(line(&h), "Verification: checking", "the key moved alone: the reading is dropped");
}
