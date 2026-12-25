//! #6571: the second action of the post library: two setups that hold
//! different posts, undo and redo of a post change, and the page at a narrow
//! window. "Used by" is read from the document, so each of them has to follow.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::post_process_window (rows, Used by).

use super::*;

fn used(h: &H, id: &str) -> Vec<String> {
    view(h).row(id).map(|(_, r)| r.used_by.clone()).unwrap_or_default()
}

/// Setup1 keeps the document post, Setup2 takes another: each row names only
/// its own setup. Undo takes Setup2 off the other post, redo puts it back;
/// the marks of the preferences file are no part of that history.
#[test]
fn two_setups_with_two_posts_name_each_their_own_and_undo_redo_follow() {
    let mut h = page_at(Vec2::new(1280.0, 720.0), false);
    let first = posting::post_name(&posting::post_of(&h.state().state.world)).expect("named").to_owned();
    let (second, _) = shipped(&h);
    h.state_mut().state.session_prefs.library.default_post = Some(first.clone());
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
    h.state_mut().state.pending.push_back(CommandKind::SelectPostNamed(second.to_owned()));
    h.run_steps(6);
    assert_eq!(used(&h, second), ["Setup2"], "the second post is Setup2's alone");
    assert!(!used(&h, &first).contains(&"Setup2".to_owned()), "the first post no longer names Setup2: {:?}", used(&h, &first));
    assert!(used(&h, &first).contains(&"Setup1".to_owned()));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(5);
    assert!(used(&h, second).is_empty(), "undo: {:?}", used(&h, second));
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run_steps(5);
    assert_eq!(used(&h, second), ["Setup2"], "redo");
    assert_eq!(h.state().state.session_prefs.library.default_post.as_deref(), Some(first.as_str()), "the default mark stays");
}

/// Narrow: at 1024 x 640 each action of the library page stays on the screen.
#[test]
fn the_post_library_keeps_its_actions_in_reach_at_1024_by_640() {
    let h = page_at(Vec2::new(1024.0, 640.0), false);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1024.0, 640.0));
    for (role, label) in [(Role::Button, "Refresh"), (Role::Button, "Load post (.cps)"), (Role::CheckBox, SHOW_ALL_LABEL)] {
        let r = h.get_by_role_and_label(role, label).rect();
        assert!(screen.contains_rect(r), "{label} at {r:?} leaves the screen");
    }
}
