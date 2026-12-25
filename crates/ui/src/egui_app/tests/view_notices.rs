//! #5955: the notices over the view on SolidCraft's kit. A running import
//! shows the kit's progress row with a Cancel that drops the import and
//! changes nothing in the document; a failed import is a row in the Issues
//! card and the kit's notice with the details and OK; the status message is
//! a kit toast that goes after a few seconds, while a refusal on it stays
//! until it is closed or replaced. The import's result comes through a
//! channel the test holds, so no frame races a real importer.
//!
//! Gate map: covers ui::egui_app::view_notices, ui::egui_app::import_failure, ui::state.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::mpsc;

use camcraft_app::commands::CommandError;

use std::sync::atomic::Ordering;

use super::super::view_notices::{CANCEL, CANCEL_IMPORT, STATUS_CHARS, STATUS_SECONDS};
use super::structural::painted;
use super::*;
use egui_kittest::kittest::NodeT;

mod step_refusal;

fn import_row(h: &Harness<'static, ShellUi>) -> Option<String> {
    painted(h).into_iter().map(|(t, _)| t).find(|t| t.starts_with("Importing "))
}

fn shows(h: &Harness<'static, ShellUi>, text: &str) -> bool {
    painted(h).iter().any(|(t, _)| t == text)
}

#[test]
fn a_running_import_shows_its_progress_row_and_cancel_changes_nothing() {
    let mut h = shell_harness();
    h.run();
    assert!(import_row(&h).is_none(), "no progress row at rest");
    let before = (h.state().state.history.done_len(), h.state().state.doc_version);
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.import_with_for_test(std::path::PathBuf::from("bracket.step"), rx);
    h.run_steps(2);
    let row = import_row(&h).expect("the progress row shows while the import runs");
    assert_eq!(row, "Importing bracket.step");
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    let at = h.get_by_label(CANCEL_IMPORT).rect().center();
    assert!(at.x >= x0 && at.x <= x1 && at.y >= y0 && at.y <= y1, "it lies over the view: {at:?}");
    h.get_by_label(CANCEL_IMPORT).click();
    h.run_steps(2);
    assert!(import_row(&h).is_none(), "Cancel ends the row");
    assert!(!h.state().state.import_in_progress(), "nothing imports after Cancel");
    let status = h.state().state.status.clone();
    assert_eq!(status, "import of bracket.step cancelled - the document is unchanged");
    // A worker that still finishes lands nothing: nobody listens.
    assert!(tx.send(Err(CommandError::Needs("late".into()))).is_err(), "the cancelled import's result is dropped");
    h.run_steps(2);
    assert_eq!((h.state().state.history.done_len(), h.state().state.doc_version), before, "the document is unchanged");
    assert!(h.state().state.import_failure().is_none(), "a cancel is no failure");
}

#[test]
fn a_failed_import_lands_in_the_issues_card_and_its_notice() {
    let mut h = shell_harness();
    h.run();
    let before = h.state().state.history.done_len();
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.import_with_for_test(std::path::PathBuf::from("bracket.step"), rx);
    h.run_steps(2);
    assert!(tx.send(Err(CommandError::Needs("the file has no solid".into()))).is_ok());
    h.run_steps(3);
    let failure = h.state().state.import_failure().clone().expect("the failure is kept");
    assert_eq!((failure.file.as_str(), failure.reason.as_str()), ("bracket.step", "the file has no solid"));
    let rows = crate::egui_app::issues_card::rows::collect(&h.state().state);
    assert!(
        rows.iter().any(|r| r.cause == "Import of bracket.step failed: the file has no solid. The document is unchanged."),
        "the failure is a row of the Issues card: {rows:?}"
    );
    assert!(h.query_by_label("bracket.step could not be imported. The document is unchanged.").is_some(), "the kit notice names the file");
    assert!(h.query_by_label("the file has no solid").is_some(), "and the reason");
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert!(h.query_by_label("the file has no solid").is_none(), "OK closes the notice");
    assert!(h.state().state.import_failure().is_some(), "the row stays");
    assert_eq!(h.state().state.history.done_len(), before, "a failed import writes no history");
    assert!(import_row(&h).is_none(), "the progress row has gone");
}

#[test]
fn an_ordinary_status_toast_goes_and_a_refusal_stays_until_closed() {
    let mut h = shell_harness();
    h.run();
    *h.state_mut().state.status = "saved part.camproj".to_owned();
    h.run_steps(2);
    assert!(shows(&h, "saved part.camproj"), "the status shows as a toast");
    // The harness clock steps a quarter second a frame.
    let past = (STATUS_SECONDS * 4.0) as usize + 8;
    h.run_steps(past);
    assert!(!shows(&h, "saved part.camproj"), "an ordinary status goes by itself");
    *h.state_mut().state.status = "import refused: the file has no solid".to_owned();
    h.run_steps(past);
    assert!(shows(&h, "import refused: the file has no solid"), "a refusal never times out");
    // A refusal reads with its "! " marker; its close ends it.
    assert!(h.query_by_label("! import refused: the file has no solid").is_some(), "the refusal's words are accessible");
    let (_, spot) = solidcraft_ui_registry::handles("toast:status:close").into_iter().next().expect("the toast's close");
    let close = h.query_all_by_role(egui::accesskit::Role::Button).find(|n| n.rect().contains(spot)).expect("the close button");
    close.click();
    h.run_steps(2);
    assert!(!shows(&h, "import refused: the file has no solid"), "its close ends it");
    assert_eq!(h.state().state.status, "import refused: the file has no solid", "the status itself is not changed");
}

#[test]
fn a_long_status_is_cut_in_its_toast_and_whole_for_accesskit() {
    let mut h = shell_harness();
    h.run();
    let long = format!("saved {}", "x".repeat(400));
    *h.state_mut().state.status = long.clone();
    h.run_steps(2);
    let shown = painted(&h).into_iter().map(|(t, _)| t).find(|t| t.starts_with("saved xxx")).expect("the toast paints the status");
    assert!(shown.ends_with('\u{2026}') && shown.chars().count() < long.chars().count(), "a long status is cut: {}", shown.len());
    assert!(
        h.query_all_by_label_contains("saved xxx").any(|n| n.accesskit_node().value().is_some_and(|v| v == long)),
        "its whole text is in the AccessKit tree"
    );
}

/// Past an ordinary status toast's lifetime: the harness clock steps a
/// quarter second a frame.
fn past() -> usize {
    (STATUS_SECONDS * 4.0) as usize + 8
}

/// Click the close of the status toast, where the kit published it.
fn close_status_toast(h: &mut Harness<'static, ShellUi>) {
    let (_, spot) = solidcraft_ui_registry::handles("toast:status:close").into_iter().next().expect("the toast's close");
    let close = h.query_all_by_role(egui::accesskit::Role::Button).find(|n| n.rect().contains(spot)).expect("the close button");
    close.click();
    h.run_steps(2);
    // The pointer leaves: a toast under it would be held.
    h.event(egui::Event::PointerGone);
    h.run_steps(1);
}

#[test]
fn the_same_refusal_written_again_after_its_close_shows_again() {
    let mut h = shell_harness();
    h.run();
    let why = "cannot add an operation: no tool in the library";
    *h.state_mut().state.status = why.to_owned();
    h.run_steps(2);
    assert!(shows(&h, why), "the refusal shows");
    close_status_toast(&mut h);
    assert!(!shows(&h, why), "its close ends it");
    // The same refusal again (a new write of the same words).
    *h.state_mut().state.status = why.to_owned();
    h.run_steps(2);
    assert!(shows(&h, why), "a repeated refusal is never silent");
    // And an ordinary message again after it went by itself.
    *h.state_mut().state.status = "saved part.camproj".to_owned();
    h.run_steps(past());
    assert!(!shows(&h, "saved part.camproj"), "gone after its lifetime");
    *h.state_mut().state.status = "saved part.camproj".to_owned();
    h.run_steps(2);
    assert!(shows(&h, "saved part.camproj"), "the next save says so again");
}

#[test]
fn a_status_with_a_warning_stays_until_it_is_closed() {
    let mut h = shell_harness();
    h.run();
    for said in ["moved Block - warning: it overlaps Fixture1 by 2.000 mm", "posted 1 file(s) to out - WARNING: the stock was not judged"] {
        *h.state_mut().state.status = said.to_owned();
        h.run_steps(past());
        assert!(shows(&h, said), "a warning does not go by itself: {said}");
        close_status_toast(&mut h);
        assert!(!shows(&h, said), "its close ends it: {said}");
    }
}

#[test]
fn a_status_is_cut_at_its_limit_and_not_before() {
    let mut h = shell_harness();
    h.run();
    let whole = format!("saved {}", "y".repeat(STATUS_CHARS - 6));
    assert_eq!(whole.chars().count(), STATUS_CHARS);
    *h.state_mut().state.status = whole.clone();
    h.run_steps(2);
    assert!(shows(&h, &whole), "a status of the limit shows whole");
    let over = format!("{whole}z");
    *h.state_mut().state.status = over.clone();
    h.run_steps(2);
    let cut = format!("{whole}\u{2026}");
    assert!(shows(&h, &cut), "one more character is cut at the limit");
}

#[test]
fn an_ordinary_status_waits_behind_a_running_import_and_a_refusal_does_not() {
    let mut h = shell_harness();
    h.run();
    let (_tx, rx) = mpsc::channel();
    let _flags = h.state_mut().state.import_with_for_test(std::path::PathBuf::from("bracket.step"), rx);
    *h.state_mut().state.status = "saved part.camproj".to_owned();
    h.run_steps(2);
    assert!(!shows(&h, "saved part.camproj"), "the progress row speaks while the import runs");
    *h.state_mut().state.status = "cannot add an operation: no tool".to_owned();
    h.run_steps(2);
    assert!(shows(&h, "cannot add an operation: no tool"), "a refusal shows during an import");
}

#[test]
fn a_refused_posts_status_is_its_toast_and_another_refusal_still_shows() {
    let mut h = shell_harness();
    h.run();
    let refusal = crate::egui_app::post_refusal::PostRefusal::new(&h.state().state, std::path::PathBuf::from("out.nc"), "the tool collides".to_owned());
    h.state_mut().state.post_refusal = Some(refusal);
    // #6185: the status is the state word; the refusal's own toast tells the reason.
    let word = camcraft_app::post_refusal_note::status_line("the tool collides");
    *h.state_mut().state.status = word.clone();
    h.run_steps(2);
    assert!(!shows(&h, &word), "the standing refusal's status is told by its own toast");
    *h.state_mut().state.status = "Nothing to post".to_owned();
    h.run_steps(2);
    assert!(shows(&h, "Nothing to post"), "another status is not hidden");
}

#[test]
fn cancel_stops_the_worker_and_the_next_import_waits_until_it_has_stopped() {
    let mut h = shell_harness();
    h.run();
    let (_tx, rx) = mpsc::channel();
    let (stop, ended) = h.state_mut().state.import_with_for_test(std::path::PathBuf::from("bracket.step"), rx);
    h.state_mut().state.step_units_next = Some((std::path::PathBuf::from("bracket.step"), camcraft_app::units::Unit::Millimeters));
    h.run_steps(2);
    h.get_by_label(CANCEL_IMPORT).click();
    h.run_steps(2);
    assert!(stop.load(Ordering::Acquire), "Cancel tells the worker to stop");
    assert!(h.state().state.step_units_next.is_none(), "a unit chosen for the dropped file is not kept");
    // A new import while the cancelled worker still runs waits for it.
    let missing = std::env::temp_dir().join(format!("camcraft-5955-missing-{}.step", std::process::id()));
    h.state_mut().state.pending.push_back(CommandKind::ImportFile(missing.clone()));
    h.run_steps(3);
    let row = h.state().state.import_progress().expect("the next import shows its row");
    assert!(row.waiting, "it waits: one import worker at most");
    assert!(shows(&h, "waiting"), "the row says it waits");
    // The cancelled worker ends; the next import starts and is told.
    ended.store(true, Ordering::Release);
    for _ in 0..200 {
        h.run_steps(1);
        if h.state().state.import_failure().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let failure = h.state().state.import_failure().clone().expect("the next import ran");
    assert!(failure.file.starts_with("camcraft-5955-missing-"), "{failure:?}");
}

#[test]
fn a_new_tab_keeps_a_running_import_with_its_old_document() {
    let mut h = shell_harness();
    h.run();
    let before = h.state().state.history.done_len();
    let (tx, rx) = mpsc::channel();
    let (stop, _ended) = h.state_mut().state.import_with_for_test(std::path::PathBuf::from("bracket.step"), rx);
    h.run_steps(2);
    let pending = &mut h.state_mut().state.pending;
    pending.push_back(CommandKind::NewDocument);
    h.run_steps(3);
    assert!(!stop.load(Ordering::Acquire), "the parked import keeps its worker");
    assert!(tx.send(Err(CommandError::Needs("late".into()))).is_ok(), "its old receiver still exists");
    assert!(import_row(&h).is_none(), "no row after the switch");
    assert!(h.state().state.history.done_len() <= before, "nothing of the import is in the new document");
}

#[test]
fn the_pointer_on_a_status_toast_holds_it() {
    let mut h = shell_harness();
    h.run();
    *h.state_mut().state.status = "saved part.camproj".to_owned();
    h.run_steps(2);
    h.get_by_label("saved part.camproj").hover();
    h.run_steps(past());
    assert!(shows(&h, "saved part.camproj"), "a toast under the pointer does not go");
}

#[test]
fn the_progress_card_keeps_its_cancel_in_a_narrow_view() {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(560.0, 420.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(4);
    let ([x0, _], [x1, _]) = h.state().state.viewport_rect;
    let (_tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(3);
    let cancel = h.get_by_label(CANCEL).rect();
    let screen = h.ctx.content_rect();
    assert!(screen.contains_rect(cancel), "Cancel {cancel:?} stays in the window {screen:?} (view {x0}..{x1})");
    h.get_by_label(CANCEL).click();
    h.run_steps(2);
    assert!(!h.state().state.gen_jobs.busy(), "Cancel works in a narrow view");
}

#[test]
fn the_same_words_written_twice_with_a_drop_between_show_again() {
    let mut h = shell_harness();
    h.run();
    let said = "saved part.camproj";
    *h.state_mut().state.status = said.to_owned();
    h.run_steps(past());
    assert!(!shows(&h, said), "gone after its lifetime");
    // The old string is dropped and the same words are written again in
    // the same frame: its buffer may come back from the allocator, the
    // write serial does not.
    *h.state_mut().state.status = String::new();
    *h.state_mut().state.status = said.to_owned();
    h.run_steps(2);
    assert!(shows(&h, said), "a second write of the same words is a new message");
}
