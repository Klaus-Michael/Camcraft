//! #6898 replay and serialization pins for `camcraft_app::request::Request`.
//! Provenance: our own round-trip, strict wire-form, and refusal tests.

use super::{LengthUnit, Request};
use crate::commands::{AddTool, CreateSetup, ImportModel};
use crate::geometry::{Point3, cube};
use crate::operation::{AfterOperation, AreaControls, CoolantMode, Height, OpParams, SrcRef};
use crate::part_in_spindle::{ApproachSide, Holding, SpindleDir, TableStation};
use crate::schema::Operation;
use crate::session::Session;
use crate::sheet_job::{SheetCorner, SheetJob, SheetZero};
use crate::tools::catalog;

const IDENTITY_Q: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

pub(super) fn seeded_session() -> Session {
    let mut s = Session::new();
    let mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 30.0, 12.0));
    s.execute(ImportModel::from_mesh("part", mesh));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    let cmd = AddTool::new(s.world(), "EM-1000-4FL", tool).expect("tool");
    s.execute(cmd);
    s
}

pub(super) fn save_text(s: &Session, tag: &str) -> String {
    let path = std::env::temp_dir().join(format!("camcraft-6898-{tag}-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(s.world(), &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let _ = std::fs::remove_file(&path);
    text
}

pub(super) fn sample_holding() -> Holding {
    Holding { h_register: 1, stick_out: 25.0, collet_od: 16.0 }
}

pub(super) fn sample_station(tool: &str) -> TableStation {
    TableStation {
        tool: tool.into(),
        work_offset: 2,
        side: ApproachSide::PlusX,
        spindle: SpindleDir::M3,
    }
}

pub(super) fn sample_sheet_job() -> SheetJob {
    SheetJob {
        length: 600.0,
        width: 400.0,
        thickness: 12.0,
        z_zero: SheetZero::Top,
        xy_zero: SheetCorner::FrontLeft,
        allowance: 0.5,
        clamp_clearance: 15.0,
    }
}

pub(super) fn all_24_samples() -> Vec<Request> {
    vec![
        Request::Undo {},
        Request::Redo {},
        Request::SetUnits { unit: LengthUnit::Inches },
        Request::SetStockBox { setup: Some("Setup1".into()), dx: 50.0, dy: 40.0, dz: 15.0, pos: [20.0, 15.0, 0.0], rot: IDENTITY_Q },
        Request::SetStockCylinder { setup: Some("Setup1".into()), diameter: 30.0, height: 20.0, pos: [0.0, 0.0, 0.0], rot: IDENTITY_Q },
        Request::SetStockFromModel { setup: Some("Setup1".into()), source: "part".into() },
        Request::SetRawStockOnly { setup: Some("Setup1".into()), raw_only: true },
        Request::SetStockMaterial { setup: Some("Setup1".into()), material: Some("aluminium_6061".into()) },
        Request::SetWcs { setup: Some("Setup1".into()), pos: [0.0, 0.0, 15.0], rot: IDENTITY_Q },
        Request::SetWcsFlip { setup: Some("Setup1".into()), flip: [false, true, false] },
        Request::ClearMachine {},
        Request::LoadBuiltinMachine { name: "Haas VF-2".into() },
        Request::SetToolNumber { name: "EM-1000-4FL".into(), number: Some(7) },
        Request::DeleteTool { name: "EM-1000-4FL".into() },
        Request::DuplicateTool { name: "EM-1000-4FL".into() },
        Request::RenameTool { from: "EM-1000-4FL".into(), to: "T7".into() },
        Request::DeleteEntity { name: "part_copy".into() },
        Request::DuplicateModel { source: "part".into(), new_name: Some("part_copy".into()) },
        Request::SetSetupWorkholdingRpm { setup: "Setup1".into(), max_rpm: Some(3000.0) },
        Request::SetSetupWcsFromPivot { setup: "Setup1".into(), value: Some([1.0, 2.0, 3.0]) },
        Request::SetSheetJob { setup: Some("Setup1".into()), job: Some(sample_sheet_job()) },
        Request::SetPartInSpindle { setup: "Setup1".into(), holding: Some(sample_holding()) },
        Request::SetTableStation { setup: "Setup1".into(), tool: "EM-1000-4FL".into(), station: Some(sample_station("EM-1000-4FL")) },
        Request::FaceToSize {
            setup: Some("Setup1".into()),
            name: Some("Face1".into()),
            tool: "EM-1000-4FL".into(),
            stock: Some([50.0, 40.0, 12.0]),
            top_z: 12.0,
            final_z: 10.0,
            stepdown: 1.0,
            stepover: 8.0,
            climb: true,
            feed: 500.0,
            plunge_feed: 100.0,
        },
    ]
}

#[test]
fn request_log_round_trips_json_and_replays_to_identical_document() {
    let requests = vec![
        Request::SetUnits { unit: LengthUnit::Inches },
        Request::SetStockBox { setup: None, dx: 50.0, dy: 40.0, dz: 15.0, pos: [20.0, 15.0, 0.0], rot: IDENTITY_Q },
        Request::SetWcs { setup: None, pos: [0.0, 0.0, 15.0], rot: IDENTITY_Q },
        Request::SetWcsFlip { setup: None, flip: [false, true, false] },
        Request::SetToolNumber { name: "EM-1000-4FL".into(), number: Some(7) },
        Request::DuplicateModel { source: "part".into(), new_name: Some("part_copy".into()) },
        Request::DeleteEntity { name: "part_copy".into() },
        Request::Undo {},
        Request::Redo {},
        Request::RenameTool { from: "EM-1000-4FL".into(), to: "T7-EndMill".into() },
    ];

    let json = serde_json::to_string(&requests).expect("serialize request log");
    let decoded: Vec<Request> = serde_json::from_str(&json).expect("deserialize request log");
    assert_eq!(decoded, requests);
    assert_eq!(decoded[0].name(), "set_units");
    assert_eq!(decoded[9].name(), "rename_tool");

    let mut first = seeded_session();
    let rev1_before = first.revision();
    let r1 = first.replay(&requests).expect("replay first");
    let mut second = seeded_session();
    let rev2_before = second.revision();
    let r2 = second.replay(&decoded).expect("replay decoded");
    assert_eq!(r1, r2);
    assert_eq!(r1, vec![true; requests.len()]);
    assert_ne!(first.revision(), rev1_before);
    assert_ne!(second.revision(), rev2_before);
    assert_eq!(save_text(&first, "first"), save_text(&second, "second"));
}

#[test]
fn invalid_request_refuses_without_moving_revision() {
    let mut s = seeded_session();
    let rev = s.revision();
    let bad = Request::SetStockMaterial { setup: None, material: Some("unobtanium".into()) };
    let err = s.apply(&bad).expect_err("unknown material must refuse");
    assert!(err.contains("unobtanium"), "{err}");
    assert_eq!(s.revision(), rev);
}

#[test]
fn all_24_variants_reject_unknown_and_missing_fields_and_accept_explicit_nulls() {
    let samples = all_24_samples();
    assert_eq!(samples.len(), 24);

    for req in &samples {
        let json = req.to_json().expect("serialize");
        let parsed = Request::from_json(&json).expect("round-trip");
        assert_eq!(&parsed, req);

        let val: serde_json::Value = serde_json::from_str(&json).expect("value");
        let obj = val.as_object().expect("json object");
        assert_eq!(obj.get("op").and_then(|v| v.as_str()), Some(req.name()));

        // Unknown top-level field must fail on every variant (including unit variants).
        let mut with_extra = obj.clone();
        with_extra.insert("extra_unknown".into(), serde_json::json!(1));
        let err = Request::from_json(&serde_json::Value::Object(with_extra).to_string())
            .expect_err("unknown top-level field must be refused");
        assert!(err.to_string().contains("unknown field"), "{}: {err}", req.name());

        // Removing any key (including Option<T> keys) must fail.
        for key in obj.keys().filter(|k| *k != "op") {
            let mut missing = obj.clone();
            missing.remove(key);
            assert!(
                Request::from_json(&serde_json::Value::Object(missing).to_string()).is_err(),
                "unexpected ok when {key} missing on {}",
                req.name()
            );
        }

        // Nested object fields must reject unknown fields too.
        for nested_key in ["job", "holding", "station"] {
            if let Some(serde_json::Value::Object(inner)) = obj.get(nested_key) {
                let mut bad_inner = inner.clone();
                bad_inner.insert("extra_nested".into(), serde_json::json!(true));
                let mut outer = obj.clone();
                outer.insert(nested_key.into(), serde_json::Value::Object(bad_inner));
                Request::from_json(&serde_json::Value::Object(outer).to_string())
                    .expect_err("unknown nested field must be refused");
            }
        }
    }

    // Explicit nulls still deserialize for every Option<T> variant.
    let explicit_nulls = [
        Request::SetStockBox { setup: None, dx: 50.0, dy: 40.0, dz: 15.0, pos: [20.0, 15.0, 0.0], rot: IDENTITY_Q },
        Request::SetStockCylinder { setup: None, diameter: 30.0, height: 20.0, pos: [0.0, 0.0, 0.0], rot: IDENTITY_Q },
        Request::SetStockFromModel { setup: None, source: "part".into() },
        Request::SetRawStockOnly { setup: None, raw_only: false },
        Request::SetStockMaterial { setup: None, material: None },
        Request::SetWcs { setup: None, pos: [0.0, 0.0, 15.0], rot: IDENTITY_Q },
        Request::SetWcsFlip { setup: None, flip: [false, false, false] },
        Request::SetToolNumber { name: "EM-1000-4FL".into(), number: None },
        Request::DuplicateModel { source: "part".into(), new_name: None },
        Request::SetSetupWorkholdingRpm { setup: "Setup1".into(), max_rpm: None },
        Request::SetSetupWcsFromPivot { setup: "Setup1".into(), value: None },
        Request::SetSheetJob { setup: None, job: None },
        Request::SetPartInSpindle { setup: "Setup1".into(), holding: None },
        Request::SetTableStation { setup: "Setup1".into(), tool: "EM-1000-4FL".into(), station: None },
        Request::FaceToSize {
            setup: None,
            name: None,
            tool: "EM-1000-4FL".into(),
            stock: None,
            top_z: 12.0,
            final_z: 10.0,
            stepdown: 1.0,
            stepover: 8.0,
            climb: true,
            feed: 500.0,
            plunge_feed: 100.0,
        },
    ];
    for req in &explicit_nulls {
        let json = req.to_json().expect("serialize null");
        assert_eq!(Request::from_json(&json).expect("decode explicit null"), *req);
    }
}

#[test]
fn probe_1_and_2_unknown_or_missing_max_rpm_does_not_clear_limit() {
    let mut s = seeded_session();
    let mk = CreateSetup::new(s.world(), Some("Op1"), None).expect("setup");
    s.execute(mk);
    s.apply(&Request::SetSetupWorkholdingRpm { setup: "Op1".into(), max_rpm: Some(3000.0) }).expect("set 3000");
    let rev = s.revision();

    // Probe 1: typo key max_rmp instead of max_rpm.
    Request::from_json(r#"{"op":"set_setup_workholding_rpm","setup":"Op1","max_rmp":2500.0}"#)
        .expect_err("unknown field max_rmp must fail");
    // Probe 2: omitted max_rpm key.
    Request::from_json(r#"{"op":"set_setup_workholding_rpm","setup":"Op1"}"#)
        .expect_err("missing max_rpm must fail");
    assert_eq!(crate::setup_workholding::of(s.world(), Some("Op1")), Some(3000.0));
    assert_eq!(s.revision(), rev);

    // Explicit null clears it as requested.
    let clear = Request::from_json(r#"{"op":"set_setup_workholding_rpm","setup":"Op1","max_rpm":null}"#).expect("explicit null");
    assert_eq!(s.apply(&clear), Ok(true));
    assert_eq!(crate::setup_workholding::of(s.world(), Some("Op1")), None);
}

#[test]
fn probe_3_refused_undo_returns_err_and_keeps_stack_and_revision() {
    let mut empty = Session::new();
    assert_eq!(empty.apply(&Request::Undo {}), Ok(false));

    let mut s = seeded_session();
    let op_e = crate::model::spawn(s.world(), "LegacyFace");
    op_e.entity_view(s.world()).set(Operation {
        tool: "EM-1000-4FL".into(),
        src: SrcRef::Stock,
        params: OpParams::Face {
            floor_stock: 0.5,
            holes: Default::default(),
            tilt: None,
            blend_turns: false,
            blend_radius: None,
            stepover: 8.0,
            clearance_z: Height::fixed(5.0),
            cut_z: Height::fixed(-0.5),
            top_z: None,
            stepdown: None,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            picks: Default::default(),
        },
        stamp: None,
        setup: None,
        area: AreaControls::default(),
        coolant: CoolantMode::Flood,
        after: AfterOperation::default(),
        suppressed: false,
        spindle_rpm: None,
    });
    assert_eq!(s.apply(&Request::DeleteEntity { name: "LegacyFace".into() }), Ok(true));
    let rev = s.revision();
    let err = s.apply(&Request::Undo {}).expect_err("refused undo must return Err");
    assert!(err.contains("Top Z"), "{err}");
    assert_eq!(s.revision(), rev);
    assert!(crate::model::find_by_name(s.world(), "LegacyFace").is_none());
}

#[test]
fn probe_4_delete_entity_refuses_setup_and_leaves_setup_and_revision_intact() {
    let mut s = seeded_session();
    let mk = CreateSetup::new(s.world(), Some("Op1"), None).expect("setup");
    s.execute(mk);
    let rev = s.revision();

    let err = s.apply(&Request::DeleteEntity { name: "Op1".into() })
        .expect_err("delete_entity must refuse deleting a setup");
    assert!(err.contains("Op1") && err.contains("setup"), "{err}");
    assert_eq!(s.revision(), rev);
    assert!(crate::model::find_by_name(s.world(), "Op1").is_some());
    assert!(crate::setup::def_of(s.world(), "Op1").is_some());
}

#[test]
fn probe_5_set_table_station_mismatched_tool_refuses_by_name() {
    let mut s = seeded_session();
    let mk = CreateSetup::new(s.world(), Some("Op1"), None).expect("setup");
    s.execute(mk);
    let (name_b, tool_b) = catalog()
        .into_iter()
        .find(|(n, _)| *n != "EM-1000-4FL")
        .expect("second catalog tool");
    s.execute(AddTool::new(s.world(), name_b, tool_b).expect("tool B"));
    s.apply(&Request::SetPartInSpindle { setup: "Op1".into(), holding: Some(sample_holding()) }).expect("holding");
    let rev = s.revision();

    let mismatch = Request::SetTableStation {
        setup: "Op1".into(),
        tool: "EM-1000-4FL".into(),
        station: Some(sample_station(name_b)),
    };
    let err = s.apply(&mismatch).expect_err("mismatched tool must refuse");
    assert!(err.contains("EM-1000-4FL") && err.contains(name_b), "{err}");
    assert_eq!(s.revision(), rev);
    let pis = crate::part_in_spindle::of(s.world(), Some("Op1")).expect("record");
    assert!(pis.stations.is_empty());

    // Matching tool works for both put and remove.
    let put = Request::SetTableStation {
        setup: "Op1".into(),
        tool: "EM-1000-4FL".into(),
        station: Some(sample_station("EM-1000-4FL")),
    };
    assert_eq!(s.apply(&put), Ok(true));
    assert_eq!(crate::part_in_spindle::of(s.world(), Some("Op1")).expect("rec").stations.len(), 1);
    assert_eq!(s.apply(&Request::SetTableStation { setup: "Op1".into(), tool: "EM-1000-4FL".into(), station: None }), Ok(true));
    assert!(crate::part_in_spindle::of(s.world(), Some("Op1")).expect("rec").stations.is_empty());
}
