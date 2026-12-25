//! Dialect pinning suite for Siemens Sinumerik 801T / 808D turning post
//! (`assets/posts/sinumerik-lathe.cps`) - issue #6332.
//!
//! Provenance: Sinumerik 801 Operation and Programming Turning (A5E00702070, 11/2005),
//! Sinumerik 808D Programming and Operating Manual Turning (6FC5398-5DP10-0BA7, 07/2018),
//! Sinumerik 808D ADVANCED ISO Turning/Milling (12/2018).

mod cycles_and_notes;
mod dry_run;
mod refusals;
mod refusals_cycles;
mod refusals_thread_and_plane;

use camcraft_post::cl::{ArcPlane, CompSide, MoveKind};
use camcraft_post::post::{ProgramId, cnc, engine};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub(super) fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

pub(super) fn cps() -> String {
    std::fs::read_to_string(repo("assets/posts/sinumerik-lathe.cps")).expect("sinumerik-lathe.cps")
}

pub(super) fn lathe_mch() -> Value {
    json!({
        "name": "SINUMERIK LATHE",
        "kind": "lathe",
        "units": "mm",
        "spindleMax": 4000.0,
        "rapidRate": 12000.0,
        "feedRateMax": 4000.0,
        "rigidTapping": true,
        "safeRetractZ": 0.0,
        "coolants": [{ "name": "Flood", "mCode": "M8" }],
        "capabilities": {
            "toolChangeMode": "direct",
            "toolChangeFixedPoint": 1,
            "spindleEncoder": true,
            "positionControlledSpindle": true
        }
    })
}

pub(super) fn param(name: &str, value: Value) -> cnc::Record {
    cnc::Record::Param {
        name: name.into(),
        value,
    }
}

pub(super) fn mv(kind: MoveKind, x: f64, z: f64, feed: Option<f64>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec {
        kind,
        x,
        y: 0.0,
        z,
        feed,
        center: None,
        ccw: false,
        plane: ArcPlane::Xz,
        abc: None,
    })
}

pub(super) fn run(mch: &Value, stream: &str, opts: &Value) -> engine::PostOutput {
    engine::run_with(&cps(), mch, stream, opts).expect("engine runs")
}

pub(super) fn run_id(
    mch: &Value,
    stream: &str,
    opts: &Value,
    id: &ProgramId,
) -> engine::PostOutput {
    engine::run_program_with(&cps(), mch, stream, opts, id).expect("engine runs")
}

pub(super) fn simple_turn(extra: Vec<cnc::Record>) -> String {
    let mut recs = vec![
        param("OperationName", json!("Face1")),
        param("SpindleSpeed", json!(1200.0)),
        param("WorkOffset", json!(1)),
    ];
    recs.extend(extra);
    recs.push(cnc::Record::Tool {
        number: 1,
        name: "CNMG".into(),
    });
    recs.push(cnc::Record::Section { begin: true });
    recs.push(mv(MoveKind::Rapid, 22.0, 2.0, None));
    recs.push(mv(MoveKind::Feed, 0.0, 0.0, Some(240.0)));
    recs.push(mv(MoveKind::Rapid, 22.0, 2.0, None));
    recs.push(cnc::Record::Section { begin: false });
    cnc::serialize(&recs)
}

#[test]
fn frame_safe_start_and_units_on_808d_and_801t() {
    let mch = lathe_mch();
    let id808 = ProgramId {
        comment: "PART_SHAFT_01".into(),
        ..Default::default()
    };
    let out808 = run_id(
        &mch,
        &simple_turn(vec![param("SetupName", json!("S1 %&'?!"))]),
        &json!({"variant": "808d"}),
        &id808,
    );
    assert!(out808.warnings.is_empty(), "{:?}", out808.warnings);
    let p = &out808.program;
    assert!(
        !p.contains('%')
            && !p.contains('&')
            && !p.contains('\'')
            && !p.contains('?')
            && !p.contains('!'),
        "{p}"
    );
    assert!(p.starts_with("; PART_SHAFT_01.MPF\n"), "{p}");
    assert!(p.contains("N10 G290\n"), "{p}");
    assert!(
        p.contains("N20 G18 G90 DIAMON G95 G40 G60 G710 G54\n"),
        "{p}"
    );
    assert!(p.contains("G75 FP=1 X=0 Z=0\n"), "{p}");
    assert!(p.contains("T1 D1\n"), "{p}");
    assert!(p.contains("X44.000 Z2.000"), "{p}");
    assert!(p.lines().last().unwrap().ends_with(" M2"), "{p}");
    assert!(!p.contains("M30"), "{p}");

    // Inch on 808D writes G700 and 4 decimal places.
    let out_in = run_id(
        &mch,
        &simple_turn(vec![]),
        &json!({"variant": "808d", "Units": "inch"}),
        &id808,
    );
    assert!(out_in.warnings.is_empty(), "{:?}", out_in.warnings);
    assert!(out_in.program.contains("G700 G54\n"), "{}", out_in.program);
    assert!(out_in.program.contains("X1.7323"), "{}", out_in.program);

    // 801T frame: 8-char name, no G290, G23, G71, G75 X0.000 Z0.000, M2, no $.
    let id801 = ProgramId {
        comment: "AB_123".into(),
        ..Default::default()
    };
    let out801 = run_id(
        &mch,
        &simple_turn(vec![param("SetupName", json!("COST $50"))]),
        &json!({"variant": "801t"}),
        &id801,
    );
    assert!(out801.warnings.is_empty(), "{:?}", out801.warnings);
    let p801 = &out801.program;
    assert!(p801.starts_with("; AB_123\n"), "{p801}");
    assert!(!p801.contains('$'), "801T forbids $: {p801}");
    assert!(!p801.contains("G290"), "{p801}");
    assert!(
        p801.contains("N10 G18 G90 G23 G95 G40 G60 G71 G54\n"),
        "{p801}"
    );
    assert!(p801.contains("G75 X0.000 Z0.000\n"), "{p801}");
    assert!(p801.lines().last().unwrap().ends_with(" M2"), "{p801}");
}

#[test]
fn motion_quadrant_cr_arcs_comp_css_and_m6_tool_change() {
    let mch = lathe_mch();
    // 180-degree XZ arc splits into two 90-degree CR= blocks; comp on/off in G1 with X and Z.
    let recs = vec![
        param("OperationName", json!("Finish")),
        param("SurfaceSpeed", json!(180.0)),
        param("MaxSpindleSpeed", json!(2500.0)),
        param("SpindleSpeed", json!(1500.0)),
        param("WorkOffset", json!(2)),
        cnc::Record::Tool {
            number: 3,
            name: "VNMG".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 5.0, None),
        cnc::Record::Comp {
            side: Some(CompSide::Left),
            radius_mm: 0.4,
            wear: true,
        },
        mv(MoveKind::Feed, 10.0, 0.0, Some(300.0)),
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Feed,
            x: 10.0,
            y: 0.0,
            z: -20.0,
            feed: Some(300.0),
            center: Some((10.0, -10.0)),
            ccw: false,
            plane: ArcPlane::Xz,
            abc: None,
        }),
        cnc::Record::Comp {
            side: None,
            radius_mm: 0.0,
            wear: false,
        },
        mv(MoveKind::Feed, 20.0, -20.0, Some(300.0)),
        cnc::Record::Section { begin: false },
    ];
    let out = run(
        &mch,
        &cnc::serialize(&recs),
        &json!({"variant": "808d", "toolChangeMode": "m6"}),
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let p = &out.program;
    assert!(p.contains("T3 D1 M6\n"), "{p}");
    assert!(p.contains("G96 S180 LIMS=2500\n"), "{p}");
    assert!(p.contains("G1 G41 X20.000 Z0.000 F0.200\n"), "{p}");
    assert_eq!(
        p.matches("CR=10.000").count(),
        2,
        "180-deg arc must split at quadrant:\n{p}"
    );
    assert!(
        !p.contains("CHF=") && !p.contains("RND=") && !p.contains("CHR="),
        "{p}"
    );
    assert!(p.contains("G1 G40 X40.000 Z-20.000 F0.200\n"), "{p}");
    assert!(p.contains("M5\n") && p.contains("G97\n"), "{p}");
}
