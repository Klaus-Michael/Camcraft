//! Pins the named readers of the quick plan (#8427) against the real tree: a diff like #8233 and one like
//! #6435 run the UI tests that failed there, and one like #8455 runs the Gate map pin.
//! Provenance: our own build law (AGENTS.md "Test the change, not everything"); the Rust Reference's
//! module-file rules.

use std::path::{Path, PathBuf};

use crate::plan::{Plan, Step};
use crate::quick::{self, Diff, Quick};
use crate::ui_readers::{self, AREAS, GATE_MAP_PIN, GATE_MAPS, UI};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default()
}

fn own(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| (*s).to_string()).collect()
}

/// The steps that `changed` adds to a plan with the steps `have`, against the real tree. A whole
/// `quick::plan` of the real tree reads each suite (minutes in debug); one fixture test runs it.
fn added(changed: &[&str], have: &[&str]) -> Plan {
    let mut p = Plan::default();
    p.steps.extend(have.iter().map(|n| Step::new(*n, &["test"], "")));
    p.steps.push(Step::new("clippy -D warnings", &["clippy"], ""));
    ui_readers::add(&root(), &mut p, &own(changed));
    p
}

fn named<'a>(p: &'a Plan, name: &str) -> Vec<&'a Step> {
    p.steps.iter().filter(|s| s.name == name).collect()
}

/// True when the one step of the UI readers runs the test `path`, by libtest's rule.
fn runs(p: &Plan, path: &str) -> bool {
    let steps = named(p, UI);
    let [s] = steps.as_slice() else { return false };
    let split = s.args.iter().position(|a| a == "--").expect("libtest arguments");
    assert!(s.args[..split].iter().any(|a| a == "--lib"), "{:?}", s.args);
    s.args[split + 1..].iter().filter(|a| !a.starts_with('-')).any(|f| path.contains(f.as_str()))
}

const V2_MARK: &str = "egui_app::tests::v2_mark::a_project_saved_with_a_v2_path_shows_the_mark_after_it_is_opened";

/// #8233 changed only `crates/app`, and #8422 was the red main.
#[test]
fn an_app_change_runs_the_v2_mark_test_that_went_red() {
    let p = added(
        &[
            "crates/app/src/operation/generate/v2.rs",
            "crates/app/src/operation/planner_choice.rs",
            "crates/app/src/operation/stamp.rs",
            "crates/app/src/posting.rs",
            "crates/app/tests/view_prefs/planner_compare_stamp.rs",
            "docs/decisions/8181-planner-stamp.md",
        ],
        &[],
    );
    assert!(runs(&p, V2_MARK), "{:?}", p.notes);
    // The stamp alone selects it too: the reader does not hang on the posting files of that diff.
    assert!(runs(&added(&["crates/app/src/operation/stamp.rs"], &[]), V2_MARK));
}

/// #6435 added a built-in post: the script, and its row in the list of `posting.rs`.
#[test]
fn a_new_built_in_post_runs_the_post_pick_tests() {
    let test = "egui_app::post_pick::tests::every_builtin_post_has_a_spec_and_no_machine_shows_all_naturally_sorted";
    for diff in [
        &["assets/posts/fanuc.cps", "crates/app/src/posting.rs"][..],
        &["assets/posts/fanuc.cps"],
        &["crates/app/src/posting_files.rs"],
    ] {
        assert!(runs(&added(diff, &[]), test), "{diff:?}");
    }
}

/// #8455 added an app test file without a Gate map: green in quick, red in batch.
#[test]
fn a_change_below_the_app_tests_runs_the_gate_map_pin() {
    for f in ["crates/app/tests/stock_corner_left_cmd.rs", "crates/app/tests/roots/files_s.rs"] {
        let p = added(&[f], &[]);
        let steps = named(&p, GATE_MAPS);
        assert_eq!(steps.len(), 1, "{f}: {:?}", p.notes);
        let args = &steps[0].args;
        assert!(args.windows(2).any(|w| w == ["-p", "xtask"]) && args.ends_with(&own(&["--exact", GATE_MAP_PIN])), "{args:?}");
    }
    // An exact name that matches nothing passes with 0 tests: the pin must exist.
    let name = GATE_MAP_PIN.rsplit("::").next().unwrap_or_default();
    let text = std::fs::read_to_string(root().join("xtask/src/gate_maps_tests.rs")).expect("gate map tests");
    assert!(text.contains(&format!("#[test]\nfn {name}()")), "{name} is not a test of gate_maps_tests.rs");
    // The whole xtask suite holds the pin: it does not run twice.
    assert!(named(&added(&["crates/app/tests/operations.rs"], &["xtask unit tests"]), GATE_MAPS).is_empty());
}

#[test]
fn the_readers_run_one_time_and_only_for_their_area() {
    for f in ["docs/decisions/README.md", "assets/posts/AGENTS.md", "crates/post/src/post/engine.rs"] {
        assert_eq!(added(&[f], &[]).steps.len(), 1, "{f}");
    }
    // A post alone runs the readers of the posts, not those of the app state.
    assert!(!runs(&added(&["assets/posts/fanuc.cps"], &[]), V2_MARK));
    // The whole UI lib suite holds the readers.
    assert!(named(&added(&["crates/app/src/operation/stamp.rs"], &["ui suites: lib"]), UI).is_empty());
    // The lint stays last.
    let p = added(&["crates/app/src/operation/stamp.rs"], &["app suites: lib"]);
    assert_eq!(p.steps.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["app suites: lib", UI, "clippy -D warnings"]);
}

struct Tree(PathBuf);

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The quick plan itself has the steps, on a small tree with an added app test file.
#[test]
fn the_quick_plan_holds_the_readers_and_the_pin() {
    let tree = Tree(std::env::temp_dir().join(format!("xtask-ui-readers-{}", std::process::id())));
    for (file, text) in [
        ("crates/app/src/operation/stamp.rs", "pub fn s() {}\n"),
        ("crates/app/tests/new_suite.rs", "#[test]\nfn t() {}\n"),
        ("crates/ui/src/lib.rs", "\n"),
        ("xtask/src/gate_maps_tests.rs", "\n"),
    ] {
        let p = tree.0.join(file);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("fixture directory");
        std::fs::write(p, text).expect("fixture file");
    }
    let changed = own(&["crates/app/src/operation/stamp.rs", "crates/app/tests/new_suite.rs"]);
    let untracked = own(&["crates/app/tests/new_suite.rs"]);
    let hunks = |_: &str| -> Vec<String> { Vec::new() };
    let diff = Diff { changed: &changed, untracked: &untracked, hunks: &hunks, before: &|_| None };
    let Ok(Quick::Plan(p)) = quick::plan(&tree.0, &diff, false) else { panic!("no quick plan") };
    let names: Vec<&str> = p.steps.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["app build (--no-run)", "app suites: lib", "app suites: new_suite", UI, GATE_MAPS, "clippy -D warnings"]);
    assert!(runs(&p, V2_MARK));
    let lint = p.steps.iter().find(|s| s.name == "clippy -D warnings").expect("lint");
    assert!(!lint.args.iter().any(|a| a == "camcraft-ui"), "the diff does not touch the UI: {:?}", lint.args);
}

/// The file of module `path` below `crates/ui/src`: the declaration `mod <name>;` in the parent file,
/// with its `#[path]` when it has one.
fn module_file(path: &str) -> Result<PathBuf, String> {
    let mut file = root().join("crates/ui/src/lib.rs");
    for name in path.split("::") {
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{path}: {}: {e}", file.display()))?;
        let decl = crate::scan::re(&format!(r#"(?:#\[path\s*=\s*"([^"]+)"\]\s*)?(?:pub(?:\([^)]*\))?\s+)?\bmod\s+{name}\s*;"#))?;
        let c = decl.captures(&text).ok_or_else(|| format!("{path}: no `mod {name};` in {}", file.display()))?;
        let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        file = if let Some(p) = c.get(1) {
            dir.join(p.as_str())
        } else {
            let base = if ["lib", "mod"].contains(&stem.as_str()) { dir } else { dir.join(stem) };
            let flat = base.join(format!("{name}.rs"));
            if flat.is_file() { flat } else { base.join(name).join("mod.rs") }
        };
    }
    Ok(file)
}

/// A filter that matches nothing passes with 0 tests, so a renamed module must fail here.
#[test]
fn each_reader_is_a_real_ui_test_module() {
    let mut lost = Vec::new();
    for m in AREAS.iter().flat_map(|a| a.readers) {
        match module_file(m).and_then(|f| std::fs::read_to_string(&f).map_err(|e| format!("{m}: {}: {e}", f.display()))) {
            Ok(text) if text.contains("#[test]") => {}
            Ok(_) => lost.push(format!("{m}: no #[test]")),
            Err(e) => lost.push(e),
        }
    }
    assert!(lost.is_empty(), "fix the module path in ui_readers::AREAS: {lost:#?}");
    assert!(module_file("egui_app::tests::no_such_module").is_err(), "the reader of the module tree is not vacuous");
}
