//! #5859 I2: each problem of the post gate names the clause that found it,
//! and each non-blocking warning of a written post names its kind. The
//! texts, the refusal text and "nothing written" stay as they were at
//! each entry point (post, preview, per-operation files, mounts).
//! Provenance: our own gate contract; the model and machines are made here.

use super::*;
use camcraft_app::geometry::quat_from_euler;
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::posting::{GateProblemKind, PostWarningKind};
use serde_json::json;

/// A face 0.5 mm into a model that fills the stock (a gouge that the
/// stock sim finds), under a machine with two limits that the program
/// outruns: one problem of the machine clause holds every limit line, joined by "; ".
fn gouge_over_two_limits() -> World {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 60.0, 60.0, 20.0);
    add_tool(&world, &mut history, "EM-0400-2FL");
    let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0));
    history.execute(&world, ImportModel::from_mesh("part", part));
    let cmd = CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params());
    history.execute(&world, cmd.expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    let tight = Machine {
        model: "TestMill 2".into(),
        spindle_max: Some(10000.0), // EM-0400-2FL runs 12000
        axes: vec![AxisLimits { name: "X".into(), travel: Some((-1.0, 1.0)), ..Default::default() }],
        ..Default::default()
    };
    history.execute(&world, LoadMachine::new(&world, "tight.mch".into(), Some(tight)).expect("sane"));
    history.execute(&world, SelectPost::new(&world, PostRef::Named("Fanuc".into())).expect("Fanuc"));
    world
}

fn kinds(report: &posting::GateReport) -> Vec<Option<GateProblemKind>> {
    (0..report.problems.len()).map(|i| report.kind_of(i)).collect()
}

#[test]
fn each_gate_problem_names_its_clause_and_keeps_its_text() {
    let world = gouge_over_two_limits();
    let report = posting::verification_report(&world);
    assert_eq!(
        kinds(&report),
        [Some(GateProblemKind::StockSim), Some(GateProblemKind::MachineLimits)],
        "{:#?}",
        report.problems
    );
    assert!(report.problems[0].contains("gouge:"), "{}", report.problems[0]);
    let limits = &report.problems[1];
    // The machine clause joins its own lines with "; " into one problem.
    assert!(limits.starts_with("machine TestMill 2: ") && limits.contains(" limit problem(s): Face1: tool EM-0400-2FL runs 12000 rpm"), "{limits}");
    assert!(limits.contains("; Face1: move 0 reaches -32.000 in X"), "{limits}");
    assert_eq!(report.kind_names(), [Some("stock_sim"), Some("machine_limits")]);
    let findings = report.findings();
    assert_eq!(findings.len(), report.problems.len(), "one finding for each problem, the separator in a text splits nothing");
    assert_eq!(
        findings[1],
        json!({ "op": null, "move": null, "kind": "post_gate", "gate_kind": "machine_limits", "message": limits, "blocks_post": true })
    );
}

/// The same refusal text and nothing written at each entry point; the
/// text is the problems joined, a problem with "; " in it included.
#[test]
fn a_gate_problem_holds_the_post_with_the_same_text_at_each_entry_point() {
    let world = gouge_over_two_limits();
    let problems = posting::verification_gate(&world);
    assert_eq!(problems.len(), 2, "{problems:#?}");
    let refusal = format!("post blocked - {}", problems.join("; "));

    let path = tmp_nc("kinds-setup");
    assert_eq!(posting::post_setup(&world, &path).expect_err("refused"), refusal);
    assert!(!path.exists(), "nothing written");
    let cps = posting::resolve_cps_text("Fanuc").expect("Fanuc");
    let Err(preview) = posting::program_context(&world, &cps, None) else { panic!("the preview is refused") };
    assert_eq!(preview, refusal);
    let path = tmp_nc("kinds-mounts");
    let Err(mounts) = posting::post_mounts(&world, &path) else { panic!("post_mounts is refused") };
    assert_eq!(mounts, refusal);
    assert!(!path.exists(), "nothing written");
    let dir = std::env::temp_dir().join(format!("camcraft-kinds-per-op-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let Err(per_op) = posting::post_per_op(&world, &dir, "kinds") else { panic!("post_per_op is refused") };
    assert_eq!(per_op, refusal);
    assert_eq!(std::fs::read_dir(&dir).expect("dir").count(), 0, "nothing written");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A post that differs from the machine's named post, through a work
/// offset turned 90 degrees (baked into table axes): two warnings that
/// hold nothing. The file is written and each warning names its kind.
#[test]
fn a_post_with_only_non_blocking_warnings_writes_and_names_their_kinds() {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 60.0, 20.0, 20.0);
    add_tool(&world, &mut history, "EM-0400-2FL");
    let haas = Machine { model: "TestMill 3".into(), kind: Some("mill".into()), post: Some("Haas".into()), ..Default::default() };
    history.execute(&world, LoadMachine::new(&world, "haas.mch".into(), Some(haas)).expect("sane"));
    history.execute(&world, SelectPost::new(&world, PostRef::Named("Grbl 1.1".into())).expect("Grbl 1.1"));
    let b = model::stock_world_aabb_for(&world, None).expect("stock box");
    let rot = quat_from_euler(0.0, 0.0, 90f64.to_radians());
    let place = Location { pos: Point3::new(b.min.x, b.min.y, b.max.z), rot };
    history.execute(&world, SetWcsOrigin::new(&world, place).expect("place G54"));
    let cmd = CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params());
    history.execute(&world, cmd.expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));

    let path = tmp_nc("kinds-warned");
    let posted = posting::post_setup(&world, &path).expect("the warnings hold nothing");
    assert!(path.exists(), "the file is written");
    let _ = std::fs::remove_file(&path);
    assert_eq!(posted.warning_kinds, [PostWarningKind::PostMismatch, PostWarningKind::YawBake], "{:#?}", posted.warnings);
    assert!(posted.warnings[0].contains("does not match machine TestMill 3"), "{}", posted.warnings[0]);
    assert!(posted.warnings[1].contains("Bake"), "{}", posted.warnings[1]);
    let findings = posted.warning_findings();
    assert_eq!(
        findings[0],
        json!({ "op": null, "move": null, "kind": "post_mismatch", "message": posted.warnings[0], "blocks_post": false })
    );
    assert_eq!(findings[1]["kind"], json!("yaw_bake"));

    // The other two writers report the same warnings with the same kinds.
    let mounts = posting::post_mounts(&world, &tmp_nc("kinds-warned-mounts")).expect("posts");
    let dir = std::env::temp_dir().join(format!("camcraft-kinds-warned-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let files = posting::post_per_op(&world, &dir, "kinds").expect("posts");
    for p in mounts.iter().map(|m| &m.posted).chain(files.iter().map(|f| &f.posted)) {
        assert_eq!((&p.warnings, &p.warning_kinds), (&posted.warnings, &posted.warning_kinds));
    }
    for m in &mounts {
        let _ = std::fs::remove_file(&m.path);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
