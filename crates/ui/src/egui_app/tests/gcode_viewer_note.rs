//! #8720: the header note of the G-code viewer (the not-judged line and the script warnings of the
//! posted file) belongs to the file, so it stays after the next edit of the document.
//! Provenance: our own tests over our own viewer; no HSMWorks material involved.

use super::*;

/// #8720: the script warnings of the posted file stay with the viewer after the next edit of the
/// document. The file on the disk did not change, so they still apply to it: the header keeps
/// the word "WARNING - posted file" and the hover text (the Issues row goes with the edit).
#[test]
fn the_script_warnings_of_the_shown_file_stay_after_an_edit() {
    const WARN: &str = "post script: the tool change is not at the safe height (8720)";
    let mut harness = viewer();
    {
        let st = &mut harness.state_mut().state;
        st.warn_post(WARN);
        if let Some(v) = st.post_view.as_mut() {
            v.not_judged = PostView::header_note(None, &[WARN.to_owned(), WARN.to_owned()]);
        }
    }
    harness.run_steps(3);
    assert!(harness.query_by_label("WARNING - see Issues").is_some(), "the warning is current");
    harness.state_mut().state.doc_version += 1;
    harness.run_steps(3);
    assert!(!harness.state().state.post_warning_current(), "the Issues row goes with the edit");
    assert!(harness.query_by_label("WARNING - posted file").is_some(), "the header keeps the word for the file it shows");
    let note = harness.state().state.post_view.as_ref().and_then(|v| v.not_judged.clone());
    assert_eq!(note.as_deref(), Some(WARN), "the hover text is the warning, once");
    assert_eq!(PostView::header_note(Some("not judged".into()), &[WARN.into()]).as_deref(), Some("not judged; post script: the tool change is not at the safe height (8720)"));
    assert_eq!(PostView::header_note(None, &[]), None);
}

/// #8720: the header note of a posted file, over what a post can give it: no line and no warning,
/// a not-judged line alone, warnings alone (also the same one twice, and with the engine's words
/// round it), and both. The expected texts are written out here, not made by the function.
#[test]
fn the_header_note_of_a_posted_file_over_each_input() {
    let w = |s: &str| s.to_owned();
    let engine = format!("post engine: post script: {}Error: tool 5 is not listed (user.cps:3:9)", camcraft_app::post::engine::SCRIPT_MESSAGE_PREFIX);
    let shown = format!("{}tool 5 is not listed", camcraft_app::post::engine::SCRIPT_MESSAGE_PREFIX);
    let table: [(Option<String>, Vec<String>, Option<String>); 7] = [
        (None, vec![], None),
        (Some(w("not judged")), vec![], Some(w("not judged"))),
        (None, vec![w("one")], Some(w("one"))),
        (None, vec![w("one"), w("one")], Some(w("one"))),
        (None, vec![w("one"), w("two")], Some(w("one; two"))),
        (Some(w("not judged")), vec![w("one"), w("not judged")], Some(w("not judged; one"))),
        (None, vec![engine], Some(shown)),
    ];
    for (not_judged, warnings, want) in table {
        assert_eq!(PostView::header_note(not_judged.clone(), &warnings), want, "{not_judged:?} {warnings:?}");
    }
}
