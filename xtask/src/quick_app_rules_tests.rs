//! #8915: a change of the commands or of the post gate runs the whole app suite and the UI lib tests.
//! Each other app change stays with the suites that its Gate maps name.
//! Provenance: the file list of #8726 and the red tests of #8897.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::plan::{Plan, Step};
use crate::quick::{self, Diff, Quick};
use crate::scan;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default()
}

fn planned(changed: &[&str]) -> Plan {
    let changed: Vec<String> = changed.iter().map(|f| (*f).to_string()).collect();
    let diff = Diff { changed: &changed, untracked: &[], hunks: &|_| Vec::new(), before: &|_| None };
    let Ok(Quick::Plan(p)) = quick::plan(&root(), &diff, false) else { panic!("{changed:?} did not plan") };
    p
}

fn step<'a>(p: &'a Plan, name: &str) -> Option<&'a Step> {
    p.steps.iter().find(|s| s.name == name)
}

/// A step that runs a whole target: nothing after `--` but the thread count.
fn whole(p: &Plan, name: &str) -> bool {
    step(p, name).is_some_and(|s| s.args.iter().skip_while(|a| *a != "--").skip(1).all(|a| a.starts_with("--test-threads")))
}

fn suites(p: &Plan) -> BTreeSet<String> {
    p.steps.iter().filter_map(|s| s.name.strip_prefix("app suites: ")).filter(|n| *n != "lib").map(str::to_string).collect()
}

fn every_suite() -> BTreeSet<String> {
    scan::binaries(&root(), "app").into_iter().collect()
}

/// The files of #8726. Its quick plan had 23 steps, and `main` was red after the merge (#8897).
const DIFF_8726: [&str; 11] = [
    "crates/app/src/commands/fixture_move.rs",
    "crates/app/src/commands/fixture_plate.rs",
    "crates/app/src/commands/mod_vise_edit.rs",
    "crates/app/src/commands/move_model.rs",
    "crates/app/src/commands/turn_places.rs",
    "crates/app/src/commands/turn_places/bodies.rs",
    "crates/app/src/commands/turn_places/holes.rs",
    "crates/app/src/commands/turn_places/pattern.rs",
    "crates/app/src/plate/mount.rs",
    "crates/app/tests/setup_align_hole_kinds.rs",
    "docs/decisions/8605-fixture-moves-carry-the-places.md",
];

/// The suites with a red test in #8897. The UI lib had one more.
const RED_8897: [&str; 6] =
    ["first_traverse", "first_traverse_table", "rotary_subplate", "rotary_subplate_standing", "fixture_turn", "fixtures"];

#[test]
fn the_diff_of_8726_runs_each_suite_that_went_red_after_its_merge() {
    let p = planned(&DIFF_8726);
    for s in RED_8897 {
        assert!(whole(&p, &format!("app suites: {s}")), "{s} is not in the plan as a whole suite");
    }
    assert!(whole(&p, "ui suites: lib"), "the red UI test is in no named reader");
    assert!(whole(&p, "app suites: lib"));
    assert_eq!(suites(&p), every_suite(), "the whole app suite");
}

/// The whole-suite step does not run ignored tests: a changed one keeps its own step with `--heavy`, and
/// its line in the record without it. The command selects no suite of this test by a Gate map.
#[test]
fn a_changed_ignored_test_stays_in_the_plan_beside_the_whole_suites() {
    let (file, name) = ("crates/app/tests/rotary_field_parity.rs", "the_parallel_kind_reads_the_radial_law");
    let text = std::fs::read_to_string(root().join(file)).expect("the suite");
    let body = 2 + text.lines().position(|l| l.starts_with(&format!("fn {name}("))).expect("the ignored test");
    let changed = ["crates/app/src/commands/theme.rs".to_string(), file.to_string()];
    let hunks = |f: &str| if f == file { vec![format!("@@ -{body} +{body} @@")] } else { Vec::new() };
    let before = |f: &str| (f == file).then(|| text.clone());
    let diff = Diff { changed: &changed, untracked: &[], hunks: &hunks, before: &before };
    for heavy in [true, false] {
        let Ok(Quick::Plan(p)) = quick::plan(&root(), &diff, heavy) else { panic!("no quick plan") };
        assert!(whole(&p, "app suites: rotary_field_parity"), "heavy {heavy}");
        let own = p.steps.iter().filter(|s| s.args.iter().any(|a| a == "--ignored") && s.args.iter().any(|a| a.ends_with(name))).count();
        assert_eq!(own, usize::from(heavy), "heavy {heavy}: the step of the ignored test");
        let line = p.notes.iter().find(|n| n.contains(name)).expect("the line of the ignored test");
        assert_eq!(line.contains("skipped"), !heavy, "{line}");
    }
}

/// The rule alone, without the Gate maps: a whole plan takes seconds.
fn ruled(file: &str) -> super::Picks {
    let mut p = super::Picks::default();
    super::map(&root(), &[file.to_string()], &mut p);
    p
}

#[test]
fn one_file_of_the_commands_or_of_the_post_gate_is_sufficient() {
    // The last one is not in the tree: a deleted rule is a changed rule.
    for f in ["crates/app/src/commands/mod.rs", "crates/app/src/posting.rs", "crates/app/src/posting_mounts.rs", "crates/app/src/post_run.rs", "crates/app/src/commands/gone.rs"] {
        let p = ruled(f);
        assert_eq!(p.whole, every_suite().iter().map(|s| format!("app:{s}")).collect(), "{f}");
        assert_eq!(p.libs, BTreeSet::from(["app".to_string(), "ui".to_string()]), "{f}");
    }
}

#[test]
fn an_app_change_beside_them_stays_small() {
    for f in ["crates/app/src/operation/stamp_salts.rs", "crates/app/src/commands_note.md", "crates/app/tests/posting.rs", "crates/post/src/post/engine.rs"] {
        let p = ruled(f);
        assert!(p.whole.is_empty() && p.libs.is_empty() && p.why.is_empty(), "{f}");
    }
    // The file of #8726 that is no command, through the whole plan.
    let p = planned(&["crates/app/src/plate/mount.rs"]);
    let got = suites(&p);
    assert!(!got.is_empty() && got.len() < every_suite().len() / 2, "{} suites", got.len());
    assert!(step(&p, "ui suites: lib").is_none(), "the whole UI lib suite");
}
