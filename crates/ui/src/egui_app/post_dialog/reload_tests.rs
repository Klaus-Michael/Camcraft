//! #8489: the post file changes while the Post window is open. The program
//! has the values that the window shows, or it is not written.
//!
//! Provenance: our own tests over the dialog and a copy of a shipped post.

use std::path::PathBuf;

use camcraft_app::post::options::OptionValue;
use egui::Vec2;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::post_dialog::PostDialogState;
use super::post_dialog_keys_tests::frame;
use super::post_dialog_tests::postable_face;
use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, State};

const SHIPPED: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/posts/linuxcnc.cps"));
const KEY: &str = "writeToolLength";
const TITLE: &str = "Write G43 H after M6";

/// A Face, a copy of the LinuxCNC post in its own folder, and the open
/// window with the target `part.ngc` there.
struct Job {
    dir: PathBuf,
    h: Harness<'static, State>,
}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Job {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcraft-8489-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        let mut state = postable_face();
        std::fs::write(dir.join("shop.cps"), SHIPPED).expect("post");
        state.pending.push_back(CommandKind::SelectPostFile(dir.join("shop.cps")));
        state.pending.push_back(CommandKind::PostProgramDialog);
        state.drain_actions();
        let dlg = state.post_dialog.as_mut().expect("window");
        dlg.target_dir = dir.display().to_string();
        dlg.file_name = "part.ngc".into();
        let mut h = Harness::builder().with_size(Vec2::new(1100.0, 1100.0)).build_ui_state(frame, state);
        h.run();
        let job = Self { dir, h };
        assert_eq!(job.shown(KEY), Some(OptionValue::Bool(true)), "the default of the shipped post");
        job
    }

    fn dialog(&self) -> &PostDialogState {
        self.h.state().post_dialog.as_ref().expect("the window stays open")
    }

    fn shown(&self, key: &str) -> Option<OptionValue> {
        self.dialog().values.get(key).cloned()
    }

    fn write_post(&self, text: &str) {
        std::fs::write(self.dir.join("shop.cps"), text).expect("change the post");
    }

    /// Clicks a button of the window and waits for a post that runs on the job.
    fn click(&mut self, button: &str) {
        self.h.get_by_role_and_label(Role::Button, button).click();
        self.h.run_steps(3);
        for _ in 0..600 {
            if !self.h.state().status.starts_with("Post") || self.h.state().post_dialog.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            self.h.run_steps(1);
        }
    }

    fn program(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.join("part.ngc")).ok()
    }
}

/// The shipped post with the default of [`KEY`] off.
fn changed() -> String {
    let line = SHIPPED.lines().find(|l| l.trim_start().starts_with(KEY)).expect("the setting");
    let off = line.replace("default: true", "default: false");
    assert_ne!(line, off);
    SHIPPED.replace(line, &off)
}

/// The steps of the issue. A program without the tool length offset, from a
/// window that shows it, is the wrong program.
#[test]
fn a_changed_default_is_shown_before_it_is_written() {
    let mut job = Job::new("post");
    job.write_post(&changed());
    job.click("Post…");
    assert_eq!(job.program(), None, "nothing is written with a value that the window did not show");
    let said = job.dialog().error.clone().expect("the window says why");
    assert!(said.contains("changed") && said.contains(TITLE), "{said}");
    assert_eq!(job.shown(KEY), Some(OptionValue::Bool(false)), "the window shows the new default");

    job.click("Post…");
    let nc = job.program().unwrap_or_else(|| panic!("the second press posts: {}", job.h.state().status));
    assert!(!nc.contains("G43"), "the program has the value that the window shows now");
}

/// The control: a file that stays as it was posts at the first press.
#[test]
fn a_post_that_did_not_change_is_written_at_the_first_press() {
    let mut job = Job::new("same");
    job.click("Post…");
    let nc = job.program().unwrap_or_else(|| panic!("the press posts: {}", job.h.state().status));
    assert!(nc.contains("G43"), "the shown default is in the program");
}

/// Apply writes no choice from settings that are out of date, and a choice
/// of the user stays when the settings are loaded again.
#[test]
fn apply_waits_too_and_a_choice_of_the_user_stays() {
    let mut job = Job::new("apply");
    job.h.state_mut().post_dialog.as_mut().expect("window").values.insert("writeMachine".into(), OptionValue::Bool(true));
    let done = job.h.state().history.done_len();
    job.write_post(&changed());
    job.click("Apply");
    assert_eq!(job.h.state().history.done_len(), done, "nothing is applied yet");
    assert_eq!(job.shown(KEY), Some(OptionValue::Bool(false)));
    assert_eq!(job.shown("writeMachine"), Some(OptionValue::Bool(true)), "the choice of the user stays");
}

/// A post file that cannot be read any more keeps the settings on screen.
#[test]
fn a_post_that_cannot_be_read_any_more_is_said_and_nothing_is_written() {
    let mut job = Job::new("gone");
    std::fs::remove_file(job.dir.join("shop.cps")).expect("remove the post");
    job.click("Post…");
    assert_eq!(job.program(), None);
    assert!(job.dialog().error.as_deref().is_some_and(|e| e.contains("cannot be read")), "{:?}", job.dialog().error);
    assert_eq!(job.shown(KEY), Some(OptionValue::Bool(true)));
}
