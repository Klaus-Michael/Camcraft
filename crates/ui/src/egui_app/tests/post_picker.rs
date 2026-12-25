//! UI harness tests for the choice of a post (#6077, #6571): machine-aware
//! filtering (control family, kind, axis count), the "Show all posts" toggle,
//! non-matching saved post preserved and marked, blank machine fallback, and
//! natural sort. The list is the Library page of the Post process window; the
//! setup's post is one line on its "This setup" page.
//!
//! Provenance: our own structural UI tests over egui_kittest; no HSMWorks material.

use super::machines_pane::click_steps;
use super::*;
use crate::egui_app::post_pick::{NOT_MATCHING, SHOW_ALL_LABEL};
use crate::egui_app::post_process_window::rows::{GROUPS, OTHERS};
use crate::state::SetupPage;
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use egui::accesskit::Role;

fn setup_post_harness() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.run_steps(3);
    h
}

fn mount(h: &mut Harness<'static, ShellUi>, machine: &str) {
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine(machine.into()));
    h.run_steps(3);
}

fn open_library(h: &mut Harness<'static, ShellUi>) {
    h.get_by_label("Change...").click();
    h.run_steps(5);
}

fn show_all(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(Role::CheckBox, SHOW_ALL_LABEL).click();
    h.run_steps(3);
}

fn listed(h: &Harness<'static, ShellUi>, post: &str) -> bool {
    h.query_by_role_and_label(Role::Button, post).is_some()
}

fn click_row(h: &mut Harness<'static, ShellUi>, post: &str) {
    h.get_by_role_and_label(Role::Button, post).scroll_to_me();
    h.run_steps(10);
    let at = h.get_by_role_and_label(Role::Button, post).rect().center();
    click_steps(h, at);
}

fn top(h: &Harness<'static, ShellUi>, post: &str) -> f32 {
    h.get_by_role_and_label(Role::Button, post).rect().top()
}

/// Whether `post` stands under the group row "Does not match machine".
fn among_others(h: &Harness<'static, ShellUi>, post: &str) -> bool {
    h.state().state.post_pane.rows.view().row(post).is_some_and(|(slot, _)| slot == OTHERS)
}

#[test]
fn tormach_770mx_filters_to_pathpilot_and_keeps_non_matching_saved_post_selected_and_marked() {
    let _g = snapshot_guard();
    let mut h = setup_post_harness();
    // Saved project has Haas selected before mounting Tormach 770MX.
    h.state_mut().state.pending.push_back(CommandKind::SelectPostNamed("Haas".into()));
    mount(&mut h, "Tormach 770MX");

    // Saved non-matching post stays selected and marked.
    assert_eq!(posting::post_of(&h.state().state.world), PostRef::Named("Haas".into()));
    let want_marked = format!("Haas {NOT_MATCHING}");
    assert!(h.query_by_label(&want_marked).is_some(), "the post line says {want_marked:?}");

    // The library shows Tormach PathPilot and marked Haas, hides Fanuc and Heidenhain.
    open_library(&mut h);
    assert_eq!(h.state().state.post_pane.selected.as_deref(), Some("Haas"));
    assert!(listed(&h, "Tormach PathPilot"));
    assert!(listed(&h, "Haas"));
    assert!(among_others(&h, "Haas") && !among_others(&h, "Tormach PathPilot"));
    assert!(h.query_all_by_label(GROUPS[OTHERS]).next().is_some(), "the group row marks it");
    assert!(h.query_by_label("Is for a different control than the machine's").is_some(), "the card says why");
    assert!(!listed(&h, "Fanuc"));
    assert!(!listed(&h, "Heidenhain"));
    assert!(!listed(&h, "Tormach PathPilot Lathe"));

    // Toggle "Show all posts" -> full list becomes reachable.
    show_all(&mut h);
    assert!(listed(&h, "Fanuc"));
    assert!(listed(&h, "Heidenhain"));
    assert!(listed(&h, "Tormach PathPilot Lathe"));
}

#[test]
fn five_axis_machine_excludes_three_axis_only_posts_and_shows_five_axis_posts() {
    let _g = snapshot_guard();
    let mut h = setup_post_harness();
    mount(&mut h, "Tilt-head 5-axis");
    open_library(&mut h);
    for expected in ["Doosan DNM", "Fanuc", "Haas", "Mach4"] {
        assert!(listed(&h, expected), "{expected} should be shown for 5-axis machine");
    }
    for hidden in ["Heidenhain", "Mazak", "Grbl 1.1", "Siemens 840D"] {
        assert!(!listed(&h, hidden), "{hidden} is 3-axis only and must be hidden");
    }
}

#[test]
fn machine_without_match_data_shows_all_posts_naturally_sorted() {
    let _g = snapshot_guard();
    let mut h = setup_post_harness();
    // Blank machine file with neither general.kind nor kinematics axes nor controller.post.
    let dir = std::env::temp_dir().join(format!("camcraft_6077_blank_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mch = dir.join("blank.mch");
    std::fs::write(&mch, r#"{ "general": { "model": "Blank Machine" } }"#).expect("write blank mch");
    h.state_mut().state.pending.push_back(CommandKind::LoadMachineFile(mch));
    h.run_steps(3);

    open_library(&mut h);
    let (r810, r840) = (top(&h, "Siemens 810M"), top(&h, "Siemens 840D"));
    assert!(r810 < r840, "Siemens 810M ({r810}) must appear above Siemens 840D ({r840})");
    assert!(listed(&h, "Fanuc Lathe"));
    assert!(listed(&h, "Tormach PathPilot Plasma"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The order of the old list: the machine's own post, the posts that match,
/// then the others.
#[test]
fn the_machines_own_post_is_first_and_the_non_matching_posts_are_last() {
    let _g = snapshot_guard();
    let mut h = setup_post_harness();
    mount(&mut h, "Fehlmann Picomax 55 (iTNC 530)");
    open_library(&mut h);
    show_all(&mut h);
    assert!(top(&h, "Heidenhain Klartext") < top(&h, "Heidenhain"), "the machine names Klartext");
    assert!(top(&h, "Heidenhain") < top(&h, "Centroid CNC12 Lathe"), "a post that matches is above one that does not");
}

/// Each reason has its own words in the card, a hidden post is usable through
/// "Show all posts", and the toggle alone queues no command.
#[test]
fn show_all_posts_names_each_reason_and_a_hidden_post_can_be_used() {
    let _g = snapshot_guard();
    let mut h = setup_post_harness();
    mount(&mut h, "Tilt-head 5-axis");
    open_library(&mut h);
    let before = posting::post_of(&h.state().state.world);
    show_all(&mut h);
    assert_eq!(posting::post_of(&h.state().state.world), before, "the toggle keeps the setup's post");
    for (post, why) in [("Fanuc Lathe", "Does not serve milling machines"), ("Mazak", "Does not support a machine with 5 axes")] {
        click_row(&mut h, post);
        assert!(h.query_by_label(why).is_some(), "{post}: {why}");
    }
    h.get_by_role_and_label(Role::Button, "Use for Setup1").click();
    h.run_steps(3);
    assert_eq!(posting::post_of(&h.state().state.world), PostRef::Named("Mazak".into()));
    // The list hides the others again; the setup's post stays, marked.
    show_all(&mut h);
    assert!(listed(&h, "Mazak") && among_others(&h, "Mazak"));
    assert!(!listed(&h, "Fanuc Lathe"));

    mount(&mut h, "Tormach 770MX");
    show_all(&mut h);
    click_row(&mut h, "Heidenhain");
    assert!(h.query_by_label("Is for a different control than the machine's").is_some());
    // A selection that the list hides again is no target of "Use for".
    show_all(&mut h);
    assert_eq!(h.state().state.post_pane.selected, None);
}

/// A user script follows the same rule, and a still frame builds no row.
#[test]
fn a_user_script_for_another_machine_is_hidden_until_show_all_posts() {
    let _g = snapshot_guard();
    let dir = std::env::temp_dir().join(format!("camcraft_6571_extra_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let jet = dir.join("jet.cps");
    std::fs::write(&jet, "description = \"Shop waterjet\";\nserves = [\"waterjet\"];\n").expect("write cps");
    let mut scan = posting::post_scan();
    scan.extra = vec![("jet".into(), jet.clone())];
    crate::egui_app::post_pick::SCAN_FOR_TEST.with(|s| *s.borrow_mut() = Some(scan));
    let mut h = setup_post_harness();
    mount(&mut h, "Tormach 770MX");
    open_library(&mut h);
    let id = jet.display().to_string();
    let has = |h: &Harness<'static, ShellUi>| h.state().state.post_pane.rows.view().row(&id).is_some();
    assert!(!has(&h), "a waterjet script on a mill");
    let builds = h.state().state.post_pane.rows.builds;
    h.run_steps(10);
    assert_eq!(h.state().state.post_pane.rows.builds, builds, "a still frame");
    show_all(&mut h);
    assert!(has(&h) && among_others(&h, &id));
    assert_eq!(h.state().state.post_pane.rows.builds, builds + 1, "the toggle builds the rows one time");
    crate::egui_app::post_pick::SCAN_FOR_TEST.with(|s| *s.borrow_mut() = None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A setup that still names a post by an old name has the row of the new name.
#[test]
fn an_old_post_name_is_the_row_of_the_new_name() {
    let _g = snapshot_guard();
    let mut h = setup_post_harness();
    let (old, new) = posting::aliases::POST_ALIASES[0];
    posting::post_set(&h.state().state.world, &PostRef::Named(old.into()));
    h.run_steps(2);
    open_library(&mut h);
    assert_eq!(h.state().state.post_pane.selected.as_deref(), Some(new));
    assert!(!listed(&h, old), "no row says that the file of the old name is missing");
}
