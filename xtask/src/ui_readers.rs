//! Quick tier: the named tests that read an area without being in it (#8427). A change in
//! `crates/app/src/` or of a built-in post runs the UI lib tests that read the area, and a change below
//! `crates/app/tests/` runs the xtask Gate map pin. The full `ui suites: lib` step takes 7 to 15
//! minutes, so quick names the readers and batch keeps the full step. A change of the commands or of the
//! post gate runs the full step in quick too (#8915, `quick_app_rules`).
//! Provenance: our own build law (AGENTS.md "Test the change, not everything"); the red main #8422 (from
//! #8233), the trial merge of #6435 and the batch failure of #8455; libtest's CLI (a test runs when its
//! path contains one of the filters).

use std::path::Path;

use crate::plan::{J, Plan, Step, T, pkg};

/// The step of the UI readers; it runs in one process, whatever areas the diff touches.
pub const UI: &str = "ui lib (named readers)";
/// The step of the Gate map pin.
pub const GATE_MAPS: &str = "xtask gate map pin";
/// The test that fails for an app suite without a Gate map, or with a map that names a moved module. The
/// rest of its module plans real diffs and takes minutes, so batch and `xtask unit tests` keep it.
pub const GATE_MAP_PIN: &str = "gate_maps_tests::no_gate_map_names_a_moved_module_as_app";

/// An area of the repository and the UI lib test modules that read it.
pub struct Area {
    pub name: &'static str,
    /// True for a changed path (`/`-separated, relative to the root) of the area.
    pub holds: fn(&str) -> bool,
    /// Module paths of `camcraft-ui`'s lib tests. `ui_readers_tests` fails when one does not exist.
    pub readers: &'static [&'static str],
}

fn app_source(f: &str) -> bool {
    f.starts_with("crates/app/src/")
}

/// The post scripts, and the app files that hold the list of the built-in posts.
fn posts(f: &str) -> bool {
    (f.starts_with("assets/posts/") && f.ends_with(".cps")) || f.starts_with("crates/app/src/posting")
}

/// The areas. A test that reads one of them and is not here is found by batch only: add its module.
pub const AREAS: [Area; 2] = [
    // The state that app computes (stamp, planner choice, status, post hold) as the UI words, marks and chips.
    Area {
        name: "crates/app/src",
        holds: app_source,
        readers: &[
            "egui_app::tests::v2_mark",
            "egui_app::tests::operation_state",
            "egui_app::tests::browser_rows",
            "egui_app::tests::browser_row_progress",
            "egui_app::tests::generate_progress",
            "egui_app::tests::issues_card::state_words",
            "egui_app::tests::failed_opens_issues::post_hold",
            "egui_app::tests::kit_rows_surfaces::post_verdict",
            "egui_app::tests::ribbon_kit_row::regenerate",
            "egui_app::tests::settings_window::planner_row",
            "model_link_tests::regenerate",
            "state::documents_tests",
        ],
    },
    // The list of the built-in posts, and the text of a shipped post.
    Area {
        name: "the built-in posts",
        holds: posts,
        readers: &[
            "egui_app::post_pick::tests",
            "egui_app::tests::post_picker",
            "egui_app::tests::post_process_window",
            "egui_app::tests::structural::folder_refresh",
            "egui_app::tests::browser_setup_files",
            "egui_app::tests::post_refusal",
            "egui_app::suites::post_dialog_tests",
            "egui_app::suites::post_dialog_reload_tests",
            "status_reasons::tests",
        ],
    },
];

/// Adds the steps to a quick plan, before its lint step. A plan that runs the whole UI lib suite or the
/// whole xtask suite already has the readers.
pub fn add(root: &Path, plan: &mut Plan, changed: &[String]) {
    let mut steps = Vec::new();
    let mut filters: Vec<String> = Vec::new();
    if root.join("crates/ui/src/lib.rs").is_file() && !has(plan, "ui suites: lib") {
        for a in &AREAS {
            let Some(f) = changed.iter().find(|f| (a.holds)(f)) else { continue };
            plan.notes.push(format!("{UI}: {f} changed, {} test module(s) read {} (#8427)", a.readers.len(), a.name));
            filters.extend(a.readers.iter().map(|m| format!("{m}::")));
        }
    }
    if !filters.is_empty() {
        let pk = pkg("ui");
        steps.push(Step::new(UI, &["test", "-j", J, "-p", &pk, "--no-fail-fast", "--lib", "--", T], "ui").with(&filters));
    }
    if root.join("xtask/src/gate_maps_tests.rs").is_file()
        && let Some(f) = changed.iter().find(|f| f.starts_with("crates/app/tests/"))
        && !has(plan, "xtask unit tests")
    {
        plan.notes.push(format!("{GATE_MAPS}: {f} changed (#8427)"));
        steps.push(Step::new(GATE_MAPS, &["test", "-j", J, "-p", "xtask", "--bin", "xtask", "--", T, "--exact", GATE_MAP_PIN], ""));
    }
    let lint = plan.steps.iter().position(|s| s.args.first().is_some_and(|a| a == "clippy"));
    let at = lint.unwrap_or(plan.steps.len());
    plan.steps.splice(at..at, steps);
}

fn has(plan: &Plan, name: &str) -> bool {
    plan.steps.iter().any(|s| s.name == name)
}
