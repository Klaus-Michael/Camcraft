//! #5859 I2: the kind names are stable, a problem keeps its text and its
//! kind, and a report whose lists disagree gives no kind at all.
//! Provenance: our own gate contract.

use super::*;
use serde_json::json;
use std::collections::HashSet;

/// The names that clients read. A change here is a change of the MCP answer.
#[test]
fn each_gate_problem_kind_has_its_own_stable_name() {
    let names: Vec<&str> = GateProblemKind::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(
        names,
        [
            "model_fidelity", "missing_setup", "migration_review", "waterjet", "thread_callout", "stock_sim", "plasma", "wire",
            "suppressed_cut", "rotated_wcs", "wcs_flip", "offset_range", "post_options",
            "workholding_rpm", "sheet_job", "part_in_spindle", "carried_stock", "copied_stock", "machine_limits",
            "feed_rating", "synced_feed", "chip_load", "index_swing", "swing_pivot", "swing_standing",
            "fixture", "carried_fixture", "fixture_stack", "probe", "do_not_touch", "pattern_copy", "program_plan", "post_serves",
            "shared_offset_word", "empty_program",
        ]
    );
    assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len(), "one name for each kind");
    let warn: Vec<&str> = PostWarningKind::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(warn, ["post_mismatch", "example_condition", "yaw_bake", "chip_load", "fixture_seat_not_checked", "fixture_clearance", "drill_chuck"]);
}

/// A text with the join separator of the refusal is one problem with one
/// kind; the joined refusal text is the texts joined, as before.
#[test]
fn a_problem_with_the_join_separator_keeps_its_text_and_its_kind() {
    let hostile = "machine M: 2 limit problem(s): X over travel; Y over travel".to_owned();
    let mut r = GateReport::default();
    r.add(GateProblemKind::StockSim, Some("gouge: 3 cell(s) below the model".to_owned()));
    r.add(GateProblemKind::MachineLimits, [hostile.clone()]);
    r.add_first(GateProblemKind::PostServes, vec!["Fanuc does not serve a lathe".into()]);
    r.add_once(GateProblemKind::RotatedWcs, hostile.clone());
    r.add_once(GateProblemKind::DoNotTouch, "Face1; 2: enters do-not-touch".into());

    assert_eq!(
        r.problems,
        ["Fanuc does not serve a lathe", "gouge: 3 cell(s) below the model", hostile.as_str(), "Face1; 2: enters do-not-touch"],
        "add_once keeps the first copy of a text"
    );
    assert_eq!(
        r.kind_names(),
        [Some("post_serves"), Some("stock_sim"), Some("machine_limits"), Some("do_not_touch")]
    );
    assert_eq!(
        format!("post blocked - {}", r.problems.join("; ")),
        format!("post blocked - Fanuc does not serve a lathe; gouge: 3 cell(s) below the model; {hostile}; Face1; 2: enters do-not-touch")
    );
    assert_eq!(
        r.findings()[2],
        json!({ "op": null, "move": null, "kind": "post_gate", "gate_kind": "machine_limits", "message": hostile, "blocks_post": true })
    );
    assert_eq!(r.findings().len(), r.problems.len());
}

/// A problem pushed without its kind: no problem has a kind, and every
/// problem is still there (the post is still held).
#[test]
fn a_problem_without_its_kind_leaves_every_problem_without_a_kind() {
    let mut r = GateReport::default();
    r.add(GateProblemKind::Fixture, ["Face1: move 4 strikes vise".to_owned()]);
    r.problems.push("an unnamed clause".into());
    assert_eq!(r.kind_of(0), None, "never the kind of a different problem");
    assert_eq!(r.kind_names(), [None, None]);
    let findings = r.findings();
    assert_eq!(findings.len(), 2);
    assert!(findings.iter().all(|f| f["gate_kind"].is_null() && f["kind"] == "post_gate" && f["blocks_post"] == true));
}

/// The non-blocking warnings keep the order of the post and get their kinds.
#[test]
fn posted_warnings_keep_their_order_and_get_their_kinds() {
    let (texts, kinds) = posted_warnings(
        Some("post A does not match machine M".into()),
        vec!["EXAMPLE row".into()],
        vec!["bake one; two".into(), "bake three".into()],
        vec!["Face1: chip pair".into()],
        vec!["seat of V".into()],
        vec!["Drill1: cutter clears 'Parallels' by 0.200 mm".into()],
        vec!["Face1: a drill chuck does not hold side load".into()],
    );
    assert_eq!(
        texts,
        ["post A does not match machine M", "EXAMPLE row", "bake one; two", "bake three", "Face1: chip pair", "seat of V", "Drill1: cutter clears 'Parallels' by 0.200 mm", "Face1: a drill chuck does not hold side load"]
    );
    assert_eq!(
        kinds,
        [
            PostWarningKind::PostMismatch,
            PostWarningKind::ExampleCondition,
            PostWarningKind::YawBake,
            PostWarningKind::YawBake,
            PostWarningKind::ChipLoad,
            PostWarningKind::FixtureSeat,
            PostWarningKind::FixtureClearance,
            PostWarningKind::DrillChuck,
        ]
    );
    let (texts, kinds) = posted_warnings(None, Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    assert!(texts.is_empty() && kinds.is_empty());
}

/// #4812 with #5859: the op keys of a problem stay on that problem when
/// problems are added after it or ahead of it, and so does its kind.
#[test]
fn the_ops_of_a_problem_stay_on_it_when_problems_are_added_ahead() {
    let mut r = GateReport::default();
    r.add(GateProblemKind::ModelFidelity, ["coarse part".to_owned()]);
    r.add_named(GateProblemKind::StockSim, vec!["gouge: 4 cell(s)".into()], vec![(0, vec!["Rough".into(), "Finish".into()])]);
    r.add(GateProblemKind::MachineLimits, ["machine M: 1 limit problem(s): X".to_owned()]);
    assert_eq!(r.problem_ops, [(1, vec!["Rough".to_owned(), "Finish".to_owned()])]);
    r.add_first(GateProblemKind::PostServes, ["Fanuc does not serve a lathe".to_owned(), "nor a wire".to_owned()]);
    r.add_once(GateProblemKind::DoNotTouch, "Face1: enters do-not-touch".into());
    let (i, keys) = &r.problem_ops[0];
    assert_eq!(r.problems[*i], "gouge: 4 cell(s)", "the ops name the gouge, not the problem that took its place");
    assert_eq!(keys, &["Rough", "Finish"]);
    assert_eq!(r.kind_of(*i), Some(GateProblemKind::StockSim));
    assert_eq!(r.problem_ops.len(), 1, "no other problem names ops");
}
