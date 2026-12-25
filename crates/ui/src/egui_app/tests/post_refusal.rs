//! #265 in the shell: a refused post's reason stays on screen after the
//! status moves on. #5955: it is a kit toast over the view with no lifetime
//! and no close, its Details are the kit's Confirm notice with OK, and its
//! whole text is in the Issues card. A viewport click writes the status,
//! never the refusal. The refusal goes when a later post succeeds or the
//! document is switched; an edit only adds a note that the document has
//! changed since.
//! Provenance: our own tests over our own shell; no HSMWorks material
//! involved.

use super::*;
use egui_kittest::kittest::NodeT;
use crate::egui_app::post_refusal::{CHANGED_NOTE, TITLE};
use crate::egui_app::view_notices::{DETAILS, STATUS_SECONDS};

#[path = "post_refusal/post_hold_job.rs"]
mod post_hold_job;
#[path = "post_refusal/findings.rs"]
mod findings;
#[path = "post_refusal/post_job.rs"]
mod post_job;
#[path = "post_refusal/post_job_progress.rs"]
mod post_job_progress;
#[path = "post_refusal/post_job_shots.rs"]
mod post_job_shots;

/// The Details notice's line under the findings, for `file`.
fn nothing_written(file: &str) -> String {
    format!("Nothing was written to {file}; a program already there is unchanged.")
}

/// The refusal toast's painted words and where, while it shows.
fn toast(h: &Harness<'static, ShellUi>) -> Option<(String, egui::Pos2)> {
    super::structural::painted(h).into_iter().find(|(t, _)| t.starts_with(&format!("{TITLE}: ")))
}

/// Open the Details notice from the toast.
fn open_details(h: &mut Harness<'static, ShellUi>) {
    h.get_by_label(DETAILS).click();
    h.run();
}

fn program_path(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft-refusal-{tag}-{}.nc", std::process::id()))
}

/// Post the seed as shipped. Its contour takes the full block height,
/// and plunging that rim beside 30 mm of uncut wall is a shank hit, so
/// the gate refuses it (the M1.7b test at the head of `tests.rs`).
/// Returns the reason the status line gave.
fn post_the_seed(h: &mut Harness<'static, ShellUi>, path: &std::path::Path) -> String {
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::PostProgramFile(path.to_path_buf()));
    h.run();
    let st = &h.state().state;
    // #6185: the status line is the word and one clause; the reason is the window's.
    assert_eq!(st.status, "Post refused (nothing was written)", "{}", st.status);
    st.post_refusal.as_ref().unwrap_or_else(|| panic!("the seed's post is refused (status: {})", st.status)).reason.clone()
}

/// Re-cut the seed's contour as a 0.5 mm top skim and regenerate it:
/// legal geometry the gate posts. Both go through the command queue, so
/// the document version moves the way a user's edit moves it.
pub(super) fn make_the_seed_postable(h: &mut Harness<'static, ShellUi>) {
    let mut skim = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
        model::operation_of(&st.world, &e)
            .expect("op")
            .params
            .clone()
    };
    if let OpParams::Contour { bottom_z, .. } = &mut skim {
        *bottom_z = Height::fixed(29.5);
    }
    let pending = &mut h.state_mut().state.pending;
    pending.push_back(CommandKind::EditOperationParams {
        name: "Contour1".into(),
        params: skim,
    });
    pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.run();
}

#[test]
fn a_refused_post_groups_92_findings_below_the_cause_and_fix() {
    let mut harness = shell_harness();
    let path = program_path("grouped");
    let reason = post_the_seed(&mut harness, &path);
    harness.run();
    assert!(
        reason.starts_with("post blocked - 92 warning(s): "),
        "{reason}"
    );

    let (words, _) = toast(&harness).expect("a refused post shows its toast");
    assert!(
        words.starts_with("Post refused: Contour1: the 15 mm flute is too short for a cut 32 mm below the stock top. Nothing was written to "),
        "the toast names the cause and that nothing was written: {words}"
    );
    open_details(&mut harness);
    let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    assert!(harness.query_by_label(&nothing_written(&file)).is_some(), "the notice says nothing was written");
    let labels: Vec<_> = harness
        .root()
        .children_recursive()
        .filter_map(|node| {
            let node = node.accesskit_node();
            if node.role() == egui::accesskit::Role::Label {
                node.value()
            } else {
                node.label()
            }
        })
        .collect();
    let cause = labels
        .iter()
        .position(|label| {
            label == "Contour1: the 15 mm flute is too short for a cut 32 mm below the stock top."
        })
        .expect("the reported flute reach explains the attributed collision");
    let fix = labels
        .iter()
        .position(|label| label == "Use a tool with a longer flute.")
        .expect("one fix");
    let shank = labels
        .iter()
        .position(|label| {
            label == "Contour1: shank/holder collides with the part or an island on moves 48-58, 63-73, 78-88, 93-103 (44 moves, 88 findings)"
        })
        .expect("the repeated shank hits show the four exact ranges and both counts");
    let rapid = labels
        .iter()
        .position(|label| {
            label == "Contour1: tool meets the part on rapid move 59 — moves 59, 74, 89, 104 (4 moves)"
        })
        .expect("the four rapid moves are grouped separately");
    assert!(
        cause < fix && fix < shank && fix < rapid,
        "the cause and fix come before both groups"
    );
    assert_eq!(
        labels
            .iter()
            .filter(|label| label.starts_with("Contour1:"))
            .count(),
        3,
        "the notice shows one cause and two groups: {labels:?}"
    );
    assert!(
        harness.query_by_label(&reason).is_none(),
        "the long report starts folded"
    );

    harness.get_by_label("Gate report").click();
    harness.run();
    assert!(
        harness.query_by_label(&reason).is_some(),
        "the notice keeps the exact gate report"
    );
    assert!(
        harness.query_by_label("Copy").is_some(),
        "the full report is copyable"
    );
    // OK ends the notice, never the refusal.
    harness.get_by_label("OK").click();
    harness.run();
    assert!(harness.query_by_label("Gate report").is_none(), "OK closes the notice");
    assert!(harness.state().state.post_refusal.is_some(), "the refusal stands");
    assert!(toast(&harness).is_some(), "and its toast");
}

#[test]
fn a_refused_posts_reason_survives_a_viewport_click() {
    let mut harness = shell_harness();
    let path = program_path("click");
    let _ = std::fs::remove_file(&path);
    let reason = post_the_seed(&mut harness, &path);
    harness.run();
    let (_, at) = toast(&harness).expect("a refused post shows its toast");

    // Click the part of the viewport away from the toast (bottom right).
    let ([left, top], [right, bottom]) = harness.state().state.viewport_rect;
    let view =
        egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom)).shrink(24.0);
    let click = [view.left_center(), view.center_top()]
        .into_iter()
        .find(|p| (p.y - at.y).abs() > 60.0)
        .expect("the viewport has an exposed edge");
    click_viewport(&mut harness, click);
    let status = harness.state().state.status.clone();
    assert!(
        !status.contains("Post refused"),
        "the click reached the viewport and wrote the status line (status: {status})"
    );
    assert!(toast(&harness).is_some(), "the toast outlives the status");
    open_details(&mut harness);
    harness.get_by_label("Gate report").click();
    harness.run();
    assert!(
        harness.query_by_label(&reason).is_some(),
        "the reason outlives the status: {reason}"
    );
    assert!(
        harness.query_by_label(CHANGED_NOTE).is_none(),
        "a pick is not an edit"
    );
    assert!(!path.exists(), "a refused post writes nothing");
}

#[test]
fn an_edit_after_the_refusal_notes_it_and_a_successful_post_retires_it() {
    let mut harness = shell_harness();
    let path = program_path("retire");
    let _ = std::fs::remove_file(&path);
    let reason = post_the_seed(&mut harness, &path);

    make_the_seed_postable(&mut harness);
    harness.run();
    let refusal = harness
        .state()
        .state
        .post_refusal
        .as_ref()
        .expect("an edit keeps the refusal");
    assert_eq!(
        refusal.reason, reason,
        "an edit keeps the original gate report"
    );
    let (words, _) = toast(&harness).expect("the toast stays after an edit");
    assert!(words.ends_with("The document has changed since."), "the toast says it may no longer hold: {words}");
    open_details(&mut harness);
    assert!(
        harness.query_by_label(CHANGED_NOTE).is_some(),
        "and so does its notice"
    );
    harness.get_by_label("OK").click();
    harness.run();

    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::PostProgramFile(path.clone()));
    harness.run();
    let st = &harness.state().state;
    assert!(
        st.status.starts_with("posted"),
        "the skim posts (status: {})",
        st.status
    );
    assert!(
        st.post_refusal.is_none(),
        "a program went out: the refusal is retired"
    );
    assert!(toast(&harness).is_none(), "and its toast is gone");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_refusal_toast_has_no_close_and_never_times_out() {
    let mut harness = shell_harness();
    let path = program_path("close");
    post_the_seed(&mut harness, &path);
    harness.run();
    let (_, at) = toast(&harness).expect("a refused post shows its toast");
    // No close on the refusal's toast: no button level with its words at
    // its right end (the status toast's close is above it).
    let closes = harness
        .query_all_by_role(egui::accesskit::Role::Button)
        .filter(|n| n.rect().center().x > at.x + 40.0 && (n.rect().center().y - at.y).abs() < 10.0)
        .count();
    assert_eq!(closes, 0, "the refusal's toast has no close");
    // Long past a status toast's lifetime it still shows.
    let steps = (STATUS_SECONDS * 4.0 * 3.0) as usize;
    harness.run_steps(steps);
    assert!(toast(&harness).is_some(), "a refusal never times out");
    assert!(harness.state().state.post_refusal.is_some(), "the refusal stands");
}

#[test]
fn a_new_document_retires_the_refusal() {
    let mut harness = shell_harness();
    let path = program_path("new");
    post_the_seed(&mut harness, &path);
    assert!(
        harness.state().state.post_refusal.is_some(),
        "the refusal is kept"
    );
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::NewDocument);
    // The seed is unsaved: New waits for the prompt's answer (#107).
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::ResolveUnsaved(
            crate::unsaved::UnsavedChoice::DontSave,
        ));
    harness.run();
    assert!(
        harness.state().state.post_refusal.is_none(),
        "a refusal is about the old document's program, never the new one's"
    );
    assert!(toast(&harness).is_none(), "and its toast is gone");
}

#[test]
fn the_refusal_toast_cuts_a_long_cause_at_its_limit_and_not_before() {
    use crate::egui_app::post_refusal::{PostRefusal, TOAST_CAUSE_CHARS};
    let h = shell_harness();
    let st = &h.state().state;
    let whole = "c".repeat(TOAST_CAUSE_CHARS);
    let r = PostRefusal::new(st, std::path::PathBuf::from("out.nc"), whole.clone());
    assert_eq!(r.toast_text(st.doc_version), format!("{TITLE}: {whole}. Nothing was written to out.nc."), "a cause of the limit shows whole");
    let r = PostRefusal::new(st, std::path::PathBuf::from("out.nc"), format!("{whole}d"));
    assert_eq!(r.toast_text(st.doc_version), format!("{TITLE}: {whole}\u{2026}. Nothing was written to out.nc."), "one more character is cut");
}

#[test]
fn a_refused_per_operation_post_has_its_toast_and_issues_row() {
    let mut harness = shell_harness();
    harness.run();
    let dir = std::env::temp_dir().join(format!("camcraft-refusal-perop-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    harness.state_mut().state.pending.push_back(CommandKind::PostProgramFolder(dir.clone()));
    harness.run();
    let st = &harness.state().state;
    assert_eq!(*st.status, "Post refused (nothing was written)", "the seed's per-operation post is refused: {}", st.status);
    let refusal = st.post_refusal.as_ref().expect("a per-operation refusal stands as the whole post's does");
    assert_eq!(refusal.path, dir);
    let (words, _) = toast(&harness).expect("its toast shows");
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    assert!(words.contains(&format!("Nothing was written to {name}.")), "{words}");
    let rows = crate::egui_app::issues_card::rows::collect(&harness.state().state);
    assert!(rows.iter().any(|r| r.cause.starts_with("Post refused: ")), "and its Issues row: {rows:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
