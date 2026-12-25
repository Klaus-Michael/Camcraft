//! #8784: setup binding on setup-scoped requests, `DeleteEntity` model-user
//! guard, unit invariant after `SetUnits`, and object-only deserialization.
//! Provenance: our own fixtures; no vendor material consulted.

use super::tests::{sample_holding, sample_sheet_job, sample_station, seeded_session};
use super::{LengthUnit, Request};
use crate::commands::{ActivateSetup, CreateOperation, CreateSetup};
use crate::model;
use crate::operation::{
    AreaControls, BoundaryMode, BoundaryShape, ExtraBoundary, FeatureSel, GeoSel, Height, OpParams,
    SrcRef,
};
use crate::session::Session;
use crate::stock::StockShape;
use crate::units::Unit;

const TOOL: &str = "EM-1000-4FL";
const ID_ROT: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

fn two_setup_session() -> Session {
    let mut s = seeded_session();
    let op1 = CreateSetup::new(s.world(), Some("Op1"), None).expect("Op1");
    s.execute(op1);
    let op2 = CreateSetup::new(s.world(), Some("Op2"), None).expect("Op2");
    s.execute(op2);
    // Activate Op1 explicitly so Op2 is non-active.
    let act = ActivateSetup::new(s.world(), Some("Op1")).expect("activate Op1");
    s.execute(act);
    s
}

fn setup_scoped_requests(setup: Option<&str>) -> Vec<Request> {
    let s = setup.map(str::to_owned);
    vec![
        Request::SetStockBox { setup: s.clone(), dx: 50.0, dy: 40.0, dz: 15.0, pos: [0.0; 3], rot: ID_ROT },
        Request::SetStockCylinder { setup: s.clone(), diameter: 30.0, height: 20.0, pos: [0.0; 3], rot: ID_ROT },
        Request::SetStockFromModel { setup: s.clone(), source: "part".into() },
        Request::SetRawStockOnly { setup: s.clone(), raw_only: true },
        Request::SetStockMaterial { setup: s.clone(), material: Some("aluminium_6061".into()) },
        Request::SetWcs { setup: s.clone(), pos: [1.0, 2.0, 3.0], rot: ID_ROT },
        Request::SetWcsFlip { setup: s.clone(), flip: [true, false, false] },
        Request::SetSheetJob { setup: s.clone(), job: Some(sample_sheet_job()) },
        Request::FaceToSize {
            setup: s,
            name: Some("Face1".into()),
            tool: TOOL.into(),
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
fn setup_scoped_requests_refuse_when_setup_does_not_match_active() {
    let mut s = two_setup_session();
    let rev = s.revision();
    // Named non-active setup ("Op2") and null setup must both refuse while "Op1" is active.
    for wrong in [Some("Op2"), None] {
        for req in setup_scoped_requests(wrong) {
            let err = s.apply(&req).expect_err(req.name());
            assert!(err.contains("Op1") && err.contains(req.name()), "{}: {err}", req.name());
            assert_eq!(s.revision(), rev, "refusal must keep revision: {}", req.name());
        }
    }
    assert!(crate::setup::wcs_entity(s.world(), Some("Op1")).is_none());
    assert!(crate::setup::wcs_entity(s.world(), Some("Op2")).is_none());

    // A document with no setups refuses Some("Op1") and accepts None.
    let mut implicit = seeded_session();
    let rev_imp = implicit.revision();
    for req in setup_scoped_requests(Some("Op1")) {
        let err = implicit.apply(&req).expect_err(req.name());
        assert!(err.contains("Op1") && err.contains("no setups"), "{}: {err}", req.name());
        assert_eq!(implicit.revision(), rev_imp, "{}", req.name());
    }

    // Matching the active setup ("Op1") succeeds; activating "Op2" lets requests for "Op2" succeed.
    assert_eq!(s.apply(&Request::SetWcs { setup: Some("Op1".into()), pos: [1.0, 2.0, 3.0], rot: ID_ROT }), Ok(true));
    let act2 = ActivateSetup::new(s.world(), Some("Op2")).expect("activate Op2");
    s.execute(act2);
    assert_eq!(s.apply(&Request::SetWcs { setup: Some("Op2".into()), pos: [4.0, 5.0, 6.0], rot: ID_ROT }), Ok(true));
    let wcs1 = crate::setup::wcs_entity(s.world(), Some("Op1")).expect("Op1 WCS");
    let wcs2 = crate::setup::wcs_entity(s.world(), Some("Op2")).expect("Op2 WCS");
    assert_eq!(model::transform_of(s.world(), &wcs1).expect("loc1").pos.x, 1.0);
    assert_eq!(model::transform_of(s.world(), &wcs2).expect("loc2").pos.x, 4.0);
}

fn face_params() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 8.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(10.0),
        top_z: Some(Height::fixed(12.0)),
        stepdown: Some(1.0),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        picks: Default::default(),
    }
}

#[test]
fn delete_entity_refuses_model_used_by_stock_or_operation() {
    // 1. Model used by FromModel stock.
    let mut s = two_setup_session();
    s.apply(&Request::SetStockFromModel { setup: Some("Op1".into()), source: "part".into() }).expect("stock");
    let rev = s.revision();
    let err = s.apply(&Request::DeleteEntity { name: "part".into() }).expect_err("used by stock");
    assert!(err.contains("part") && err.contains("used by"), "{err}");
    assert_eq!(s.revision(), rev);
    assert!(model::find_by_name(s.world(), "part").is_some());

    // 2. Model used by operation SrcRef::Entity.
    let mut s = seeded_session();
    s.execute(CreateOperation::new(s.world(), "FaceEntity", TOOL, SrcRef::Entity("part".into()), face_params()).expect("op"));
    let rev = s.revision();
    let err = s.apply(&Request::DeleteEntity { name: "part".into() }).expect_err("used by op source");
    assert!(err.contains("part") && err.contains("FaceEntity"), "{err}");
    assert_eq!(s.revision(), rev);
    assert!(model::find_by_name(s.world(), "part").is_some());

    // 3. Model used by operation SrcRef::Selection.
    let mut s = seeded_session();
    let pick = GeoSel { entity: "part".into(), feature: FeatureSel::Face(0) };
    s.execute(CreateOperation::new(s.world(), "FaceSel", TOOL, SrcRef::Selection(vec![pick.clone()]), face_params()).expect("op"));
    let rev = s.revision();
    let err = s.apply(&Request::DeleteEntity { name: "part".into() }).expect_err("used by selection");
    assert!(err.contains("part") && err.contains("FaceSel"), "{err}");
    assert_eq!(s.revision(), rev);
    assert!(model::find_by_name(s.world(), "part").is_some());

    // 4. Model used by operation area picks.
    let mut s = seeded_session();
    s.apply(&Request::SetStockBox { setup: None, dx: 50.0, dy: 40.0, dz: 15.0, pos: [0.0; 3], rot: ID_ROT }).expect("box");
    s.execute(CreateOperation::new(s.world(), "FaceArea", TOOL, SrcRef::Stock, face_params()).expect("op"));
    let op_e = model::find_by_name(s.world(), "FaceArea").expect("op");
    let mut op = model::operation_of(s.world(), &op_e).expect("op");
    op.area = AreaControls {
        extra: vec![ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Picks(vec![pick]) }],
        ..Default::default()
    };
    op_e.entity_view(s.world()).set(op);
    let rev = s.revision();
    let err = s.apply(&Request::DeleteEntity { name: "part".into() }).expect_err("used by area pick");
    assert!(err.contains("part") && err.contains("FaceArea"), "{err}");
    assert_eq!(s.revision(), rev);
    assert!(model::find_by_name(s.world(), "part").is_some());
}

#[test]
fn requests_remain_in_mm_and_mm_per_min_after_set_units_inches() {
    let mut s = seeded_session();
    s.apply(&Request::SetUnits { unit: LengthUnit::Inches }).expect("inches");
    assert_eq!(crate::units::of(s.world()), Unit::Inches);
    s.apply(&Request::FaceToSize {
        setup: None,
        name: Some("FaceIn".into()),
        tool: TOOL.into(),
        stock: Some([50.0, 40.0, 12.0]),
        top_z: 12.0,
        final_z: 10.0,
        stepdown: 1.0,
        stepover: 8.0,
        climb: true,
        feed: 500.0,
        plunge_feed: 100.0,
    })
    .expect("face_to_size");
    let stock_e = crate::setup::stock_entity(s.world(), None).expect("stock");
    assert_eq!(model::stock_def_of(s.world(), &stock_e), Some(StockShape::Box { dx: 50.0, dy: 40.0, dz: 12.0 }));
    let op_e = model::find_by_name(s.world(), "FaceIn").expect("op");
    let op = model::operation_of(s.world(), &op_e).expect("op");
    let OpParams::Face { feed, plunge_feed, stepover, .. } = op.params else {
        panic!("expected Face");
    };
    assert_eq!((feed, plunge_feed, stepover), (500.0, 100.0, 8.0));
}

#[test]
fn json_arrays_without_key_names_are_refused_at_top_level_and_nested_records() {
    let bad_arrays = [
        r#"["undo"]"#,
        r#"["set_units","inches"]"#,
        r#"["set_units",{"unit":"inches"}]"#,
        r#"{"op":"set_part_in_spindle","setup":"Op1","holding":[1,25.0,16.0]}"#,
        r#"{"op":"set_table_station","setup":"Op1","tool":"EM-1000-4FL","station":["EM-1000-4FL",2,"+X","M3"]}"#,
        r#"{"op":"set_sheet_job","setup":"Op1","job":[600.0,400.0,12.0,"top","front_left",0.5,15.0]}"#,
    ];
    for text in bad_arrays {
        let err = Request::from_json(text).expect_err(text).to_string();
        assert!(err.contains("sequence") || err.contains("object"), "{text}: {err}");
    }
    // Fixed-length coordinate/axis arrays in named fields still decode, and valid nested objects still decode.
    let ok = r#"{"op":"set_part_in_spindle","setup":"Op1","holding":{"h_register":1,"stick_out":25.0,"collet_od":16.0}}"#;
    assert_eq!(
        Request::from_json(ok).expect("valid object"),
        Request::SetPartInSpindle { setup: "Op1".into(), holding: Some(sample_holding()) }
    );
    let ok_station = r#"{"op":"set_table_station","setup":"Op1","tool":"EM-1000-4FL","station":{"tool":"EM-1000-4FL","work_offset":2,"side":"+X","spindle":"M3"}}"#;
    assert_eq!(
        Request::from_json(ok_station).expect("valid station object"),
        Request::SetTableStation { setup: "Op1".into(), tool: "EM-1000-4FL".into(), station: Some(sample_station("EM-1000-4FL")) }
    );
    let ok_job = r#"{"op":"set_sheet_job","setup":"Op1","job":{"length":600.0,"width":400.0,"thickness":12.0,"z_zero":"top","xy_zero":"front_left","allowance":0.5,"clamp_clearance":15.0}}"#;
    assert_eq!(
        Request::from_json(ok_job).expect("valid sheet job object"),
        Request::SetSheetJob { setup: Some("Op1".into()), job: Some(sample_sheet_job()) }
    );
}
