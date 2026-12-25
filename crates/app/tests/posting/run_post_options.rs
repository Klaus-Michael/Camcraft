//! #6896 (review of PR #7333): the one post orchestration
//! (`post_run::run_post`) with a named post keeps the per-run script
//! option overrides (`--post-option`, `cam.post` `options`; #258) on both
//! writers, per operation and per mount, and names the stored options of
//! another post that it leaves unapplied (#2190). Provenance: our own
//! regression of the review of PR #7333; no vendor material consulted.

use super::*;
use camcraft_app::commands::SetPostScriptOptions;
use camcraft_app::post::options::OptionValue;
use camcraft_app::post_run::{run_post, PostTarget};
use std::collections::BTreeMap;

/// The lines of a program that carry a sequence number (`N10 ...`).
fn numbered_lines(program: &str) -> usize {
    program
        .lines()
        .filter(|l| l.strip_prefix('N').and_then(|r| r.chars().next()).is_some_and(|c| c.is_ascii_digit()))
        .count()
}

/// Asserts the warning of a named Haas post over stored Fanuc options.
fn names_the_unapplied_fanuc_options(warning: Option<&str>) {
    let warn = warning.unwrap_or("");
    assert!(
        warn.contains("not applied") && warn.contains("Fanuc") && warn.contains("safeRetract"),
        "the stored Fanuc options are named as unapplied: {warning:?}"
    );
}

#[test]
fn a_named_post_keeps_the_per_run_options_on_both_writers_and_names_what_it_leaves() {
    let (world, mut h) = two_faces(["Face1", "Face2"]);
    let fanuc = BTreeMap::from([("safeRetract".to_owned(), OptionValue::Str("G53".into()))]);
    h.execute(&world, SetPostScriptOptions::for_post(&world, &PostRef::Builtin, fanuc).expect("Fanuc options"));
    let haas = posting::resolve_cps("Haas").expect("the Haas post");
    // Haas numbers no block by default; the per-run override numbers each.
    let extra = BTreeMap::from([("showSequenceNumbers".to_owned(), OptionValue::Str("every-block".into()))]);

    // Per operation: the same named post, without and with the override.
    let (plain, over) = (folder("opt-plain"), folder("opt-over"));
    let base = run_post(&world, PostTarget::PerOp { dir: &plain, program: "job" }, Some(&haas), None)
        .expect("per-op Haas post");
    names_the_unapplied_fanuc_options(base.warning.as_deref());
    let base = base.files.into_per_op().expect("per-op files");
    assert_eq!(base.len(), 2, "one file per operation");
    assert!(base.iter().all(|f| numbered_lines(&f.posted.program) == 0), "no override, no sequence numbers");
    let run = run_post(&world, PostTarget::PerOp { dir: &over, program: "job" }, Some(&haas), Some(&extra))
        .expect("per-op Haas post with the override");
    names_the_unapplied_fanuc_options(run.warning.as_deref());
    let got = run.files.into_per_op().expect("per-op files");
    assert_eq!(listing(&over), listing(&plain), "the override changes no file name");
    for f in &got {
        assert!(numbered_lines(&f.posted.program) > 0, "the override reaches {}: {}", f.op, f.posted.program);
    }

    // Per mount: one setup, one mount, one file at exactly the path.
    let mounts = folder("opt-mounts");
    let base = run_post(&world, PostTarget::Mounts(&mounts.join("plain.nc")), Some(&haas), None)
        .expect("mount Haas post");
    names_the_unapplied_fanuc_options(base.warning.as_deref());
    let base = base.files.into_mounts().expect("mount files");
    assert_eq!(numbered_lines(&base[0].posted.program), 0, "no override, no sequence numbers");
    let run = run_post(&world, PostTarget::Mounts(&mounts.join("over.nc")), Some(&haas), Some(&extra))
        .expect("mount Haas post with the override");
    names_the_unapplied_fanuc_options(run.warning.as_deref());
    let got = run.files.into_mounts().expect("mount files");
    assert_eq!(got.len(), 1, "one mount");
    assert!(numbered_lines(&got[0].posted.program) > 0, "the override reaches the mount: {}", got[0].posted.program);
    for dir in [plain, over, mounts] {
        let _ = std::fs::remove_dir_all(&dir);
    }
}
