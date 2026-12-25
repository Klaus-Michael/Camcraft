//! #5488: one operation, one state. The Properties band and pill, the
//! Browser pill and row, and the status line read the same count and the
//! same word, and an operation that the post refuses never reads "OK" or
//! "Up to date". #4480: a refused generation reads "Failed" with its
//! reason on each of them, through undo and redo, until a success.
//! Gate map: covers ui::operation_state, ui::egui_app::op_page
//! (status_text), workspace::fold_state and browser_tree.
//! Provenance: our own tests; no HSMWorks material involved.

use camcraft_app::testkit;
use super::pane_fold::{chip_texts, seeded};
use super::*;
use crate::egui_app::layout::Tone;
use crate::egui_app::op_page;
use crate::operation_state::{OperationState, Word};

const BULLET: &str = "\u{b7}";

fn contour_state(h: &pane_fold::H) -> OperationState {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("the seed's op");
    OperationState::of(w, &e)
}

fn browser_row_suffix(h: &pane_fold::H) -> String {
    let (rows, _) = panes::browser_rows(&h.state().state);
    rows.iter()
        .find(|r| r.label == "Contour1")
        .map(|r| {
            let st = r.state.as_ref().expect("an op row has its state column");
            format!("{} {} {}", r.suffix, st.word, st.hover)
        })
        .expect("the op row")
}

/// Fold both side panes so that their pills paint, and run.
fn fold_both(h: &mut pane_fold::H) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(2);
    assert!(h.state_mut().dock.fold(&Tab::Browser));
    assert!(h.state_mut().dock.fold(&Tab::Properties));
    h.run_steps(3);
}

#[test]
fn all_surfaces_show_the_same_count_and_state_for_the_seed() {
    let mut h = seeded();
    let os = contour_state(&h);
    assert_eq!(os.word, Word::PostRefused, "the seed's shank hits stop the post: {os:?}");
    assert!(os.warnings > 1 && os.refusing > 0 && os.refusing <= os.warnings, "{os:?}");
    let n = os.warnings;

    // The Properties band.
    let (line, tone, _) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("Post refused"), "the band names the refusal: {line}");
    assert!(line.ends_with(&format!("{BULLET} {n} warnings")), "the band's count: {line}");
    assert!(!line.contains("OK"), "{line}");
    assert_eq!(tone, Tone::Error, "{line}");

    // The Browser row.
    let suffix = browser_row_suffix(&h);
    assert!(suffix.contains("refused") && suffix.contains(&format!("{n} warnings")), "{suffix}");

    // Both pills.
    fold_both(&mut h);
    let browser = chip_texts(&h, &Tab::Browser);
    let want = format!("\u{26A0} 1 post refused {BULLET} {n} warnings");
    assert!(browser.contains(&want), "the Browser pill: {browser:?}");
    let props = chip_texts(&h, &Tab::Properties);
    let want = format!("\u{26A0} Post refused {BULLET} {n} warnings");
    assert!(props.contains(&want), "the Properties pill: {props:?}");
    assert!(!props.iter().any(|t| t.contains("Up to date")), "{props:?}");

    // The status line after a generation.
    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.run_steps(3);
    let status = h.state().state.status.clone();
    assert!(status.contains(&format!("{n} warning(s)")), "the status line's count: {status}");
    assert!(status.contains("stop the post"), "the status line names the refusal: {status}");
    // Built from the state's own fields, not patched into the summary text.
    assert!(status.contains(&os.status_warnings_text()), "the status line carries the state's own text: {status}");
    assert_eq!(os.status_warnings_text(), format!("{n} warning(s), {} stop the post", os.refusing));
}

#[test]
fn an_operation_the_post_refuses_shows_the_refused_state_in_band_pill_and_row() {
    let mut h = seeded();
    let os = contour_state(&h);
    assert!(os.refusing > 0, "the seed is refused: {os:?}");
    let (_, _, details) = op_page::status_text(&h.state().state, "Contour1");
    // #6006: the refusal count is the Issues card's, not the page's.
    let count = format!("{} of {} warnings stop the post", os.refusing, os.warnings);
    assert!(details.iter().all(|d| d != &count), "{details:?}");
    assert_eq!(os.refusal_line().as_deref(), Some(count.as_str()));
    assert!(browser_row_suffix(&h).contains("refused"));
    fold_both(&mut h);
    let props = chip_texts(&h, &Tab::Properties);
    assert!(props.iter().any(|t| t.starts_with("\u{26A0} Post refused")), "{props:?}");
}

/// #4480: the generator refuses Contour1 (the worker's result is sent
/// through a channel the test holds, so no frame races a real generator).
fn refuse_contour(h: &mut pane_fold::H) {
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let err = camcraft_app::commands::CommandError::Machining("Contour1: the test refuses it".into());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(3);
}

#[test]
fn a_refused_generate_shows_failed_with_the_reason_on_every_surface() {
    let mut h = seeded();
    let before = contour_state(&h);
    refuse_contour(&mut h);
    let os = contour_state(&h);
    assert_eq!(os.word, Word::Failed, "{os:?}");
    assert_eq!(os.failure.as_deref(), Some("Contour1: the test refuses it"));
    assert_eq!(os.moves, before.moves, "the old path stays for reference");

    // The Properties band: the reason, and the old path is not current.
    let (line, tone, _) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with(&format!("Failed {BULLET} see Issues")), "{line}");
    assert!(!line.contains("the test refuses it"), "#5887: the reason is in the Issues card only: {line}");
    assert!(line.contains("from an earlier run, not current"), "{line}");
    assert!(!line.contains("OK") && !line.contains("Post refused"), "{line}");
    assert_eq!(tone, Tone::Error);

    // The Browser row.
    let suffix = browser_row_suffix(&h);
    // #5952, owner 8 Dec: the row says "failed"; the reason is in the Issues card only.
    assert!(suffix.contains("failed") && !suffix.contains("the test refuses it"), "{suffix}");

    // The status line points to the Issues card and does not repeat the reason (#5887).
    let bar = &h.state().state.status;
    assert!(bar.contains("see Issues") && !bar.contains("the test refuses it"), "{bar}");

    // Both pills.
    fold_both(&mut h);
    let browser = chip_texts(&h, &Tab::Browser);
    assert!(browser.iter().any(|t| t.starts_with("\u{26A0} 1 failed")), "the Browser pill: {browser:?}");
    let props = chip_texts(&h, &Tab::Properties);
    assert!(props.iter().any(|t| t == "\u{26A0} Failed"), "the Properties pill: {props:?}");
}

/// A staged run of Contour1 that fails with `err` after `edit` ran.
fn refuse_staged_run_after(h: &mut pane_fold::H, edit: impl FnOnce(&mut pane_fold::H)) {
    let read = camcraft_app::commands::StagedGeneration::new(&h.state().state.world, "Contour1")
        .expect("the seed stages")
        .inputs_stamp();
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with_read("Contour1", rx, read);
    h.run_steps(1);
    edit(h);
    let err = camcraft_app::commands::CommandError::Machining("Contour1: refused on the old inputs".into());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(3);
}

#[test]
fn a_failure_on_old_inputs_is_not_recorded_for_edited_inputs() {
    // Control: no edit while it runs, so the failure is recorded.
    let mut h = seeded();
    refuse_staged_run_after(&mut h, |_| {});
    assert_eq!(contour_state(&h).word, Word::Failed, "the inputs are those the run read");

    // The edit lands while the failing run is out: the new inputs were
    // never tried, so they must not read Failed.
    let mut h = seeded();
    refuse_staged_run_after(&mut h, |h| {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
        let mut p = model::operation_of(&st.world, &e).expect("op").params;
        if let OpParams::Contour { bottom_z, .. } = &mut p {
            use camcraft_app::operation::{Height, HeightReference::TopOfStock};
            *bottom_z = Height::of(TopOfStock, -3.0);
        }
        h.state_mut().state.pending.push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params: p });
        h.run_steps(2);
    });
    let os = contour_state(&h);
    assert_ne!(os.word, Word::Failed, "{os:?}");
    assert_eq!(os.failure, None, "no failure record for the new inputs");
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("op");
    assert!(camcraft_app::operation::failure_of(w, &e).is_none());
    // The refusal is still shown (visible), only not stored.
    assert!(h.state().state.status.starts_with("generate failed:"), "{}", h.state().state.status);
}

/// #4480 with #5503: the Issues card lists a failed operation as one failed
/// row with the generator's reason and a way to generate it again.
#[test]
fn the_issues_card_lists_a_failed_operation_with_its_reason() {
    use crate::egui_app::issues_card::rows::{self, Fix, Level};
    let mut h = seeded();
    refuse_contour(&mut h);
    let failed: Vec<_> = rows::collect(&h.state().state).into_iter().filter(|r| r.level == Level::Failed).collect();
    assert_eq!(failed.len(), 1, "one failed row: {failed:?}");
    assert_eq!(failed[0].cause, "Contour1 failed: Contour1: the test refuses it");
    assert_eq!(failed[0].fix, Fix::Regenerate("Contour1".into()));
}

#[test]
fn undo_of_a_refused_generate_gives_the_old_state_and_redo_the_failed_one() {
    let mut h = seeded();
    refuse_contour(&mut h);
    assert_eq!(contour_state(&h).word, Word::Failed);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    assert_eq!(contour_state(&h).word, Word::PostRefused, "one undo step");
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run_steps(2);
    assert_eq!(contour_state(&h).word, Word::Failed);
}

#[test]
fn a_successful_generate_clears_the_failed_state() {
    let mut h = seeded();
    refuse_contour(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.run_steps(4);
    let os = contour_state(&h);
    assert_eq!((os.word, os.failure), (Word::PostRefused, None), "the seed's own state again");
}

/// #4480 review B1: the Browser selects an operation, so Del runs the
/// generic delete; its undo brings the operation back Failed, with the
/// reason (not with its old cache current).
#[test]
fn browser_select_delete_and_undo_keep_the_failed_state() {
    let mut h = seeded();
    refuse_contour(&mut h);
    let q = &mut h.state_mut().state.pending;
    q.push_back(CommandKind::Select(Some("Contour1".into())));
    q.push_back(CommandKind::DeleteSelected);
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, "Contour1").is_none(), "deleted");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    let os = contour_state(&h);
    assert_eq!(os.word, Word::Failed, "{os:?}");
    assert_eq!(os.failure.as_deref(), Some("Contour1: the test refuses it"));
}

/// #4480 review B3: the refusal is undone, a generation is staged, and the
/// refusal is redone while the run is out. The success that lands is not
/// current: it is discarded, the operation stays Failed, and one undo gives
/// the state before the redone refusal.
#[test]
fn a_success_that_lands_after_a_redo_of_the_refusal_is_discarded() {
    let mut h = seeded();
    refuse_contour(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    assert_eq!(contour_state(&h).word, Word::PostRefused);
    let staged = camcraft_app::commands::StagedGeneration::new(&h.state().state.world, "Contour1").expect("stages");
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run_steps(2);
    assert_eq!(contour_state(&h).word, Word::Failed);
    assert!(tx.send(staged.finish()).is_ok());
    h.run_steps(3);
    let os = contour_state(&h);
    assert_eq!(os.word, Word::Failed, "the late success is not written: {os:?}");
    assert_eq!(os.failure.as_deref(), Some("Contour1: the test refuses it"));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    assert_eq!(contour_state(&h).word, Word::PostRefused, "the undo of the redone refusal");
}

/// Edit the seed's Contour1 to a shallow cut that raises no collision
/// warning, and generate it.
pub(super) fn generate_shallow(h: &mut pane_fold::H) {
    let shallow = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
        let mut p = model::operation_of(&st.world, &e).expect("op").params;
        if let OpParams::Contour { top_z, bottom_z, .. } = &mut p {
            use camcraft_app::operation::{Height, HeightReference::TopOfStock};
            // From the stock top (no top-below-stock note), 5 mm deep.
            *top_z = Height::of(TopOfStock, 0.0);
            *bottom_z = Height::of(TopOfStock, -5.0);
        }
        p
    };
    let q = &mut h.state_mut().state.pending;
    q.push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params: shallow });
    q.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.run_steps(4);
}

#[test]
fn an_advisory_only_operation_reads_review_in_band_pill_and_row() {
    use camcraft_app::schema::Toolpath;
    use camcraft_app::verify::Warning;
    let mut h = seeded();
    generate_shallow(&mut h);
    // One advisory warning (it does not stop the post) on the clean path.
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        let warn = Warning::FluteShort { at: 0, flute_mm: 10.0, depth_mm: 12.0 };
        assert!(!warn.blocks_post(), "FluteShort is advisory");
        e.entity_view(w).set(Toolpath::new(tp.path.clone(), vec![warn]));
    }
    h.run_steps(2);
    let os = contour_state(&h);
    assert_eq!((os.word, os.warnings, os.refusing), (Word::Review, 1, 0), "{os:?}");
    let (line, tone, _) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("Review") && line.ends_with(&format!("{BULLET} 1 warning")), "band: {line}");
    assert_eq!(tone, Tone::Warn, "{line}");
    let suffix = browser_row_suffix(&h);
    assert!(suffix.contains("review") && suffix.contains("1 warning"), "row: {suffix}");
    assert!(!suffix.contains("ok") && !suffix.contains("REFUSED"), "row: {suffix}");
    fold_both(&mut h);
    let props = chip_texts(&h, &Tab::Properties);
    assert!(props.iter().any(|t| t.contains("Review")), "pill: {props:?}");
}

#[test]
fn a_clean_operation_still_reads_up_to_date() {
    let mut h = seeded();
    generate_shallow(&mut h);
    let os = contour_state(&h);
    assert_eq!((os.word, os.warnings), (Word::UpToDate, 0), "{os:?}");
    let (line, tone, _) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("OK"), "{line}");
    assert_eq!(tone, Tone::Ok);
    assert!(browser_row_suffix(&h).contains("current") && !browser_row_suffix(&h).contains("refused"));
    fold_both(&mut h);
    let props = chip_texts(&h, &Tab::Properties);
    assert!(props.iter().any(|t| t == "\u{2714} Up to date"), "{props:?}");
    let browser = chip_texts(&h, &Tab::Browser);
    assert!(browser.iter().any(|t| t == "\u{2714} Up to date"), "{browser:?}");
}

#[test]
fn a_notes_only_operation_reads_review_in_the_row_and_the_folded_browser() {
    use camcraft_app::schema::Toolpath;
    let mut h = seeded();
    generate_shallow(&mut h);
    // An entry note and no warning on the clean path.
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        let mut path = tp.path.clone();
        path.notes.push(format!("{} (test)", camcraft_app::operation::TOP_STOCK_WARNING));
        e.entity_view(w).set(Toolpath::new(path, Vec::new()));
    }
    h.run_steps(2);
    let os = contour_state(&h);
    assert_eq!((os.word, os.warnings), (Word::Review, 0), "{os:?}");
    let (rows, _) = panes::browser_rows(&h.state().state);
    let word = rows.iter().find(|r| r.label == "Contour1").and_then(|r| r.state.as_ref().map(|s| s.word));
    assert_eq!(word, Some("review"), "row: {}", browser_row_suffix(&h));
    fold_both(&mut h);
    let browser = chip_texts(&h, &Tab::Browser);
    assert!(browser.iter().any(|t| t.contains("to review")), "folded Browser: {browser:?}");
    assert!(!browser.iter().any(|t| t.contains("Up to date")), "folded Browser: {browser:?}");
}

#[test]
fn moving_a_tagged_fixture_updates_live_first_traverse_in_ui_state_and_banner() {
    use camcraft_app::commands::{MoveFixture, TagFixture};
    use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
    use camcraft_app::schema::Location;
    use std::sync::Arc;

    let mut h = seeded();
    generate_shallow(&mut h);
    let os0 = contour_state(&h);
    assert_eq!(os0.word, Word::UpToDate, "{os0:?}");

    {
        let st = &mut h.state_mut().state;
        let clamp = testkit::model(&st.world, "Clamp1");
        testkit::land_facets(
            &st.world,
            &clamp,
            cube(Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, 5.0)).facets.to_vec().into(),
        );
        testkit::pin_rev(&st.world, &clamp, 1);
        let cmd = TagFixture::new(&st.world, "Clamp1", None).expect("tag");
        st.history.execute(&st.world, cmd);
    }
    assert_eq!(contour_state(&h).word, Word::UpToDate);

    // Raise fixture over clearance without regenerating Contour1.
    {
        let st = &mut h.state_mut().state;
        let cmd = MoveFixture::new(&st.world, "Clamp1", Location { pos: Point3::new(0.0, 0.0, 80.0), rot: IDENTITY_Q })
            .expect("raise");
        st.history.execute(&st.world, cmd);
    }
    let os_high = contour_state(&h);
    assert_eq!(os_high.word, Word::PostRefused, "{os_high:?}");
    assert!(os_high.warnings >= 1 && os_high.refusing >= 1, "{os_high:?}");
    let (line, tone, details) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("Post refused"), "{line}");
    assert_eq!(tone, Tone::Error);
    assert!(details.iter().any(|d| d.contains("fixture top")), "{details:?}");

    // Unchanged frames hit the revision-keyed cache without re-evaluating meshes.
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let a = camcraft_app::operation::first_traverse_entity_warnings_cached(w, &e);
        let b = camcraft_app::operation::first_traverse_entity_warnings_cached(w, &e);
        assert!(Arc::ptr_eq(&a, &b), "unchanged frame must return cached Arc");
    }

    // Lower fixture clear without regenerating Contour1.
    {
        let st = &mut h.state_mut().state;
        let cmd = MoveFixture::new(&st.world, "Clamp1", Location { pos: Point3::new(0.0, 0.0, 0.0), rot: IDENTITY_Q })
            .expect("lower");
        st.history.execute(&st.world, cmd);
    }
    let os_low = contour_state(&h);
    assert_eq!((os_low.word, os_low.warnings, os_low.refusing), (Word::UpToDate, 0, 0), "{os_low:?}");
    let (line, tone, details) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("OK"), "{line}");
    assert_eq!(tone, Tone::Ok);
    assert!(!details.iter().any(|d| d.contains("fixture top")), "{details:?}");
}
