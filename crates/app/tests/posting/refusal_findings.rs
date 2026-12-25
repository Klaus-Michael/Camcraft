//! #5859 I3: a refused post gives the window its findings as data. Each
//! entry point that the window posts through (one file, one file per setup,
//! one per operation, the post job and the unwritten post) carries every
//! warning of the engine with its operation, kind, move and measurements,
//! and refuses with the reason that `posting` gives.
//! Provenance: our own gate contract; the model and scripts are written here.

use super::*;
use camcraft_app::commands::{CreateSetup, SetPostOptions};
use camcraft_app::document_copy::Staged;
use camcraft_app::operation::finding_of;
use camcraft_app::post_run::{run_post, PostTarget};
use camcraft_app::posting::job::{self, Checked, PostRequest};
use camcraft_app::posting::{refusal, Refusal};
use camcraft_app::schema::{BetweenSetups, PostOptions};

/// Two holder hits that differ only in what they measured, and a hit that
/// names its spot.
const HITS: [Warning; 3] = [
    Warning::HolderHit { at: 3, part: false, short_mm: 1.0 / 3.0 },
    Warning::HolderHit { at: 3, part: false, short_mm: 0.333_4 },
    Warning::ShankHit { at: 5, part: true, point: Some([0.1, -2.0, 1.0 / 7.0]), short_mm: 0.2 },
];

/// The reason and the data of `refused`: `hits` of `op`, one for each count.
fn assert_hits(refused: &Refusal, reason: &str, op: &str, hits: &[Warning]) {
    assert_eq!(refused.reason, reason);
    assert!(reason.contains(&format!("{} warning(s): ", refused.findings.len())), "one finding for each counted warning: {reason}");
    let read: Vec<_> = refused.findings.iter().map(|f| finding_of(f).expect("a finding of the verifier")).collect();
    assert_eq!(read, hits.iter().map(|w| (op, *w)).collect::<Vec<_>>());
}

fn checked(world: &World, request: PostRequest) -> Refusal {
    let staged = Staged::of(world).unwrap_or_else(|e| panic!("not copyable: {e}"));
    match job::check(staged, request, None) {
        Checked::Refused(why) => why,
        other => panic!("the warnings hold the post: {other:?}"),
    }
}

#[test]
fn each_post_of_the_window_carries_the_findings_of_its_refusal() {
    let (world, _) = two_contours("carry", LINEAR_CPS);
    hold(&world, HOSTILE, &HITS);
    let path = tmp_nc("carry");
    let whole = posting::post_mounts(&world, &path).expect_err("refused");

    assert_hits(&refusal::post_mounts(&world, &path).expect_err("refused"), &whole, HOSTILE, &HITS);
    // Through the one orchestration (`run_post`): its window arms keep the findings.
    assert_hits(&run_post(&world, PostTarget::Mounts(&path), None, None).expect_err("refused"), &whole, HOSTILE, &HITS);
    assert_hits(&refusal::post_setup_unwritten(&world).expect_err("refused"), &whole, HOSTILE, &HITS);
    assert_hits(&checked(&world, PostRequest::Program(path.clone())), &whole, HOSTILE, &HITS);
    assert!(!path.exists(), "a refused post writes nothing");

    let dir = tempfile::tempdir().expect("temp dir");
    let each = posting::post_per_op(&world, dir.path(), "prog").expect_err("refused");
    assert_hits(&refusal::post_per_op(&world, dir.path(), "prog").expect_err("refused"), &each, HOSTILE, &HITS);
    let target = PostTarget::PerOp { dir: dir.path(), program: "prog" };
    assert_hits(&run_post(&world, target, None, None).expect_err("refused"), &each, HOSTILE, &HITS);
    let request = PostRequest::PerOp { dir: dir.path().to_path_buf(), program: "prog".into() };
    assert_hits(&checked(&world, request), &each, HOSTILE, &HITS);
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0, "a refused post writes nothing");
}

#[test]
fn a_post_of_one_file_per_setup_carries_the_findings_of_the_setup_it_names() {
    let (world, _) = two_contours("mounts", LINEAR_CPS);
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1 takes the operations"));
    history.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    let third = CreateOperation::new(&world, "Third", "EM-0600-4FL", SrcRef::Entity("part".into()), contour_params());
    history.execute(&world, third.expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "Third").expect("generate"));
    let split = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&world) };
    history.execute(&world, SetPostOptions::new(&world, split).expect("one file per setup"));
    hold(&world, "Third", &HITS);

    let path = tmp_nc("carry-mounts");
    let refused = refusal::post_mounts(&world, &path).expect_err("refused");
    let reason = posting::post_mounts(&world, &path).expect_err("refused");
    assert_hits(&refused, &reason, "Third", &HITS);
    assert!(!reason.starts_with("post blocked - 3 "), "the refusal names the setup's file: {reason}");
}

#[test]
fn a_refusal_that_no_warning_made_has_no_findings_and_a_script_warning_no_data() {
    let (world, _) = two_contours("gate", LINEAR_CPS);
    let dir = std::env::temp_dir().join("camcraft-no-such-folder-5859");
    let refused = refusal::post_per_op(&world, &dir, "prog").expect_err("no folder");
    assert_eq!(refused, Refusal::from(format!("{} is not a folder", dir.display())));

    let cps = format!("{LINEAR_CPS}function onClose() {{ message(\"{SCRIPT}\"); }}\n");
    let (world, _) = two_contours("carry-script", &cps);
    let refused = refusal::post_setup_unwritten(&world).expect_err("the script holds the post");
    // #8341: marked as the reason marks it.
    assert_eq!(refused.findings, [format!("[script message] {SCRIPT}").into()]);
    assert_eq!(finding_of(&refused.findings[0]), None, "a script's warning is its text");
}
