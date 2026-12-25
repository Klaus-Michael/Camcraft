//! #7037: the Post dialog never says Ready for a program that the post
//! hold refuses, did not judge, or judged only in part. The verdict is the
//! hold itself (`posting::post_hold`), compared here with a real post. The
//! dialog shows the word and a count; the reason is an Issues card row.
//! Gate map: covers ui::egui_app::post_verdict, ui::egui_app::post_dialog_tabs.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::{GenerateOperation, TagFixture};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::posting;

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{H, make_stale, seeded};
use super::super::structural::painted;
use super::super::*;
use crate::egui_app::issues_card::rows::{self, Level};
use crate::egui_app::post_dialog::PostDialogTab;
use crate::egui_app::post_dialog_tabs::post_verdict::{self, Verdict};
use crate::egui_app::post_dialog_tabs::status_word;
use camcraft_app::operation::OpStatus;

fn to_tab(h: &mut H, tab: PostDialogTab) {
    match h.state_mut().state.post_dialog.as_mut() {
        Some(d) => d.tab = tab,
        None => panic!("the Post dialog is open"),
    }
    h.run_steps(3);
}

fn open(h: &mut H, tab: PostDialogTab) {
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run_steps(2);
    to_tab(h, tab);
}

fn texts(h: &H) -> Vec<String> {
    painted(h).into_iter().map(|(t, _)| t).collect()
}

fn has(h: &H, t: &str) -> bool {
    texts(h).iter().any(|x| x == t)
}

fn starts(h: &H, t: &str) -> bool {
    texts(h).iter().any(|x| x.starts_with(t))
}

/// The real post of the dialog's one-program mode, into a temporary
/// file: `Ok(not_judged)` or its refusal. Written files are removed.
fn real_post(h: &H) -> Result<Option<String>, String> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("camcraft-7037-{}-{n}.nc", std::process::id()));
    posting::post_mounts(&h.state().state.world, &path).map(|files| {
        let note = files.iter().find_map(|f| f.posted.not_judged.clone());
        for f in files {
            let _ = std::fs::remove_file(&f.path);
        }
        note
    })
}

fn hold(h: &H) -> Result<Option<String>, String> {
    posting::post_hold(&h.state().state.world, false)
}

fn verdict(h: &H) -> Verdict {
    post_verdict::of_hold(&h.state().state, &hold(h))
}

/// The Issues card's rows now.
fn issues(h: &H) -> Vec<rows::IssueRow> {
    rows::collect(&h.state().state)
}

/// The seed's path holds a warning that stops the post: both tabs say
/// failed with a count, no reason text, no row says Ready, and the hold's
/// own text is an Issues card row. "See Issues" opens the card.
#[test]
fn a_refused_program_reads_failed_on_both_tabs_and_no_row_says_ready() {
    let mut h = seeded();
    let why = real_post(&h).expect_err("the seed is refused");
    assert_eq!(hold(&h), Err(why.clone()), "the dry hold is the post's");
    assert!(matches!(verdict(&h), Verdict::Failed { .. }), "{:?}", verdict(&h));
    open(&mut h, PostDialogTab::Settings);
    assert!(starts(&h, "Verification: failed - "), "{:?}", texts(&h));
    to_tab(&mut h, PostDialogTab::Operations);
    assert!(starts(&h, "Verification: failed - "), "{:?}", texts(&h));
    assert!(has(&h, "Post refused"), "{:?}", texts(&h));
    assert!(!has(&h, "Ready"), "{:?}", texts(&h));
    assert!(!texts(&h).iter().any(|t| t.starts_with("Contour1:") || t.starts_with("post blocked")), "no reason in the dialog: {:?}", texts(&h));
    assert!(issues(&h).iter().any(|r| r.level == Level::Failed && r.cause.contains(crate::egui_app::post_refusal::words::shop_text(&why).trim_end_matches('.'))), "the card has the hold's text");
    let Some(button) = h.query_by_role_and_label(egui::accesskit::Role::Button, "See Issues") else { panic!("{:?}", texts(&h)) };
    button.click();
    h.run_steps(3);
    assert!(h.state().state.issues_view.selected.is_some(), "the card opened");
}

/// A stale operation: the program was not judged. Not run, Stale, no Ready.
#[test]
fn a_stale_program_reads_not_run_and_the_row_reads_stale() {
    let mut h = seeded();
    make_stale(&mut h);
    assert_eq!(verdict(&h), Verdict::NotRun { ops: 1 });
    assert!(real_post(&h).is_err(), "the hold refuses it too");
    open(&mut h, PostDialogTab::Operations);
    assert!(has(&h, "Verification: not run - 1 operation not generated"), "{:?}", texts(&h));
    assert!(has(&h, "Stale"), "{:?}", texts(&h));
    assert!(!has(&h, "Ready") && !has(&h, "See Issues"), "{:?}", texts(&h));
}

/// An operation with no toolpath: not run, Ungenerated, no Ready.
#[test]
fn an_ungenerated_program_reads_not_run_and_the_row_reads_ungenerated() {
    let mut h = seeded();
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let mut path = model::toolpath_of(w, &e).expect("generated").path.clone();
        path.moves.clear();
        e.entity_view(w).set(camcraft_app::schema::Toolpath::new(path, Vec::new()));
    }
    h.state_mut().state.doc_version += 1;
    assert_eq!(verdict(&h), Verdict::NotRun { ops: 1 });
    assert!(real_post(&h).is_err());
    open(&mut h, PostDialogTab::Settings);
    assert!(has(&h, "Verification: not run - 1 operation not generated"), "{:?}", texts(&h));
    to_tab(&mut h, PostDialogTab::Operations);
    assert!(has(&h, "Ungenerated") && !has(&h, "Ready"), "{:?}", texts(&h));
}

/// After a corrected job: the hold lets it through with every check run,
/// the verdict is passed, and Ready shows with the line on both tabs.
#[test]
fn a_corrected_program_reads_passed_and_its_rows_read_ready() {
    let mut h = seeded();
    generate_shallow(&mut h);
    assert_eq!(real_post(&h), Ok(None), "the corrected seed posts, every check run");
    assert_eq!(hold(&h), Ok(None), "the dry hold is the post's");
    assert_eq!(verdict(&h), Verdict::Passed);
    open(&mut h, PostDialogTab::Operations);
    assert!(has(&h, "Verification: passed"), "{:?}", texts(&h));
    assert!(has(&h, "Ready"), "{:?}", texts(&h));
    assert!(!has(&h, "Generated"), "{:?}", texts(&h));
    to_tab(&mut h, PostDialogTab::Settings);
    assert!(has(&h, "Verification: passed"), "{:?}", texts(&h));
}

/// A change in the dialog that Post applies first is not judged by the
/// line: it says not run until Apply, and no row says Ready.
#[test]
fn an_unapplied_change_reads_not_run_and_no_row_says_ready() {
    let mut h = seeded();
    generate_shallow(&mut h);
    open(&mut h, PostDialogTab::Operations);
    assert!(has(&h, "Ready"), "{:?}", texts(&h));
    match h.state_mut().state.post_dialog.as_mut() {
        Some(d) => d.program_comment = "CHANGED".into(),
        None => panic!("the Post dialog is open"),
    }
    h.run_steps(3);
    assert!(has(&h, "Verification: not run - apply the changes to check them"), "{:?}", texts(&h));
    assert!(has(&h, "Generated") && !has(&h, "Ready"), "{:?}", texts(&h));
}

/// A gouge only the program's gate finds: the hold refuses, the row
/// claims no check (Generated), and the gate's text is in the card only.
#[test]
fn a_gate_refusal_is_failed_and_no_row_says_ready() {
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let mut path = model::toolpath_of(w, &e).expect("generated").path.clone();
        for m in &mut path.moves {
            m.from.x += 4.0;
            m.to.x += 4.0;
            if let Some(a) = &mut m.arc {
                a.center.x += 4.0;
            }
        }
        e.entity_view(w).set(camcraft_app::schema::Toolpath::new(path, Vec::new()));
    }
    h.state_mut().state.doc_version += 1;
    let why = real_post(&h).expect_err("the gate refuses the gouge");
    assert!(why.contains("gouge:"), "{why}");
    assert!(matches!(verdict(&h), Verdict::Failed { .. }), "{:?}", verdict(&h));
    open(&mut h, PostDialogTab::Operations);
    assert!(starts(&h, "Verification: failed - "), "{:?}", texts(&h));
    assert!(!texts(&h).iter().any(|t| t.contains("gouge:")), "the reason is the card's: {:?}", texts(&h));
    assert!(has(&h, "Generated"), "the row claims no check: {:?}", texts(&h));
    assert!(!has(&h, "Ready") && !has(&h, "Post refused"), "{:?}", texts(&h));
    assert!(issues(&h).iter().any(|r| r.cause.contains("gouge:")), "the card names it");
}

/// An operation whose tool is gone: the row says Blocked, the hold refuses.
#[test]
fn a_blocked_operation_reads_failed_and_the_row_reads_blocked() {
    let mut h = seeded();
    h.state_mut().state.pending.push_back(CommandKind::DeleteByName("EM-0600-4FL".into()));
    h.run_steps(3);
    assert!(real_post(&h).is_err());
    assert!(hold(&h).is_err() && !verdict(&h).passed(), "{:?}", verdict(&h));
    open(&mut h, PostDialogTab::Operations);
    assert!(has(&h, "Blocked"), "{:?}", texts(&h));
    assert!(!has(&h, "Ready"), "{:?}", texts(&h));
}

/// A closed, outward box: 12 facets on 8 corners.
fn cube(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let c = |i: usize| {
        let pick = |b: usize, k: usize| if i & b == 0 { lo[k] } else { hi[k] };
        Point3::new(pick(1, 0), pick(2, 1), pick(4, 2))
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads.iter().flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))]).collect()
}

/// #5775/#7025: the corrected seed with workholding clear of the pass, on
/// a machine that states no spindle housing. The post lets it through and
/// says the housing was not checked against the workholding.
fn housing_not_checked() -> H {
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let st = &mut h.state_mut().state;
        let (w, hist) = (&st.world, &mut st.history);
        let block = cube([200.0, 200.0, -5.0], [220.0, 220.0, 5.0]);
        let c = camcraft_app::testkit::model_with(w, "Clamp", block.into());
        camcraft_app::testkit::pin_rev(w, &c, 1);
        hist.execute(w, TagFixture::new(w, "Clamp", None).expect("tagged"));
        hist.execute(w, GenerateOperation::new(w, "Contour1").expect("regenerate"));
        st.doc_version += 1;
    }
    h.run_steps(2);
    h
}

/// A check that did not run is never "passed": the hold lets the program
/// through (Post is not blocked), the line says partial with a count, the
/// row says Generated, and the not-run line is an Issues card row.
#[test]
fn a_check_that_did_not_run_reads_partial_and_no_row_says_ready() {
    let mut h = housing_not_checked();
    let note = real_post(&h).expect("the post lets it through").expect("a not-run line");
    assert!(note.contains("spindle housing"), "{note}");
    assert_eq!(hold(&h), Ok(Some(note.clone())), "the dry hold is the post's");
    let Verdict::Partial { checks } = verdict(&h) else { panic!("{:?}", verdict(&h)) };
    let line = format!("Verification: partial - {checks} check{} did not run", if checks == 1 { "" } else { "s" });
    open(&mut h, PostDialogTab::Operations);
    assert!(has(&h, &line), "{line:?} in {:?}", texts(&h));
    assert!(has(&h, "Generated") && !has(&h, "Ready"), "{:?}", texts(&h));
    assert!(!texts(&h).iter().any(|t| t.contains("spindle housing")), "the reason is the card's: {:?}", texts(&h));
    assert!(issues(&h).iter().any(|r| r.cause.contains("spindle housing")), "the card says it");
    to_tab(&mut h, PostDialogTab::Settings);
    assert!(has(&h, &line), "{:?}", texts(&h));
}

/// Each hold answer maps to its own verdict and count words.
#[test]
fn each_hold_answer_has_its_verdict() {
    let h = seeded();
    let w = &h.state().state;
    assert_eq!(post_verdict::of_hold(w, &Ok(None)), Verdict::Passed);
    assert_eq!(post_verdict::of_hold(w, &Ok(Some("a; b".into()))), Verdict::Partial { checks: 2 });
    assert_eq!(post_verdict::of_hold(w, &Err("post blocked - a; b; c".into())), Verdict::Failed { problems: 3 });
    assert_eq!(post_verdict::of_hold(w, &Err("one".into())), Verdict::Failed { problems: 1 });
    let words = [
        (Verdict::Passed, "passed", None),
        (Verdict::Partial { checks: 2 }, "partial", Some("2 checks did not run")),
        (Verdict::NotRun { ops: 1 }, "not run", Some("1 operation not generated")),
        (Verdict::Unapplied, "not run", Some("apply the changes to check them")),
        (Verdict::Failed { problems: 1 }, "failed", Some("1 problem")),
    ];
    for (v, word, count) in words {
        assert_eq!((v.word(), v.count().as_deref()), (word, count), "{v:?}");
        assert_eq!(v.passed(), v == Verdict::Passed, "{v:?}");
    }
}

/// Every word of the cell, per arm of main's status (#6123): only a current
/// path (`OpStatus::Ok`) can read Ready, and only after a passed program
/// (#7037). Each other status reads its own word, pass or not.
#[test]
fn each_status_word_is_pinned() {
    let arms = [
        (OpStatus::Never, "Ungenerated", "Ungenerated"),
        (OpStatus::Stale, "Stale", "Stale"),
        (OpStatus::Failed, "Failed", "Failed"),
        (OpStatus::Ok, "Generated", "Ready"),
    ];
    for (status, unchecked, passed) in arms {
        assert_eq!(status_word(false, status, false), unchecked, "{status:?} before a pass");
        assert_eq!(status_word(false, status, true), passed, "{status:?} after a pass");
        assert_eq!(status_word(true, status, true), "Suppressed", "{status:?} suppressed");
    }
}
