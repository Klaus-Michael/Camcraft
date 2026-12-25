//! #6570: the hover words of the primary action in the Machines window.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window and ui::egui_app::machines_pane.

use super::*;
use crate::egui_app::machines_pane::CANNOT_ASSIGN;
use crate::shortcut_keys::chord;

/// The words that the last frame painted.
fn painted(h: &H) -> Vec<String> {
    let (mut texts, mut todo) = (Vec::new(), h.output().shapes.iter().map(|s| s.shape.clone()).collect::<Vec<_>>());
    while let Some(s) = todo.pop() {
        match s {
            egui::Shape::Vec(v) => todo.extend(v),
            egui::Shape::Text(t) => texts.push(t.galley.text().to_owned()),
            _ => {}
        }
    }
    texts
}

/// Hover the button `label` and read whether `words` show.
fn hover_shows(h: &mut H, label: &str, words: &str) {
    let at = h.get_by_role_and_label(Role::Button, label).rect().center();
    h.input_mut().events.push(Event::PointerMoved(at + Vec2::new(3.0, 0.0)));
    h.run_steps(2);
    h.input_mut().events.push(Event::PointerMoved(at));
    h.run_steps(90);
    let texts = painted(h);
    assert!(texts.iter().any(|t| t == words), "{label}: {words:?} not in the hover");
    h.input_mut().events.push(Event::PointerMoved(egui::pos2(2.0, 2.0)));
    h.run_steps(30);
    let texts = painted(h);
    assert!(words.starts_with("Cannot") || !texts.iter().any(|t| t == words), "{words:?} shows on the hover only");
}

/// The primary action says on hover why it is shut, or that an undo takes it
/// back.
#[test]
fn the_primary_action_says_its_reason_or_its_undo_on_hover() {
    let undo = format!("Make this the setup's machine ({} undoes it)", chord("Z"));
    {
        let mut h = library_page();
        open_groups(&mut h);
        let done = h.state().state.history.done_len();
        hover_shows(&mut h, "Use for Setup1", library::PICK_FIRST);
        click_machine(&mut h, "Lathe");
        hover_shows(&mut h, "Use for Setup1", &undo);
        // The hover layer does not take the click.
        let at = h.get_by_role_and_label(Role::Button, "Use for Setup1").rect().center();
        click_steps(&mut h, at);
        assert_eq!(mounted(&h), camcraft_app::posting::builtin_path("Lathe"), "the window");
        hover_shows(&mut h, "Use for Setup1", "Cannot assign: it is already this setup's machine");
        click_steps(&mut h, at);
        assert_eq!(h.state().state.history.done_len(), done + 1, "one mount, and a shut button takes no click");
    }
}

/// While a draft has the detail's place, the reason that shuts the action
/// stays in view with the name of the machine it is about.
#[test]
fn the_reason_stays_in_view_while_a_draft_is_open() {
    let dir = user_dir("library_reason");
    std::fs::write(dir.join("broken.mch"), "{}").expect("write");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    open_groups(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(3);
    click_machine(&mut h, "Lathe");
    act(&mut h, "Duplicate");
    h.get_by_label("Close editor");
    h.get_by_label("Lathe - Cannot assign: it is already this setup's machine");
    let bad = h.state().state.machines_pane.list.as_ref().and_then(|l| l.iter().find(|e| !e.is_valid()).cloned()).expect("listed");
    click_label(&mut h, &row_label(&bad));
    h.get_by_label(&format!("{} - {CANNOT_ASSIGN}", bad.name));
    // The folder of a broken file is a machine of the user's own, so the page
    // opened on "Favourites" (#7699): "All" shows the shipped machines again.
    act(&mut h, "All");
    click_machine(&mut h, "Haas DM-1");
    assert_eq!(h.query_all_by_label_contains("Cannot assign").count(), 0, "nothing shuts it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The detail card names where the machine comes from: shipped, or a file.
#[test]
fn the_detail_names_the_source() {
    let mut h = library_page();
    click_machine(&mut h, "Haas DM-1");
    h.get_by_label("built-in");
}
