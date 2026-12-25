//! #6384: the Classic Cut 2S separation requirement shows when the post is chosen, not at the post
//! step: a state word on the Post pane, the reason as a row of the Issues card with a link to the
//! setting. The tests drive the real Post page and the real card.
//! Gate map: covers ui::egui_app::issues_card (separation_reason, rows), ui::egui_app::pages
//! (post_section) and state::State.
//! Provenance: our own tests over our own synthetic punch and cutoff examples; no HSMWorks material.

use super::super::issues_card::open_card;
use super::super::pane_fold::H;
use super::super::{CommandKind, Harness, Queryable, ShellUi, Vec2, frame};
use crate::egui_app::issues_card::rows::{self, Fix, Level};
use crate::egui_app::issues_card::separation_reason::NEEDS_SEPARATION;
use crate::state::UiTarget;
use camcraft_app::operation::{OpParams, WireSide};
use camcraft_app::{post::options::OptionValue, posting::agie, schema::PostRef};
use egui::accesskit::Role;
use std::path::{Path, PathBuf};
use std::{fs, time::{SystemTime, UNIX_EPOCH}};

pub(super) struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A saved project made from an original Agie example script, opened in the shell with its Post
/// page up. No post is chosen and no option is set yet.
fn open(tag: &str, script_file: &str, meshes: &[&str]) -> (Fixture, H) {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("camcraft-sep-{tag}-{}-{stamp}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let fixture = Fixture(dir);
    let project = fixture.0.join("job.camproj");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/agie");
    let script = fs::read_to_string(example.join(script_file)).unwrap();
    let (operations, _) = script.split_once("cam.generate();").unwrap();
    let mut operations = operations.to_owned();
    for mesh in meshes {
        let abs = serde_json::to_string(&example.join(mesh)).unwrap();
        operations = operations.replace(&format!("\"examples/agie/{mesh}\""), &abs);
    }
    let save_as = serde_json::to_string(&project).unwrap();
    let result = camcraft_app::script::run(&format!("{operations}\ncam.save({save_as});"));
    assert!(result.ok && result.errors.is_empty(), "{:?}", result.errors);

    let mut shell = ShellUi::blank();
    let st = &mut shell.state;
    st.pending.push_back(CommandKind::OpenProjectFile(project.clone()));
    st.settle();
    assert_eq!(st.project_path.as_ref(), Some(&project), "{}", st.status);
    st.open_post_window("");
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 1100.0)).build_ui_state(frame, shell);
    h.run();
    (fixture, h)
}

pub(super) fn punch(tag: &str) -> (Fixture, H) {
    open(tag, "punch.camscript", &["punch.obj"])
}

pub(super) fn choose_classic(h: &mut H) {
    h.state_mut().state.pending.push_back(CommandKind::SelectPostNamed(agie::POST.into()));
    h.state_mut().state.settle();
    h.run();
}

fn set_separation(h: &mut H, mm: f64) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SetPostScriptOptions {
        setup: st.post_options_target(),
        post: PostRef::Named(agie::POST.into()),
        overrides: [("separationLengthMm".into(), OptionValue::Float(mm))].into(),
    });
    st.settle();
    h.run();
}

pub(super) fn word_shown(h: &H) -> bool {
    h.query_all_by_label(NEEDS_SEPARATION).count() > 0
}

pub(super) fn row_of(h: &H) -> Option<rows::IssueRow> {
    rows::collect(&h.state().state).into_iter().find(|r| matches!(r.fix, Fix::SetSeparation(_)))
}

#[test]
fn choosing_classic_2s_with_zero_separation_shows_the_word_and_its_reason_and_the_fix_clears_it() {
    let (_fixture, mut h) = punch("zero");
    // Another post is in force: nothing to say.
    assert!(!word_shown(&h), "no word before the post is chosen");
    assert!(row_of(&h).is_none(), "no row before the post is chosen");
    let before = rows::Counts::of(&h.state().state);

    // The default of the post is zero: the word shows on the pane, the reason is in the card.
    choose_classic(&mut h);
    assert!(word_shown(&h), "the Classic 2S post is chosen and the separation is zero");
    let row = row_of(&h).expect("the Issues row");
    assert_eq!(row.level, Level::Failed);
    assert_eq!(row.fix, Fix::SetSeparation(String::new()));
    assert!(row.cause.contains("separationLengthMm") && row.cause.contains("1.0 mm for this closed contour"), "{}", row.cause);
    let after = rows::Counts::of(&h.state().state);
    assert_eq!(after.failed, before.failed + 1, "the pill counts a missing separation as failed");
    assert_eq!(after.notes, before.notes, "a missing separation does not count as a note");
    assert!(after.text().contains("1 failed"), "the pill shows the stop count: {}", after.text());
    // The pane says only the word: the sentence is not on the page while the card is folded.
    assert_eq!(h.query_all_by_label_contains("closed contour").count(), 0, "no reason on the pane");
    assert_eq!(h.state().state.checks_cache.separation.len(), 1);

    // The row's fix opens the Post page, where the setting is.
    h.state_mut().state.ui_target = UiTarget::Operation("Punch1".into());
    h.run();
    open_card(&mut h);
    h.get_by_role_and_label(Role::Button, "Set separation").click();
    h.run_steps(3);
    assert_eq!(h.state().state.post_window.as_deref(), Some(""), "the fix opens the Post process window");

    // After the fix the word and the row are gone.
    set_separation(&mut h, 1.0);
    assert!(!word_shown(&h), "one millimetre is what a closed contour needs");
    assert!(row_of(&h).is_none());
    // Zero again: back. Undo of the setting is a document edit too.
    set_separation(&mut h, 0.0);
    assert!(word_shown(&h) && row_of(&h).is_some());
    // Another post: not this post's business.
    h.state_mut().state.pending.push_back(CommandKind::SelectPostBuiltin);
    h.state_mut().state.settle();
    h.run();
    assert!(!word_shown(&h) && row_of(&h).is_none(), "only the Classic 2S post has this requirement");
}

#[test]
fn a_suppressed_job_has_no_requirement() {
    let (_fixture, mut h) = punch("suppressed");
    choose_classic(&mut h);
    assert!(word_shown(&h));
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SuppressOperation { name: "Punch1".into(), suppressed: true });
    st.settle();
    h.run();
    assert!(!word_shown(&h) && row_of(&h).is_none(), "a suppressed operation is not posted");
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SuppressOperation { name: "Punch1".into(), suppressed: false });
    st.settle();
    h.run();
    assert!(word_shown(&h));
}

#[test]
fn an_open_cutoff_needs_zero_so_one_millimetre_is_the_gap_on_either_side() {
    for (tag, script, mesh) in [
        ("cutl", "cutoff-lower.camscript", "cutoff-lower.obj"),
        ("cutu", "cutoff-upper.camscript", "cutoff-upper.obj"),
    ] {
        let (_fixture, mut h) = open(tag, script, &[mesh]);
        choose_classic(&mut h);
        // The post default is zero, which an open cut accepts.
        assert!(!word_shown(&h), "{tag}: zero is right for an open cutoff");
        assert!(row_of(&h).is_none());
        set_separation(&mut h, 1.0);
        assert!(word_shown(&h), "{tag}: one millimetre is right for a closed contour only");
        let row = row_of(&h).expect("the Issues row");
        assert_eq!(row.level, Level::Failed);
        assert!(row.cause.contains("to zero for an open cutoff"), "{}", row.cause);
    }
}

pub(super) fn built(h: &H) -> usize {
    h.state().state.checks_cache.separation.built()
}

/// How many times the owned inputs were built: a frame that hits builds none.
fn inputs_built(h: &H) -> usize {
    h.state().state.checks_cache.separation.inputs_built()
}

fn set_side(h: &mut H, name: &str, side: WireSide) {
    let st = &mut h.state_mut().state;
    let e = camcraft_app::model::find_by_name(&st.world, name).expect("the operation");
    let mut params = camcraft_app::model::operation_of(&st.world, &e).expect("its definition").params;
    let OpParams::WireContour(w) = &mut params else { panic!("a Wire Contour") };
    w.side = side;
    st.pending.push_back(CommandKind::EditOperationParams { name: name.into(), params });
    st.settle();
    h.run();
}

fn suppress(h: &mut H, suppressed: bool) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SuppressOperation { name: "Punch1".into(), suppressed });
    st.settle();
    h.run();
}

#[test]
fn a_still_frame_builds_nothing_and_a_revision_bump_without_an_input_change_builds_nothing() {
    let (_fixture, mut h) = punch("still");
    choose_classic(&mut h);
    assert!(word_shown(&h));
    let (b, ib) = (built(&h), inputs_built(&h));
    for _ in 0..10 {
        h.run();
    }
    let _ = row_of(&h);
    assert_eq!(built(&h), b, "no work on idle frames");
    assert_eq!(inputs_built(&h), ib, "a hit builds no inputs: the compare is in place");
    h.state_mut().state.doc_version += 1;
    h.run_steps(3);
    let _ = row_of(&h);
    assert_eq!(built(&h), b, "a bump of the edit revision alone is no input");
    assert_eq!(inputs_built(&h), ib, "and builds no inputs either");
    assert_eq!(h.state().state.checks_cache.separation.len(), 1, "one slot, replaced, never grown");
}

#[test]
fn each_input_of_the_gap_rebuilds_it_once_when_it_changes() {
    let (_fixture, mut h) = punch("inputs");
    let b = built(&h);
    // The post choice.
    choose_classic(&mut h);
    assert_eq!(built(&h), b + 1, "post chosen");
    assert!(word_shown(&h));
    // The stored separation.
    set_separation(&mut h, 1.0);
    assert_eq!(built(&h), b + 2, "option changed");
    assert_eq!(inputs_built(&h), built(&h), "each build of the gap read its inputs once");
    assert!(!word_shown(&h));
    set_separation(&mut h, 0.0);
    assert_eq!(built(&h), b + 3, "option changed back");
    // The suppressed flag of the operation.
    suppress(&mut h, true);
    assert_eq!(built(&h), b + 4, "operation suppressed");
    assert!(!word_shown(&h));
    suppress(&mut h, false);
    assert_eq!(built(&h), b + 5, "operation unsuppressed");
    // The post again.
    h.state_mut().state.pending.push_back(CommandKind::SelectPostBuiltin);
    h.state_mut().state.settle();
    h.run();
    assert_eq!(built(&h), b + 6, "another post chosen");
    assert!(!word_shown(&h));
}

#[test]
fn the_side_and_source_of_an_operation_are_inputs_of_the_gap() {
    let (_fixture, mut h) = open("side", "cutoff-lower.camscript", &["cutoff-lower.obj"]);
    choose_classic(&mut h);
    assert!(!word_shown(&h), "an open cutoff accepts the default zero");
    let b = built(&h);
    // Left to Right stays an open cutoff: the check reads only open or closed, so nothing is built.
    let to = if wire_side(&h) == WireSide::Left { WireSide::Right } else { WireSide::Left };
    set_side(&mut h, "Cutoff1", to);
    assert_eq!(built(&h), b, "an open side to the other open side is no input");
    assert!(!word_shown(&h), "still open");
    // A die is a closed contour: zero is now the gap.
    set_side(&mut h, "Cutoff1", WireSide::Die);
    assert_eq!(built(&h), b + 1, "side changed to a closed one");
    assert!(word_shown(&h) && row_of(&h).is_some());
}

fn wire_side(h: &H) -> WireSide {
    let st = &h.state().state;
    let e = camcraft_app::model::find_by_name(&st.world, "Cutoff1").expect("the operation");
    match camcraft_app::model::operation_of(&st.world, &e).expect("its definition").params {
        OpParams::WireContour(w) => w.side,
        _ => panic!("a Wire Contour"),
    }
}

#[test]
fn the_fix_names_its_setup_and_the_implicit_setup_has_none() {
    let named = rows::IssueRow { level: Level::Failed, cause: "c".into(), fix: Fix::SetSeparation("Setup2".into()), op: None };
    let implicit = rows::IssueRow { level: Level::Failed, cause: "c".into(), fix: Fix::SetSeparation(String::new()), op: None };
    assert_eq!(named.subject(), Some("Setup2"));
    assert_eq!(implicit.subject(), None);
    assert_eq!(named.operation(), None);
    assert_ne!(named.key(), implicit.key(), "the key tells the setups apart");
}
