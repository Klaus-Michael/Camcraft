//! #2384: the Home button and the recent projects start page. The button
//! is in the top band, left of Donate; a click shows the page in place of
//! the dock. The page lists the recent projects newest first, a gone file
//! marked "Missing" (a click is refused by name in the status strip, the
//! kit's row has no disabled state); a click on a project opens it through Open's own
//! command (which parks dirty work), and the page closes when the document
//! changes. A refused Open keeps the page. The page
//! shows at a start with no file named.
//! Provenance: our own tests over our own shell; no HSMWorks material.
//!
//! Gate map (M4.4): covers ui::egui_app::home, ui::egui_app::donate, ui::egui_app::shell.

use std::path::PathBuf;

use egui::accesskit::Role;

use camcraft_app::recent::RecentKind;

use super::super::home::{self, BACK, HOME, MISSING, NEW, NO_RECENT, TITLE};
use super::*;

/// A fresh folder for one test, canonical (macOS temp is a symlink).
fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-home-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    std::fs::canonicalize(&d).expect("canonical folder")
}

/// A saved copy of the seeded document at `path`, from another State.
fn saved_project(path: &std::path::Path) {
    let mut other = State::new();
    world::seed(&mut other);
    other.save_project_path(path.to_path_buf());
    assert!(path.is_file(), "fixture project saved: {}", other.status);
}

/// The shell with `a.camproj`, then `gone.camproj` (no file) on the list.
fn with_recent(tag: &str) -> (Harness<'static, ShellUi>, PathBuf) {
    let d = temp_dir(tag);
    let a = d.join("a.camproj");
    saved_project(&a);
    let mut h = shell_harness();
    {
        let st = &mut h.state_mut().state;
        st.recent.add(RecentKind::Project, &a);
        st.recent.add(RecentKind::Project, &d.join("gone.camproj"));
    }
    h.run();
    (h, a)
}

fn press_home(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(Role::Button, HOME).click();
    h.run_steps(2);
}

fn page_up(h: &Harness<'static, ShellUi>) -> bool {
    h.query_by_label(TITLE).is_some()
}

#[test]
fn the_home_button_is_in_the_top_band_left_of_donate() {
    let mut h = shell_harness();
    h.run();
    let home = h.get_by_role_and_label(Role::Button, HOME).rect();
    let donate = h.get_by_role_and_label(Role::Button, "Donate").rect();
    assert!(home.right() <= donate.left(), "Home {home:?} is left of Donate {donate:?}");
    assert!((home.center().y - donate.center().y).abs() < 1.0, "one band: {home:?} {donate:?}");
    let ver = crate::build_info::toolbar_version();
    let painted = super::structural::painted(&h);
    let at = painted.iter().find(|(t, _)| t.starts_with(&ver)).map(|(_, p)| *p);
    let at = at.unwrap_or_else(|| panic!("the top bar paints the version {ver:?}"));
    assert!(at.x > h.ctx.content_rect().center().x, "the version stays at the right of the top bar: {at:?}");
    assert!(!page_up(&h), "a fresh shell shows the document, not the page");
}

#[test]
fn home_shows_the_recent_projects_in_place_of_the_dock_and_back_returns() {
    let (mut h, _) = with_recent("show");
    assert!(h.query_by_role_and_label(Role::Pane, "Properties").is_some(), "the dock is up");
    press_home(&mut h);
    assert!(page_up(&h), "the page is up");
    assert!(h.query_by_role_and_label(Role::Pane, "Properties").is_none(), "the page stands in for the dock");
    let rows: Vec<String> = ["gone.camproj", "a.camproj"]
        .iter()
        .filter(|l| h.query_by_label(l).is_some())
        .map(|l| (*l).to_owned())
        .collect();
    assert_eq!(rows, ["gone.camproj", "a.camproj"], "both entries, newest first");
    // The kit's row has no disabled state (a gap, #5961): the gone file
    // says "Missing" and a click goes to Open, which refuses by name.
    assert!(super::structural::painted(&h).iter().any(|(t, _)| t == MISSING), "the gone file is marked");
    let a = h.get_by_label("a.camproj");
    assert!(h.get_by_label("gone.camproj").rect().top() < a.rect().top(), "newest first");
    h.get_by_label_contains(BACK).click();
    h.run_steps(2);
    assert!(!page_up(&h), "Back closes the page");
    assert!(h.query_by_role_and_label(Role::Pane, "Properties").is_some(), "the dock is back");
    press_home(&mut h);
    press_home(&mut h);
    assert!(page_up(&h), "a second press on Home keeps the Start page open");
    h.get_by_label_contains(BACK).click();
    h.run_steps(2);
    assert!(!page_up(&h), "Back still closes the Start page");
}

#[test]
fn a_project_click_opens_it_through_open_and_closes_the_page() {
    let (mut h, a) = with_recent("open");
    // New parks the seed and starts a clean tab.
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(2);
    assert!(!h.state().state.history.is_dirty(), "a clean new document");
    press_home(&mut h);
    h.get_by_label("a.camproj").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(st.project_path.as_deref(), Some(a.as_path()), "status: {}", st.status);
    assert!(model::find_by_name(&st.world, "Block").is_some(), "the saved document came back");
    assert!(!page_up(&h), "the changed document closes the page");
}

#[test]
fn opening_a_recent_project_preserves_the_current_document_in_another_tab() {
    let (mut h, a) = with_recent("cancel");
    assert!(h.state().state.history.is_dirty(), "the seed is unsaved work");
    let old = h.state().state.document_id();
    let count = h.state().state.document_count();
    press_home(&mut h);
    h.get_by_label("a.camproj").click();
    h.run_steps(3);
    assert!(h.state().state.unsaved_prompt.is_none(), "Open keeps the old dirty tab instead of asking");
    assert_eq!(h.state().state.document_count(), count + 1);
    assert_eq!(
        h.state().state.project_path.as_deref(),
        Some(a.as_path()),
        "the recent project opens in a new tab"
    );
    assert!(!page_up(&h), "the opened document leaves the Start page");
    assert!(
        h.state()
            .state
            .document_summaries()
            .iter()
            .any(|document| document.id == old && document.dirty),
        "the prior dirty document remains parked"
    );
}

#[test]
fn an_empty_list_says_so_and_new_project_closes_the_page() {
    let mut h = shell_harness();
    h.state_mut().state.recent = Default::default();
    h.run();
    press_home(&mut h);
    assert!(super::structural::painted(&h).iter().any(|(t, _)| t == NO_RECENT), "an empty list says so");
    h.get_by_role_and_label(Role::Button, NEW).click();
    h.run_steps(3);
    assert!(!page_up(&h), "New project changes the document, so the page closes");
}

#[test]
fn the_page_shows_at_a_start_with_no_file_only() {
    let mut st = State::new();
    home::at_start(&mut st, &["part.stl".to_owned()]);
    assert_eq!(st.home_page, None, "a named file opens over no page");
    home::at_start(&mut st, &[]);
    assert!(home::is_open(&mut st), "no file: the page is up");
    let mut h = shell_harness();
    home::at_start(&mut h.state_mut().state, &[]);
    h.run_steps(4);
    assert!(page_up(&h), "still frames keep the start page up");
}

/// The list keeps canonical paths; on Windows they carry the verbatim
/// prefix, which the page does not show.
#[test]
fn the_page_shows_a_stored_path_without_the_verbatim_prefix() {
    use std::path::Path;
    assert_eq!(home::shown_path(Path::new(r"\\?\C:\jobs\a.camproj")), r"C:\jobs\a.camproj");
    assert_eq!(home::shown_path(Path::new(r"\\?\UNC\shop\jobs\a.camproj")), r"\\shop\jobs\a.camproj");
    assert_eq!(home::shown_path(Path::new("/home/me/a.camproj")), "/home/me/a.camproj");
}


/// #5961: a click on a gone file goes to Open, which refuses it by name in
/// the status strip; nothing opens and the page stays up.
#[test]
fn a_click_on_a_missing_recent_is_refused_by_name_and_opens_nothing() {
    let (mut h, _) = with_recent("missing");
    let before = h.state().state.doc_version;
    press_home(&mut h);
    h.get_by_label("gone.camproj").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.reason_only_in_card("gone.camproj") && st.reason_only_in_card("missing"), "refused by name: {}", st.issues_view.reasons.text());
    assert!(st.unsaved_prompt.is_none(), "no prompt: nothing was opened");
    assert_eq!(st.project_path, None, "no project opened");
    assert_eq!(st.doc_version, before, "the document did not change");
    assert!(page_up(&h), "the page stays up");
}

/// #7030: Open no longer asks to replace dirty work. Escape closes the
/// Start page only when the page is still shown.
#[test]
fn escape_closes_home_without_an_unsaved_open_prompt() {
    let (mut h, _) = with_recent("esc-prompt");
    press_home(&mut h);
    assert!(h.state().state.unsaved_prompt.is_none());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!page_up(&h), "Escape closes the page");
}

/// #5961: Escape is the Back row's key, as Back itself: it closes the page.
#[test]
fn escape_closes_the_start_page_like_back() {
    let (mut h, _) = with_recent("esc");
    press_home(&mut h);
    assert!(page_up(&h), "the page is up");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!page_up(&h), "Escape closes the page");
    assert!(h.query_by_role_and_label(Role::Pane, "Properties").is_some(), "the dock is back");
}

/// #5961: with the Tips window up over the page, Escape is not Back: the
/// page stays.
#[test]
fn escape_with_the_tips_window_up_leaves_the_page() {
    let (mut h, _) = with_recent("esc-tips");
    press_home(&mut h);
    h.state_mut().state.tips_open = true;
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(page_up(&h), "Escape did not close the page behind the Tips window");
}

/// #5958: Keyboard shortcuts and Panel setups also close on Escape: with
/// one of them up over the page, Escape closes that window and is not Back.
#[test]
fn escape_with_a_kit_window_up_closes_the_window_and_leaves_the_page() {
    type Open = fn(&mut crate::state::State) -> &mut bool;
    let windows: [(&str, Open); 2] = [("shortcuts", |st| &mut st.shortcuts_open), ("panel setups", |st| &mut st.panel_setups_open)];
    for (name, open) in windows {
        let (mut h, _) = with_recent(&format!("esc-{}", name.replace(' ', "-")));
        press_home(&mut h);
        *open(&mut h.state_mut().state) = true;
        h.run_steps(3);
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        assert!(!*open(&mut h.state_mut().state), "{name}: Escape closes the window");
        assert!(page_up(&h), "{name}: Escape did not close the page behind the window");
    }
}

/// #5958: Escape is not Back while the API key entry is open; the page
/// draws no AI pane, so the entry closes and drops the typed key.
#[test]
fn escape_with_the_key_entry_open_is_not_back_and_the_key_is_dropped() {
    let (mut h, _) = with_recent("esc-key");
    press_home(&mut h);
    {
        let settings = &mut h.state_mut().state.ai_chat.settings;
        settings.editing = true;
        settings.draft = "placeholder-home-not-a-key".into();
    }
    h.key_press(egui::Key::Escape);
    h.step();
    assert!(page_up(&h), "Escape was not Back while the key entry was open");
    let settings = &h.state().state.ai_chat.settings;
    assert!(!settings.editing && settings.draft.is_empty(), "no pane drew the entry: it closed and dropped the key");
}

/// #5961: the rail's one row is the page that is shown; a click on it is not
/// Back and the page stays.
#[test]
fn a_click_on_the_selected_rail_row_keeps_the_page() {
    let (mut h, _) = with_recent("rail");
    press_home(&mut h);
    let rows = h.get_all_by_label(TITLE).count();
    assert!(rows >= 1, "the rail row is on the page");
    for ix in 0..rows {
        h.get_all_by_label(TITLE).nth(ix).expect("row").click();
        h.run_steps(3);
        assert!(page_up(&h), "a click on a `{TITLE}` row left the page up");
    }
}

/// #5961 screenshot capture (run by hand): the page over two recent
/// projects, written as a PNG to `CAMCRAFT_HOME_SHOT`. The before and
/// after heads run this same test.
#[ignore = "screenshot capture for #5961, run by hand with CAMCRAFT_HOME_SHOT set"]
#[test]
fn the_start_page_shot_is_written_for_the_pr() {
    let Some(out) = std::env::var_os("CAMCRAFT_HOME_SHOT") else { return };
    let (mut h, _) = with_recent("shot");
    press_home(&mut h);
    h.run_steps(3);
    h.render().expect("render the shell").save(out).expect("save the shot");
}
