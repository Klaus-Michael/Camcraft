//! The shell rules of a cut (#5684): runs the three script tests of `.github/scripts/` and pins what
//! the two workflows must not do again.
//! Provenance: our own release law (AGENTS.md "Split point", "No cut freeze", "Tested branch tip").

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn passes(script: &str) {
    let out = Command::new("bash")
        .arg(root().join(script))
        .output()
        .expect("bash");
    assert!(
        out.status.success(),
        "{script}:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).expect(path)
}

#[test]
fn a_release_branch_is_a_split_point_plus_release_commits_and_copied_fixes() {
    passes(".github/scripts/test-cut-branch-check.sh");
}

#[test]
fn a_cut_in_progress_never_skips_the_post_merge_gate() {
    passes(".github/scripts/test-post-merge-skip.sh");
    assert!(!read(".github/scripts/post-merge-skip.sh").contains("cut.yml"));
}

// #8196. Linux only: the script uses `flock`, which macOS does not supply.
#[cfg(target_os = "linux")]
#[test]
fn a_green_report_closes_only_the_red_issue_that_it_contains() {
    passes(".github/scripts/test-post-merge-report.sh");
}

#[test]
fn the_tag_stage_refuses_a_tip_without_a_counted_clean_review() {
    passes(".github/scripts/test-cut-review-check.sh");
}

#[test]
fn the_tag_stage_tags_the_gated_tip_and_marks_the_split_point() {
    let cut = read(".github/workflows/cut.yml");
    let tag = cut.split("\n  tag:\n").nth(1).expect("tag job");
    assert!(tag.contains("git tag -a \"v$VERSION\" -m \"CamCraft $VERSION\" \"$tip\""));
    assert!(tag.contains("git tag -a \"split/v$VERSION\""));
    assert!(tag.contains("git push --atomic origin"));
    assert!(tag.contains("cut-branch-check.sh \"$tip\" origin/main"));
    // The head of main is not read: main keeps merging during the cut.
    assert!(!tag.contains("git rev-parse HEAD") && !tag.contains("^2"));
    // The release PR must have the gated tip as its head.
    assert!(tag.contains("pull-requests: read"));
    assert!(tag
        .contains("gh pr list -R \"$REPO\" --state open --base main --head \"release/v$VERSION\""));
    assert!(tag.contains("if [ \"$pr_head\" != \"$tip\" ]; then"));
    // ... and a counted clean review of that tip, read before the tag (#5727).
    let review = "bash .github/scripts/cut-review-check.sh \"$REPO\" \"$pr_number\" \"$tip\"";
    let (at_review, at_tag) = (tag.find(review), tag.find("git tag -a"));
    assert!(at_review.is_some() && at_review < at_tag);
    // The marker must not start the release build.
    assert!(read(".github/workflows/release.yml").contains("tags: ['v[0-9]+.[0-9]+.0']"));
}
