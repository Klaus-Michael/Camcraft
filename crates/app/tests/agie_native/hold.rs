//! Gate map: covers app::posting::post_hold and app::posting::agie::gate.
//! Provenance: issue #7037 review - the Post dialog's dry hold of an Agie
//! Wire EDM job runs the checks of the real post and writes nothing.

use super::{punch, separation};
use camcraft_app::commands::{History, SelectPost, SetPostOptions, SetUnits};
use camcraft_app::posting::{self, agie, AGIE_NOT_RUN};
use camcraft_app::schema::{PostOptions, PostRef};
use camcraft_app::project;
use camcraft_app::units::Unit;

#[test]
fn a_clean_agie_job_reads_passed_with_its_not_run_line() {
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    let hold = posting::post_hold(&world, false).expect("the checks pass");
    assert_eq!(hold.as_deref(), Some(AGIE_NOT_RUN), "only the controller files and the name are left");
    assert!(!std::path::Path::new("program.nc").exists(), "the dry run writes nothing");
    assert_eq!(posting::verify_report(&world).problems, Vec::<String>::new(), "#8606: verify lets it through too");
    // #8606: one file for each operation is no job, and verify says it.
    let mut h = History::default();
    let per_op = PostOptions { per_op: true, ..PostOptions::default() };
    h.execute(&world, SetPostOptions::new(&world, per_op).expect("a real change"));
    let real = posting::post_hold(&world, true).expect_err("the post refuses");
    assert!(real.contains("Choose One program"), "{real}");
    assert_eq!(posting::verify_report(&world).problems, [real]);
}

#[test]
fn a_refused_agie_job_reads_failed_in_the_words_of_the_post() {
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    let mut h = History::default();
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("a real change"));
    let tmp = tempfile::tempdir().expect("temp dir");
    let real = posting::post_mounts_with_script_options(&world, &tmp.path().join("REFUSED"), Some(&separation(1.0)))
        .expect_err("the post refuses an inch document");
    let hold = posting::post_hold(&world, false).expect_err("the dry hold refuses it too");
    assert!(hold.contains("millimetre document"), "{hold}");
    assert_eq!(hold, real, "the hold gives the refusal of the real post");
    assert_eq!(posting::verify_report(&world).problems, [real], "#8606: and so does verify");
}

/// A group of two punches with two wire conditions: the post refuses it after the
/// generic checks, and the dry hold must refuse it in the same words.
#[test]
fn a_group_with_mixed_wire_conditions_reads_failed_in_the_words_of_the_post() {
    let assets: &[(&str, &str)] = &[
        ("pair-left.obj", include_str!("../../../../examples/agie/pair-left.obj")),
        ("pair-right.obj", include_str!("../../../../examples/agie/pair-right.obj")),
    ];
    let script = super::quality::mixed_pair("AGIE_QN2", "AGIE_BERCO_RA035");
    let tail = script.find("cam.post(").expect("the example posts last");
    let script = format!("{}cam.save(\"pair.camproj\");\n", &script[..tail]);
    let temp = tempfile::tempdir().expect("temp dir");
    let out = super::quality::run(temp.path(), "punch-pair.camscript", &script, assets);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(temp.path().join("pair.camproj")).expect("saved project");
    let world = camcraft_app::world::new_world();
    project::open(&world, &text).expect("the project opens");
    let post = SelectPost::new(&world, PostRef::Named(agie::POST.into())).expect("the post");
    History::default().execute(&world, post);
    let real = posting::post_mounts_with_script_options(&world, &temp.path().join("PAIR20"), None)
        .expect_err("the post refuses a mixed group");
    assert!(real.contains("must use the same wire condition"), "{real}");
    let hold = posting::post_hold(&world, false).expect_err("the dry hold refuses it too");
    assert_eq!(hold, real, "the hold gives the refusal of the real post");
    assert_eq!(posting::verify_report(&world).problems, [real], "#8606: and so does verify");
}

/// #8693: the Agie door gives a missing-setup refusal as data too, like the
/// other doors (#8081): the CLI script lane prints the finding beside the text.
#[test]
fn a_missing_setup_refuses_an_agie_job_with_its_finding() {
    use serde_json::{json, Value};
    let script = include_str!("../../../../examples/agie/punch.camscript");
    let tail = script.find("cam.post(").expect("the example posts last");
    let save = format!("{}cam.save(\"gone.camproj\");\n", &script[..tail]);
    let temp = tempfile::tempdir().expect("temp dir");
    let out = super::quality::run(
        temp.path(),
        "punch.camscript",
        &save,
        &[("punch.obj", include_str!("../../../../examples/agie/punch.obj"))],
    );
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));

    let mut doc: Value = serde_json::from_str(
        &std::fs::read_to_string(temp.path().join("gone.camproj")).expect("saved"),
    )
    .expect("JSON");
    let rows = doc["entities"].as_array_mut().expect("entities");
    rows.iter_mut()
        .find(|e| e["name"] == "Punch1")
        .expect("the operation")["operation"]["setup"] = json!("Gone");
    std::fs::write(temp.path().join("gone.camproj"), doc.to_string()).expect("write");

    let post = "cam.load(\"gone.camproj\");\ncam.post({to: \"GONE40\", cps: \"Agie Wire EDM (AgieVision)\", options: {separationLengthMm: 1.0}});\n";
    let out = super::quality::run(temp.path(), "post-gone.camscript", post, &[]);
    assert_eq!(out.status.code(), Some(1), "refused: {}", String::from_utf8_lossy(&out.stderr));
    assert!(!temp.path().join("GONE40").exists(), "nothing written");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let got: Value = serde_json::from_str(text.lines().last().expect("the JSON line")).expect("JSON line");
    let why = "Punch1: its setup \"Gone\" is not in this document";
    assert!(got["reason"].as_str().is_some_and(|r| r.contains(why)), "{got}");
    let gone = got["findings"].as_array().expect("findings").iter().find(|f| f["gate_kind"] == "missing_setup");
    let gone = gone.unwrap_or_else(|| panic!("{got}"));
    assert_eq!((&gone["kind"], &gone["blocks_post"]), (&json!("post_gate"), &json!(true)), "{gone}");
    assert!(gone["message"].as_str().is_some_and(|m| m.starts_with(why)), "{gone}");
}

/// #8829, first job of the table: two punches, only Setup1 has the
/// AGIECUT machine, and one punch names a setup that is gone. The
/// one-mount law refuses first in words that do not name the cause, and
/// the client gets no data line. The missing setup is named before it.
#[test]
fn a_two_punch_job_with_a_gone_setup_names_it_before_the_one_mount_law() {
    use serde_json::{json, Value};
    let script = r#"cam.call("add_setup", {name: "Setup1"});
cam.call("load_machine", {builtin: "AGIECUT Classic 2S (template)", setup: "Setup1"});
cam.call("edit_machine", {setup: "Setup1", patch: {edm: {conditions: [{
  id: "AGIE_QN2", role: "rough", gap: 0.005, wire_diameter: 0.25
}]}}});
cam.call("add_tool", {catalog: "EDM-W025"});
cam.import("examples/agie/pair-left.obj", "left");
cam.import("examples/agie/pair-right.obj", "right");
cam.call("set_stock", {box: {dx: 80, dy: 60, dz: 20}});
cam.call("set_wcs", {origin: [0, 0, 20]});
cam.call("add_operation", {
  kind: "Wire Contour", name: "Punch1", source: "left", tool: "EDM-W025",
  params: {
    top_z: 20, bottom_z: 0, side: "punch", condition: "AGIE_QN2",
    start: [-30, 0], capture: true
  }
});
cam.call("add_operation", {
  kind: "Wire Contour", name: "Punch2", source: "right", tool: "EDM-W025",
  params: {
    top_z: 20, bottom_z: 0, side: "punch", condition: "AGIE_QN2",
    start: [1, 0], capture: true
  }
});
cam.generate();
cam.save("pairgone.camproj");
"#;
    let assets: &[(&str, &str)] = &[
        ("pair-left.obj", include_str!("../../../../examples/agie/pair-left.obj")),
        ("pair-right.obj", include_str!("../../../../examples/agie/pair-right.obj")),
    ];
    let temp = tempfile::tempdir().expect("temp dir");
    let out = super::quality::run(temp.path(), "pairgone.camscript", script, assets);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));

    let mut doc: Value = serde_json::from_str(
        &std::fs::read_to_string(temp.path().join("pairgone.camproj")).expect("saved"),
    )
    .expect("JSON");
    let rows = doc["entities"].as_array_mut().expect("entities");
    rows.iter_mut()
        .find(|e| e["name"] == "Punch2")
        .expect("the second operation")["operation"]["setup"] = json!("Gone");
    std::fs::write(temp.path().join("pairgone.camproj"), doc.to_string()).expect("write");

    let post = "cam.load(\"pairgone.camproj\");\ncam.post({to: \"PAIRG40\", cps: \"Agie Wire EDM (AgieVision)\", options: {separationLengthMm: 1.0}});\n";
    let out = super::quality::run(temp.path(), "post-pairgone.camscript", post, &[]);
    assert_eq!(out.status.code(), Some(1), "refused: {}", String::from_utf8_lossy(&out.stderr));
    assert!(!temp.path().join("PAIRG40").exists(), "nothing written");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let got: Value = serde_json::from_str(text.lines().last().expect("the JSON line")).expect("JSON line");
    let why = "Punch2: its setup \"Gone\" is not in this document";
    assert!(got["reason"].as_str().is_some_and(|r| r.contains(why)), "{got}");
    let gone = got["findings"].as_array().expect("findings").iter().find(|f| f["gate_kind"] == "missing_setup");
    let gone = gone.unwrap_or_else(|| panic!("{got}"));
    assert_eq!((&gone["kind"], &gone["blocks_post"]), (&json!("post_gate"), &json!(true)), "{gone}");
    assert!(gone["message"].as_str().is_some_and(|m| m.starts_with(why)), "{gone}");
}

/// #8829, second job of the table: one punch whose setup is gone, and
/// only Setup1 has the AGIECUT machine. The machine check refuses first
/// in words that do not name the cause, and the client gets no data
/// line. The missing setup is named before it.
#[test]
fn a_gone_setup_is_named_before_the_machine_check() {
    use serde_json::{json, Value};
    let script = r#"cam.call("add_setup", {name: "Setup1"});
cam.call("load_machine", {builtin: "AGIECUT Classic 2S (template)", setup: "Setup1"});
cam.call("edit_machine", {setup: "Setup1", patch: {edm: {conditions: [{
  id: "AGIE_QN2", role: "rough", gap: 0.005, wire_diameter: 0.25
}]}}});
cam.call("add_tool", {catalog: "EDM-W025"});
cam.import("examples/agie/punch.obj", "punch");
cam.call("set_stock", {box: {dx: 80, dy: 60, dz: 20}});
cam.call("set_wcs", {origin: [0, 0, 20]});
cam.call("add_operation", {
  kind: "Wire Contour", name: "Punch1", source: "punch", tool: "EDM-W025",
  params: {
    top_z: 20, bottom_z: 0, side: "punch", condition: "AGIE_QN2",
    start: [-30, 0], capture: true
  }
});
cam.generate();
cam.save("gone.camproj");
"#;
    let temp = tempfile::tempdir().expect("temp dir");
    let out = super::quality::run(
        temp.path(),
        "punch-gone.camscript",
        script,
        &[("punch.obj", include_str!("../../../../examples/agie/punch.obj"))],
    );
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));

    let mut doc: Value = serde_json::from_str(
        &std::fs::read_to_string(temp.path().join("gone.camproj")).expect("saved"),
    )
    .expect("JSON");
    let rows = doc["entities"].as_array_mut().expect("entities");
    rows.iter_mut()
        .find(|e| e["name"] == "Punch1")
        .expect("the operation")["operation"]["setup"] = json!("Gone");
    std::fs::write(temp.path().join("gone.camproj"), doc.to_string()).expect("write");

    let post = "cam.load(\"gone.camproj\");\ncam.post({to: \"GONE41\", cps: \"Agie Wire EDM (AgieVision)\", options: {separationLengthMm: 1.0}});\n";
    let out = super::quality::run(temp.path(), "post-gone41.camscript", post, &[]);
    assert_eq!(out.status.code(), Some(1), "refused: {}", String::from_utf8_lossy(&out.stderr));
    assert!(!temp.path().join("GONE41").exists(), "nothing written");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let got: Value = serde_json::from_str(text.lines().last().expect("the JSON line")).expect("JSON line");
    let why = "Punch1: its setup \"Gone\" is not in this document";
    assert!(got["reason"].as_str().is_some_and(|r| r.contains(why)), "{got}");
    let gone = got["findings"].as_array().expect("findings").iter().find(|f| f["gate_kind"] == "missing_setup");
    let gone = gone.unwrap_or_else(|| panic!("{got}"));
    assert_eq!((&gone["kind"], &gone["blocks_post"]), (&json!("post_gate"), &json!(true)), "{gone}");
    assert!(gone["message"].as_str().is_some_and(|m| m.starts_with(why)), "{gone}");
}

/// #5859: a warning that holds the job is data for the clients. The reason
/// says more than the warning, so the window has no finding to group.
#[test]
fn a_warning_that_holds_an_agie_job_is_data_beside_its_whole_reason() {
    use camcraft_app::verify::Warning;
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    let (name, op) = camcraft_app::setup::operation_order(&world).into_iter().next().expect("the wire contour");
    let mut cache = camcraft_app::model::toolpath_of(&world, &op).expect("cached path");
    cache.warnings.push(Warning::RapidInPart { at: 1 });
    op.entity_view(&world).set(cache);
    let tmp = tempfile::tempdir().expect("temp dir");
    let refused = posting::refusal::post_mounts_through(&world, &tmp.path().join("HELD"), None, Some(&separation(1.0)))
        .expect_err("the warning holds the job");
    assert!(refused.reason.starts_with(&format!("Agie Wire EDM post blocked - {name}: ")), "{}", refused.reason);
    assert!(refused.findings.is_empty(), "the window shows the reason whole");
    let given = refused.to_json(&world);
    assert_eq!((given.len(), &given[0]["kind"], &given[0]["move"]), (1, &"rapid_in_part".into(), &1.into()), "{given:#?}");
}
