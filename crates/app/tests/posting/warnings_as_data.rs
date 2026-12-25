//! #5859: a refused post carries each warning as data next to its text.
//! The verifier finding of an operation reaches the engine's output with
//! its operation, kind, move and blocking state; a post script's own
//! warning has no data and still holds the post. The refusal text and
//! "nothing written" stay as they were at each entry point.
//! Provenance: our own gate contract; the model and scripts are written here.

use super::*;
use camcraft_app::post::{engine, ProgramId, WarnInfo};
use camcraft_app::post_refusal_groups::warning_list;
use camcraft_app::verify::Warning;

/// #5859 I3: the window's posts carry this data in their refusal.
#[path = "refusal_findings.rs"]
mod refusal_findings;

/// #5859 I3 and I4: what the window reads and what the clients get.
#[path = "refusal_union.rs"]
mod refusal_union;

/// An operation name with the join separator and the count words of the
/// refusal text in it.
const HOSTILE: &str = "Contour; 2 warning(s): Plain";
const PLAIN: &str = "Plain";
const SCRIPT: &str = "custom: this post refuses the program";
const LINEAR_CPS: &str = "function onLinear() { writeBlock(\"LIN\", formatUnit(properties.X)); }\n";

/// Two generated contours over one part, `HOSTILE` and `PLAIN`, posted by
/// the user script `cps`.
fn two_contours(tag: &str, cps: &str) -> (World, String) {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 100.0, 100.0, 5.0);
    add_tool(&world, &mut history, "EM-0600-4FL");
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    for name in [HOSTILE, PLAIN] {
        let cmd = CreateOperation::new(&world, name, "EM-0600-4FL", SrcRef::Entity("part".into()), contour_params());
        history.execute(&world, cmd.expect("create contour"));
        history.execute(&world, GenerateOperation::new(&world, name).expect("generate contour"));
    }
    let path = tmp_cps(tag, cps);
    history.execute(&world, SelectPost::new(&world, PostRef::File(path.display().to_string())).expect("the script runs"));
    (world, cps.to_owned())
}

/// Add `warnings` to the cached path of `op`, as a generation that found them.
fn hold(world: &World, op: &str, warnings: &[Warning]) {
    let e = model::find_by_name(world, op).expect("op");
    let mut cache = model::toolpath_of(world, &e).expect("cached path");
    cache.warnings.extend_from_slice(warnings);
    e.entity_view(world).set(cache);
}

/// The engine's output for the document's one program, as `post_setup` runs it.
fn engine_output(world: &World, cps: &str) -> engine::PostOutput {
    let context = posting::program_context(world, cps, None).expect("the gate passes to the engine");
    engine::run_program_with(cps, &context.machine, &context.records, &serde_json::Value::Null, &ProgramId::default())
        .expect("the engine runs")
}

fn gouge_info(op: &str) -> WarnInfo {
    WarnInfo { op: op.into(), kind: "gouge", at: Some(3), blocks_post: true, finding: serde_json::json!({ "gouge": { "at": 3 } }) }
}

#[test]
fn each_verifier_warning_reaches_the_refusal_with_its_own_operation_kind_and_move() {
    let (world, cps) = two_contours("data", LINEAR_CPS);
    let gouge = Warning::Gouge { at: 3 };
    let rapid = Warning::RapidInPart { at: 5 };
    hold(&world, HOSTILE, &[gouge]);
    hold(&world, PLAIN, &[gouge, rapid]);
    let texts = vec![format!("{HOSTILE}: {gouge}"), format!("{PLAIN}: {gouge}"), format!("{PLAIN}: {rapid}")];

    let out = engine_output(&world, &cps);
    assert_eq!(out.warnings, texts, "the same counted texts as before");
    assert_eq!(out.findings.len(), out.warnings.len(), "one entry for each counted warning");
    let data: Vec<Option<WarnInfo>> = out.findings.iter().map(|f| f.info.clone()).collect();
    assert_eq!(
        data,
        vec![
            Some(gouge_info(HOSTILE)),
            Some(gouge_info(PLAIN)),
            Some(WarnInfo { op: PLAIN.into(), kind: "rapid_in_part", at: Some(5), blocks_post: true, finding: serde_json::json!({ "rapid_in_part": { "at": 5 } }) }),
        ],
        "{:#?}",
        out.findings
    );
    assert!(texts[0].ends_with(&texts[1]), "the hostile name ends with the plain op's text: {texts:?}");

    // The same blocking outcome at each entry point: the text, and nothing written.
    let path = tmp_nc("data-setup");
    let refused = posting::post_setup(&world, &path).expect_err("the warnings hold the post");
    assert_eq!(refused, format!("post blocked - {}", warning_list(&texts)));
    assert!(!path.exists(), "a refused post writes nothing");
    let path = tmp_nc("data-mounts");
    let refused = posting::post_mounts(&world, &path).expect_err("the warnings hold the post");
    assert_eq!(refused, format!("post blocked - {}", warning_list(&texts)), "one mount: the one-file refusal");
    assert!(!path.exists(), "a refused post writes nothing");
    let dir = tempfile::tempdir().expect("temp dir");
    let refused = posting::post_per_op(&world, dir.path(), "prog").expect_err("the warnings hold the post");
    assert_eq!(refused, format!("post blocked - {HOSTILE}: {}", warning_list(&texts[..1])));
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0, "a refused post writes nothing");
}

#[test]
fn a_script_warning_has_no_data_and_still_holds_the_post_at_each_entry_point() {
    let cps = format!("{LINEAR_CPS}function onClose() {{ message(\"{SCRIPT}\"); }}\n");
    let (world, cps) = two_contours("script", &cps);

    let out = engine_output(&world, &cps);
    assert_eq!(out.warnings, vec![SCRIPT.to_owned()], "the script's text, counted");
    assert_eq!(out.findings.len(), 1);
    assert_eq!(out.findings[0].text, SCRIPT);
    assert_eq!(out.findings[0].info, None, "a script's own warning has no data");

    let one = warning_list(&[format!("[script message] {SCRIPT}")]);
    let path = tmp_nc("script-setup");
    assert_eq!(posting::post_setup(&world, &path).expect_err("the script holds the post"), format!("post blocked - {one}"));
    assert!(!path.exists(), "a refused post writes nothing");
    let path = tmp_nc("script-mounts");
    let refused = posting::post_mounts(&world, &path).expect_err("the script holds the post");
    assert_eq!(refused, format!("post blocked - {one}"), "one mount: the one-file refusal");
    assert!(!path.exists(), "a refused post writes nothing");
    let dir = tempfile::tempdir().expect("temp dir");
    let refused = posting::post_per_op(&world, dir.path(), "prog").expect_err("the script holds the post");
    assert_eq!(refused, format!("post blocked - {HOSTILE}: {one}"));
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0, "a refused post writes nothing");
}

/// #5859 I4: the refusal itself carries the findings at each writer, in
/// verify's shape, with the hostile operation name whole in `op`.
#[test]
fn a_refusal_carries_each_finding_through_each_writer() {
    let (world, cps) = two_contours("refusal", LINEAR_CPS);
    hold(&world, HOSTILE, &[Warning::RapidInPart { at: 5 }]);
    hold(&world, PLAIN, &[Warning::RapidInPart { at: 5 }]);
    let of = |op: &str| {
        let text = format!("{op}: {}", Warning::RapidInPart { at: 5 });
        serde_json::json!({ "op": op, "move": 5, "kind": "rapid_in_part", "message": text, "blocks_post": true })
    };
    let post = posting::document_post_of(&world);
    let dir = tempfile::tempdir().expect("temp dir");
    let nc = dir.path().join("prog.nc");
    for explicit in [None, Some((&post, cps.as_str()))] {
        let refused = posting::refusal::post_mounts_through(&world, &nc, explicit, None).expect_err("held");
        assert_eq!(refused.to_json(&world), [of(HOSTILE), of(PLAIN)]);
        assert_eq!(refused.reason, posting::post_setup(&world, &nc).expect_err("held"), "the same words");
        let refused = posting::refusal::post_per_op_through(&world, dir.path(), "prog", explicit, None).expect_err("held");
        assert_eq!(refused.to_json(&world), [of(HOSTILE)], "the first file that is held");
        assert_eq!(refused.reason, posting::post_per_op(&world, dir.path(), "prog").expect_err("held"));
    }
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0, "a refused post writes nothing");
}
