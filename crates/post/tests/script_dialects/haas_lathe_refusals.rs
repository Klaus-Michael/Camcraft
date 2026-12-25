//! Refusal tests for `assets/posts/haas-lathe.cps` (#6330): every refusal item
//! listed in issue #6330 ("Refusals") is pinned by a dedicated test verifying
//! a counted diagnostic by name.
//!
//! Gate map: covers assets/posts/haas-lathe.cps, camcraft_post::post::engine.

use camcraft_post::cl::{ArcPlane, CompSide, CycleKind, MoveKind, ThreadHand};
use camcraft_post::machine::{Coolant, HaasControl, Machine};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::cnc_thread::ThreadRec;
use camcraft_post::post::engine;
use serde_json::{json, Value};

const CPS: &str = include_str!("../../../../assets/posts/haas-lathe.cps");

fn mch(control: Option<HaasControl>) -> Value {
    camcraft_post::post::machine::mirror(&Machine {
        model: "Haas ST-10".into(),
        kind: Some("lathe".into()),
        haas_control: control,
        spindle_max: Some(6000.0),
        max_tool_number: Some(12),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M08".into() }],
        ..Default::default()
    })
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec {
        kind,
        x,
        y,
        z,
        feed,
        center: None,
        ccw: false,
        plane: Default::default(),
        abc: None,
    })
}

fn preface(rpm: f64, tool: u32) -> Vec<Record> {
    vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(rpm) },
        Record::Param { name: "WorkOffset".into(), value: json!(1) },
        Record::Tool { number: tool, name: "T1".into() },
        Record::Section { begin: true },
    ]
}

fn expect_refusal(recs: &[Record], control: Option<HaasControl>, opts: Value, needle: &str) {
    match engine::run_with(CPS, &mch(control), &cnc::serialize(recs), &opts) {
        Err(e) => {
            let s = e.to_string();
            assert!(s.to_lowercase().contains(&needle.to_lowercase()), "expected '{needle}' in err: {s}");
        }
        Ok(out) => {
            assert!(
                out.warnings.iter().any(|w| w.to_lowercase().contains(&needle.to_lowercase())),
                "expected '{needle}' in warnings: {:?}\nprogram:\n{}",
                out.warnings,
                out.program
            );
        }
    }
}

#[test]
fn refuses_unstated_units_setting9_setting33_and_ngc_radius_without_g172() {
    let mut r = preface(1000.0, 1);
    r.push(mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None));
    r.push(Record::Section { begin: false });

    expect_refusal(&r, Some(HaasControl::Ngc), json!({ "setting9Units": "unstated" }), "Setting 9");
    expect_refusal(&r, Some(HaasControl::Ngc), json!({ "Units": "inch", "setting9Units": "mm" }), "Setting 9");
    expect_refusal(&r, Some(HaasControl::Ngc), json!({ "setting33Mode": "yasnac" }), "YASNAC");
    expect_refusal(
        &r,
        Some(HaasControl::Ngc),
        json!({ "setting285Mode": "radius", "ngcDiameterCode": false }),
        "G172",
    );
}

#[test]
fn refuses_work_offsets_above_105_and_classic_extended_without_v502() {
    let mut r = preface(1000.0, 1);
    r[1] = Record::Param { name: "WorkOffset".into(), value: json!(106) };
    r.push(mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None));
    r.push(Record::Section { begin: false });
    expect_refusal(&r, Some(HaasControl::Ngc), Value::Null, "105");

    r[1] = Record::Param { name: "WorkOffset".into(), value: json!(7) };
    expect_refusal(&r, Some(HaasControl::Classic), Value::Null, "v5.02");
}

#[test]
fn refuses_turret_station_above_capacity_and_offset_above_50() {
    let mut over_station = preface(1000.0, 13);
    over_station.push(mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None));
    over_station.push(Record::Section { begin: false });
    expect_refusal(&over_station, Some(HaasControl::Ngc), Value::Null, "maximum 12");

    let mut over_opt_station = preface(1000.0, 11);
    over_opt_station.push(mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None));
    over_opt_station.push(Record::Section { begin: false });
    expect_refusal(&over_opt_station, Some(HaasControl::Ngc), json!({ "turretStations": 10 }), "turret capacity");

    let mut over_offset = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        Record::Param { name: "ToolOffset".into(), value: json!(51) },
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None),
        Record::Section { begin: false },
    ];
    expect_refusal(&over_offset, Some(HaasControl::Ngc), Value::Null, "1-50");
    over_offset.clear();
}

#[test]
fn refuses_classic_full_circle_helical_g17_arc_and_mismatched_arc_radii() {
    let mut full = preface(1000.0, 1);
    full.push(mv(MoveKind::Rapid, 10.0, 0.0, 0.0, None));
    full.push(Record::Move(MoveRec {
        kind: MoveKind::Feed,
        x: 10.0,
        y: 0.0,
        z: 0.0,
        feed: Some(100.0),
        center: Some((12.0, 0.0)),
        ccw: false,
        plane: ArcPlane::Xz,
        abc: None,
    }));
    full.push(Record::Section { begin: false });
    expect_refusal(&full, Some(HaasControl::Classic), Value::Null, "full-circle");

    let mut helix = preface(1000.0, 1);
    helix.push(mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None));
    helix.push(Record::Move(MoveRec {
        kind: MoveKind::Feed,
        x: 0.0,
        y: 10.0,
        z: 3.0,
        feed: Some(100.0),
        center: Some((0.0, 0.0)),
        ccw: false,
        plane: ArcPlane::Xy,
        abc: None,
    }));
    helix.push(Record::Section { begin: false });
    expect_refusal(&helix, Some(HaasControl::Ngc), Value::Null, "helical");

    let mut g17 = preface(1000.0, 1);
    g17.push(mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None));
    g17.push(Record::Move(MoveRec {
        kind: MoveKind::Feed,
        x: 0.0,
        y: 10.0,
        z: 5.0,
        feed: Some(100.0),
        center: Some((0.0, 0.0)),
        ccw: false,
        plane: ArcPlane::Xy,
        abc: None,
    }));
    g17.push(Record::Section { begin: false });
    expect_refusal(&g17, Some(HaasControl::Ngc), Value::Null, "G17");

    let mut bad_rad = preface(1000.0, 1);
    bad_rad.push(mv(MoveKind::Rapid, 10.0, 0.0, 0.0, None));
    bad_rad.push(Record::Move(MoveRec {
        kind: MoveKind::Feed,
        x: 15.0,
        y: 0.0,
        z: -2.0,
        feed: Some(100.0),
        center: Some((12.0, 0.0)),
        ccw: false,
        plane: ArcPlane::Xz,
        abc: None,
    }));
    bad_rad.push(Record::Section { begin: false });
    expect_refusal(&bad_rad, Some(HaasControl::Ngc), Value::Null, "start radius and end radius");
}

#[test]
fn refuses_comp_on_arc_and_short_comp_departure() {
    let mut comp_arc = preface(1000.0, 1);
    comp_arc.push(mv(MoveKind::Rapid, 10.0, 0.0, 0.0, None));
    comp_arc.push(Record::Comp { side: Some(CompSide::Right), radius_mm: 0.8, wear: false });
    comp_arc.push(Record::Move(MoveRec {
        kind: MoveKind::Feed,
        x: 12.0,
        y: 0.0,
        z: -2.0,
        feed: Some(120.0),
        center: Some((12.0, 0.0)),
        ccw: false,
        plane: ArcPlane::Xz,
        abc: None,
    }));
    comp_arc.push(Record::Section { begin: false });
    expect_refusal(&comp_arc, Some(HaasControl::Ngc), Value::Null, "G02/G03");

    let mut short_dep = preface(1000.0, 1);
    short_dep.push(mv(MoveKind::Rapid, 12.0, 0.0, 2.0, None));
    short_dep.push(Record::Comp { side: Some(CompSide::Right), radius_mm: 1.0, wear: false });
    short_dep.push(mv(MoveKind::Feed, 10.0, 0.0, 0.0, Some(120.0)));
    short_dep.push(Record::Comp { side: None, radius_mm: 1.0, wear: false });
    short_dep.push(mv(MoveKind::Feed, 10.5, 0.0, 0.0, Some(120.0))); // 0.5 mm < 2 * 1.0 mm
    short_dep.push(Record::Section { begin: false });
    expect_refusal(&short_dep, Some(HaasControl::Ngc), Value::Null, "twice the nose radius");
}

#[test]
fn refuses_threading_in_g96_and_thread_feed_over_300_ipm() {
    let thread_rec = |lead: f64| {
        Record::Thread(Some(ThreadRec {
            start: [11.0, 0.0, 3.0],
            end: [9.08, 0.0, -20.0],
            major_diameter: 20.0,
            minor_diameter: 18.16,
            lead,
            height: 0.92,
            first_depth: 0.25,
            min_depth: 0.05,
            finish_allowance: 0.05,
            infeed_angle: 60.0,
            spring_passes: 1,
            pull_out: 0.0,
            hand: ThreadHand::Right,
            alternating: false,
            repeat_each_depth: false,
            chip_break_dips: false,
            start_in_air: true,
            taper: 0.0,
        }))
    };

    let css_thread = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
        Record::Param { name: "SurfaceSpeed".into(), value: json!(150.0) },
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        thread_rec(1.5),
        Record::Thread(None),
        Record::Section { begin: false },
    ];
    expect_refusal(&css_thread, Some(HaasControl::Ngc), json!({ "Threading": "G76" }), "G96");

    // 4000 rpm * 2.54 mm (0.1 in) = 400 in/min > 300 in/min.
    let fast_thread = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(4000.0) },
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        thread_rec(2.54),
        Record::Thread(None),
        Record::Section { begin: false },
    ];
    expect_refusal(&fast_thread, Some(HaasControl::Ngc), json!({ "Threading": "G76" }), "300 in/min");
}

#[test]
fn refuses_zero_peck_tap_without_rigid_left_hand_tap_live_secondary_dnc_and_long_block() {
    let mut bad_peck = preface(1000.0, 1);
    bad_peck.push(mv(MoveKind::Rapid, 0.0, 0.0, 2.0, None));
    bad_peck.push(Record::Cycle(CycleRec {
        kind: CycleKind::Peck,
        x: 0.0,
        y: 0.0,
        r_z: 2.0,
        bottom_z: -10.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: 1,
        feed: Some(100.0),
    }));
    bad_peck.push(Record::Section { begin: false });
    expect_refusal(&bad_peck, Some(HaasControl::Ngc), Value::Null, "positive peck");

    let mut tap = preface(500.0, 1);
    tap.push(mv(MoveKind::Rapid, 0.0, 0.0, 2.0, None));
    tap.push(Record::Cycle(CycleRec {
        kind: CycleKind::Tap,
        x: 0.0,
        y: 0.0,
        r_z: 2.0,
        bottom_z: -10.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: 1,
        feed: Some(500.0),
    }));
    tap.push(Record::Section { begin: false });
    expect_refusal(&tap, Some(HaasControl::Ngc), Value::Null, "rigid tapping");

    let mut lh_tap = vec![Record::Param { name: "TapHand".into(), value: json!("left") }];
    lh_tap.extend(tap.clone());
    expect_refusal(&lh_tap, Some(HaasControl::Ngc), json!({ "rigidTapping": true }), "left-hand");

    let mut live = vec![Record::Param { name: "LiveTool".into(), value: json!(true) }];
    live.extend(preface(1000.0, 1));
    live.push(mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None));
    live.push(Record::Section { begin: false });
    expect_refusal(&live, Some(HaasControl::Ngc), Value::Null, "live");

    let mut secondary = vec![Record::Param { name: "SecondarySpindle".into(), value: json!(true) }];
    secondary.extend(preface(1000.0, 1));
    secondary.push(mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None));
    secondary.push(Record::Section { begin: false });
    expect_refusal(&secondary, Some(HaasControl::Ngc), Value::Null, "secondary spindle");

    let mut dnc = vec![Record::Param { name: "StockRemovalCycle".into(), value: json!("G71") }];
    dnc.extend(preface(1000.0, 1));
    dnc.push(mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None));
    dnc.push(Record::Section { begin: false });
    expect_refusal(&dnc, Some(HaasControl::Ngc), json!({ "dncMode": true }), "DNC");

    let mut long_blk = preface(1000.0, 1);
    long_blk.push(mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None));
    long_blk.push(Record::Section { begin: false });
    expect_refusal(&long_blk, Some(HaasControl::Ngc), json!({ "maxBlockLength": 15 }), "exceeds maximum block length");

    let mut ttc = vec![Record::Param { name: "Coolant".into(), value: json!("through-tool") }];
    ttc.extend(preface(1000.0, 1));
    ttc.push(mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None));
    ttc.push(Record::Section { begin: false });
    expect_refusal(&ttc, Some(HaasControl::Ngc), Value::Null, "through-tool");
}
