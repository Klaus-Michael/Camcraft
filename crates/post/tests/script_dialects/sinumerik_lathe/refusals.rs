//! Refusal tests for every item in issue #6332 "Refusals".

use super::{cps, lathe_mch, mv, param, run, run_id, simple_turn};
use camcraft_post::cl::{ArcPlane, CompSide, MoveKind};
use camcraft_post::post::{ProgramId, cnc, engine};
use serde_json::json;

pub(super) fn assert_refused(out: &engine::PostOutput, needle: &str) {
    assert!(
        out.warnings
            .iter()
            .any(|w| w.to_lowercase().contains(&needle.to_lowercase())),
        "expected refusal containing {needle:?}, got warnings: {:?}\nprogram:\n{}",
        out.warnings,
        out.program
    );
}

#[test]
fn refuses_iso_dialect_802_units_names_and_block_length() {
    let mch = lathe_mch();
    let s = simple_turn(vec![]);

    assert_refused(
        &run(&mch, &s, &json!({"variant": "808d-iso"})),
        "iso dialect",
    );
    assert_refused(
        &run(&mch, &s, &json!({"useIsoDialect": true})),
        "iso dialect",
    );
    assert_refused(&run(&mch, &s, &json!({"variant": "802"})), "802");

    let mut m802 = mch.clone();
    m802["name"] = json!("EMCO 802D LATHE");
    assert_refused(&run(&m802, &s, &json!({"variant": "808d"})), "802");

    // Unstated/invalid document units & 801T inch on metric basic system
    for bad_unit in ["", "cubits"] {
        match engine::run_with(&cps(), &mch, &s, &json!({"Units": bad_unit})) {
            Err(e) => assert!(!e.to_string().is_empty()),
            Ok(out) => assert_refused(&out, "unit"),
        }
    }
    assert_refused(
        &run(&mch, &s, &json!({"variant": "801t", "Units": "inch"})),
        "801t inch",
    );
    // 801T inch succeeds when the stated basic system is inch or convert-mm is selected
    assert!(
        run(
            &mch,
            &s,
            &json!({"variant": "801t", "Units": "inch", "basicSystem801t": "inch"})
        )
        .warnings
        .is_empty()
    );
    assert!(
        run(
            &mch,
            &s,
            &json!({"variant": "801t", "Units": "inch", "inch801tMode": "convert-mm"})
        )
        .warnings
        .is_empty()
    );

    // Program name rules: 801T (>8 chars or non-letter start), 808D (>24 chars)
    let bad801 = ProgramId {
        comment: "1BADNAME".into(),
        ..Default::default()
    };
    assert_refused(
        &run_id(&mch, &s, &json!({"variant": "801t"}), &bad801),
        "801t program name",
    );
    let long801 = ProgramId {
        comment: "TOOLONGNAME".into(),
        ..Default::default()
    };
    assert_refused(
        &run_id(&mch, &s, &json!({"variant": "801t"}), &long801),
        "801t program name",
    );
    let long808 = ProgramId {
        comment: "A_VERY_LONG_PROGRAM_NAME_OVER_24_CHARS".into(),
        ..Default::default()
    };
    assert_refused(
        &run_id(&mch, &s, &json!({"variant": "808d"}), &long808),
        "808d program name",
    );

    // Block > 127 chars refused
    let big_block = format!(
        "{}\nfunction onOpen() {{ variant = \"801t\"; useN = true; block([\"{}\"]); }}\nfunction onClose() {{}}\n",
        cps(),
        "X100.000 ".repeat(16).trim()
    );
    let over = engine::run(&big_block, &mch, "").expect("runs");
    assert_refused(&over, "127-character");
}

#[test]
fn refuses_tool_change_mode_fixed_point_offsets_tools_and_coolant() {
    let mch = lathe_mch();
    let s = simple_turn(vec![]);

    // Missing tool change mode
    let mut no_tc = mch.clone();
    no_tc["capabilities"]
        .as_object_mut()
        .unwrap()
        .remove("toolChangeMode");
    assert_refused(&run(&no_tc, &s, &json!({})), "tool change mode");

    // Missing safe tool change fixed point (G75)
    let mut no_fp = mch.clone();
    no_fp.as_object_mut().unwrap().remove("safeRetractZ");
    no_fp["capabilities"]
        .as_object_mut()
        .unwrap()
        .remove("toolChangeFixedPoint");
    assert_refused(&run(&no_fp, &s, &json!({})), "fixed point for g75");

    // Work offsets: >4 on 801T, >6 on 808D without MD28080, >MD28080 with it
    assert_refused(
        &run(
            &mch,
            &simple_turn(vec![param("WorkOffset", json!(5))]),
            &json!({"variant": "801t"}),
        ),
        "801t limit of 4",
    );
    assert_refused(
        &run(
            &mch,
            &simple_turn(vec![param("WorkOffset", json!(7))]),
            &json!({"variant": "808d"}),
        ),
        "md28080",
    );
    assert!(
        run(
            &mch,
            &simple_turn(vec![param("WorkOffset", json!(7))]),
            &json!({"variant": "808d", "workOffsetCount": 10})
        )
        .warnings
        .is_empty()
    );
    assert_refused(
        &run(
            &mch,
            &simple_turn(vec![param("WorkOffset", json!(11))]),
            &json!({"variant": "808d", "workOffsetCount": 10}),
        ),
        "md28080",
    );

    // Tool number out of range / above turret size / D > 9
    let s_t5 = s.replace("TOOL 1 CNMG", "TOOL 5 CNMG");
    assert_refused(&run(&mch, &s_t5, &json!({"turretSize": 4})), "turret size");
    let s_tbig = s.replace("TOOL 1 CNMG", "TOOL 32001 CNMG");
    assert_refused(&run(&mch, &s_tbig, &json!({})), "1-32000");
    assert_refused(&run(&mch, &s, &json!({"toolOffsetNumber": 10})), "d1-d9");

    // Tool memory limit: >8 distinct tools on 801T
    let mut recs = vec![
        param("SpindleSpeed", json!(1000.0)),
        param("WorkOffset", json!(1)),
    ];
    for t in 1..=9 {
        recs.push(cnc::Record::Tool {
            number: t,
            name: format!("T{t}"),
        });
        recs.push(cnc::Record::Section { begin: true });
        recs.push(mv(MoveKind::Rapid, 20.0, 2.0, None));
        recs.push(cnc::Record::Section { begin: false });
    }
    assert_refused(
        &run(&mch, &cnc::serialize(&recs), &json!({"variant": "801t"})),
        "8 tools",
    );

    // Coolant request when machine states no coolant M codes
    let mut no_cool = mch.clone();
    no_cool["coolants"] = json!([]);
    assert_refused(&run(&no_cool, &s, &json!({})), "coolant m codes");
}

#[test]
fn refuses_bad_arcs_comp_css_lims_threads_and_frames() {
    let mch = lathe_mch();

    // G17 arc (non-thread XY arc)
    let xy_arc = cnc::serialize(&[
        param("SpindleSpeed", json!(1000.0)),
        param("WorkOffset", json!(1)),
        cnc::Record::Tool {
            number: 1,
            name: "T1".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, None),
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Feed,
            x: 0.0,
            y: 10.0,
            z: 0.0,
            feed: Some(200.0),
            center: Some((0.0, 0.0)),
            ccw: true,
            plane: ArcPlane::Xy,
            abc: None,
        }),
        cnc::Record::Section { begin: false },
    ]);
    assert_refused(&run(&mch, &xy_arc, &json!({})), "g17");

    // Helical / G19 off-meridian arc
    let g19_arc = cnc::serialize(&[
        param("SpindleSpeed", json!(1000.0)),
        param("WorkOffset", json!(1)),
        cnc::Record::Tool {
            number: 1,
            name: "T1".into(),
        },
        cnc::Record::Section { begin: true },
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Rapid,
            x: 5.0,
            y: 10.0,
            z: 0.0,
            feed: None,
            center: None,
            ccw: false,
            plane: ArcPlane::Yz,
            abc: None,
        }),
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Feed,
            x: 5.0,
            y: 0.0,
            z: -10.0,
            feed: Some(200.0),
            center: Some((0.0, 0.0)),
            ccw: true,
            plane: ArcPlane::Yz,
            abc: None,
        }),
        cnc::Record::Section { begin: false },
    ]);
    assert_refused(&run(&mch, &g19_arc, &json!({})), "g19");

    // Full circle in one block
    let full = cnc::serialize(&[
        param("SpindleSpeed", json!(1000.0)),
        param("WorkOffset", json!(1)),
        cnc::Record::Tool {
            number: 1,
            name: "T1".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, None),
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Feed,
            x: 10.0,
            y: 0.0,
            z: 0.0,
            feed: Some(200.0),
            center: Some((10.0, -5.0)),
            ccw: false,
            plane: ArcPlane::Xz,
            abc: None,
        }),
        cnc::Record::Section { begin: false },
    ]);
    assert_refused(&run(&mch, &full, &json!({})), "full circle");

    // Arc start/end radii disagree (start r=5, end r=6)
    let bad_rad = cnc::serialize(&[
        param("SpindleSpeed", json!(1000.0)),
        param("WorkOffset", json!(1)),
        cnc::Record::Tool {
            number: 1,
            name: "T1".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, None),
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Feed,
            x: 16.0,
            y: 0.0,
            z: -5.0,
            feed: Some(200.0),
            center: Some((10.0, -5.0)),
            ccw: false,
            plane: ArcPlane::Xz,
            abc: None,
        }),
        cnc::Record::Section { begin: false },
    ]);
    assert_refused(&run(&mch, &bad_rad, &json!({})), "do not agree");

    // G2/G3 on comp engage block
    let comp_arc = cnc::serialize(&[
        param("SpindleSpeed", json!(1000.0)),
        param("WorkOffset", json!(1)),
        cnc::Record::Tool {
            number: 1,
            name: "T1".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, None),
        cnc::Record::Comp {
            side: Some(CompSide::Left),
            radius_mm: 0.4,
            wear: false,
        },
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Feed,
            x: 15.0,
            y: 0.0,
            z: -5.0,
            feed: Some(200.0),
            center: Some((15.0, 0.0)),
            ccw: false,
            plane: ArcPlane::Xz,
            abc: None,
        }),
        cnc::Record::Section { begin: false },
    ]);
    assert_refused(&run(&mch, &comp_arc, &json!({})), "nose compensation");

    // G96 without max speed & LIMS > machine max
    let mut no_smax = mch.clone();
    no_smax["spindleMax"] = json!(0.0);
    assert_refused(
        &run(
            &no_smax,
            &simple_turn(vec![param("SurfaceSpeed", json!(180.0))]),
            &json!({}),
        ),
        "lims",
    );
    assert_refused(
        &run(
            &mch,
            &simple_turn(vec![
                param("SurfaceSpeed", json!(180.0)),
                param("MaxSpindleSpeed", json!(6000.0)),
            ]),
            &json!({}),
        ),
        "exceeds machine maximum",
    );

    // Frame commands & 801T LCYC
    assert_refused(
        &run(
            &mch,
            &simple_turn(vec![]),
            &json!({"WcsRotation": "control"}),
        ),
        "frame commands",
    );
    assert_refused(
        &run(
            &mch,
            &simple_turn(vec![]),
            &json!({"variant": "801t", "lcycOutput": true}),
        ),
        "lcyc",
    );
}
