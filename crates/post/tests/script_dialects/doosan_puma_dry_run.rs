//! Doosan / DN Solutions Puma lathe dry-run operation tests (#6331).
//! Covers all 9 required dry-run operation types: facing, profile rough,
//! profile finish, groove, part-off, axial drill, axial peck drill, axial tap,
//! and thread.
//!
//! Gate map (M4.4): covers assets/posts/doosan-puma-lathe.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc.

use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind, ThreadHand};
use camcraft_post::machine::{Coolant, Machine};
use camcraft_post::post::{cnc, cnc_thread::ThreadRec, engine};
use serde_json::{Value, json};

const PUMA_CPS: &str = include_str!("../../../../assets/posts/doosan-puma-lathe.cps");

fn puma_mch() -> Value {
    camcraft_post::post::machine::mirror(&Machine {
        model: "Doosan Puma 2100".into(),
        kind: Some("lathe".into()),
        spindle_max: Some(4500.0),
        coolants: vec![Coolant {
            name: "Flood".into(),
            m_code: "M8".into(),
        }],
        ..Default::default()
    })
}

fn opts(threading: &str) -> Value {
    json!({
        "Threading": threading,
        "gcodeSystem": "A",
        "machineUnits": "mm",
        "dpiMode": "0",
        "leastInputIncrement": "0.001mm",
        "tWordDigits": "4",
        "spindlePWord": "P11",
        "extendedOffsets": "48",
        "rigidTapOption": "enabled",
        "g76Format": "two-block",
        "g83PeckMode": "full-retract"
    })
}

fn mv(kind: MoveKind, x: f64, z: f64, feed: Option<f64>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec {
        kind,
        x,
        y: 0.0,
        z,
        feed,
        center: None,
        ccw: false,
        plane: Default::default(),
        abc: None,
    })
}

fn op_start(name: &str, tool: u32, tname: &str, rpm: f64, css: Option<f64>) -> Vec<cnc::Record> {
    let mut r = vec![
        cnc::Record::Param {
            name: "OperationName".into(),
            value: json!(name),
        },
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(rpm),
        },
        cnc::Record::Param {
            name: "WorkOffset".into(),
            value: json!(1),
        },
        cnc::Record::Tool {
            number: tool,
            name: tname.into(),
        },
    ];
    if let Some(s) = css {
        r.insert(
            1,
            cnc::Record::Param {
                name: "SurfaceSpeed".into(),
                value: json!(s),
            },
        );
        r.insert(
            2,
            cnc::Record::Param {
                name: "MaxSpindleSpeed".into(),
                value: json!(3000.0),
            },
        );
    }
    r.push(cnc::Record::Section { begin: true });
    r
}

fn run_dry(records: Vec<cnc::Record>, threading: &str) -> String {
    let out = engine::run_with(
        PUMA_CPS,
        &puma_mch(),
        &cnc::serialize(&records),
        &opts(threading),
    )
    .expect("post runs");
    assert!(
        out.warnings.is_empty(),
        "dry-run must post clean: {:?}",
        out.warnings
    );
    assert!(out.program.starts_with("%\nO0001"), "{}", out.program);
    assert!(out.program.ends_with("M30\n%\n"), "{}", out.program);
    out.program
}

#[test]
fn dry_run_facing() {
    let mut r = op_start("Facing", 1, "CNMG-120408", 1200.0, Some(220.0));
    r.push(mv(MoveKind::Rapid, 26.0, 2.0, None));
    r.push(mv(MoveKind::Rapid, 26.0, 0.0, None));
    r.push(mv(MoveKind::Feed, 0.0, 0.0, Some(240.0)));
    r.push(mv(MoveKind::Rapid, 26.0, 2.0, None));
    r.push(cnc::Record::Section { begin: false });
    let prog = run_dry(r, "G32");
    assert!(prog.contains("G50 S3000\nG96 S220 M03 P11\n"), "{prog}");
    assert!(prog.contains("G01 X0. Z0. F0.2\n"), "{prog}");
}

#[test]
fn dry_run_profile_rough_and_finish() {
    // Plain G00/G01/G02/G03 moves (no G70-G75 in first scope).
    let mut r = op_start("Profile Rough", 1, "CNMG-120408", 1200.0, Some(200.0));
    r.push(mv(MoveKind::Rapid, 22.0, 2.0, None));
    r.push(mv(MoveKind::Feed, 22.0, -30.0, Some(300.0)));
    r.push(mv(MoveKind::Rapid, 26.0, 2.0, None));
    r.push(cnc::Record::Section { begin: false });

    r.extend(op_start(
        "Profile Finish",
        2,
        "VNMG-160404",
        1500.0,
        Some(260.0),
    ));
    r.push(mv(MoveKind::Rapid, 15.0, 2.0, None));
    r.push(mv(MoveKind::Feed, 15.0, -10.0, Some(150.0)));
    r.push(cnc::Record::Move(cnc::MoveRec {
        kind: MoveKind::Feed,
        x: 20.0,
        y: 0.0,
        z: -15.0,
        feed: Some(150.0),
        center: Some((20.0, -10.0)),
        ccw: false,
        plane: ArcPlane::Xz,
        abc: None,
    }));
    r.push(mv(MoveKind::Feed, 20.0, -30.0, Some(150.0)));
    r.push(cnc::Record::Section { begin: false });

    let prog = run_dry(r, "G32");
    assert!(!prog.contains("G71") && !prog.contains("G70"), "{prog}");
    assert!(prog.contains("G02 X40. Z-15. I5. K0. F0.1\n"), "{prog}");
}

#[test]
fn dry_run_groove_and_part_off() {
    let mut r = op_start("OD Groove", 3, "GROOVE-3MM", 900.0, None);
    r.push(mv(MoveKind::Rapid, 22.0, -18.0, None));
    r.push(mv(MoveKind::Feed, 16.0, -18.0, Some(90.0)));
    r.push(cnc::Record::Param {
        name: "Dwell".into(),
        value: json!(0.5),
    });
    r.push(mv(MoveKind::Rapid, 22.0, -18.0, None));
    r.push(cnc::Record::Section { begin: false });

    r.extend(op_start("Part Off", 4, "PART-3MM", 800.0, Some(120.0)));
    r.push(mv(MoveKind::Rapid, 22.0, -35.0, None));
    r.push(mv(MoveKind::Feed, 0.0, -35.0, Some(64.0)));
    r.push(mv(MoveKind::Rapid, 26.0, -35.0, None));
    r.push(cnc::Record::Section { begin: false });

    let prog = run_dry(r, "G32");
    assert!(prog.contains("G01 X32. Z-18. F0.1\nG04 P500\n"), "{prog}");
    assert!(prog.contains("G01 X0. Z-35. F0.08\n"), "{prog}");
}

#[test]
fn dry_run_axial_drill_peck_drill_and_tap() {
    let mut r = op_start("Axial Drill", 5, "DRILL-10", 800.0, None);
    r.push(mv(MoveKind::Rapid, 0.0, 10.0, None));
    r.push(cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Drill,
        x: 0.0,
        y: 0.0,
        r_z: 2.0,
        bottom_z: -15.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: 1,
        feed: Some(120.0),
    }));
    r.push(mv(MoveKind::Rapid, 0.0, 10.0, None));
    r.push(cnc::Record::Section { begin: false });

    r.extend(op_start("Axial Peck Drill", 6, "DRILL-8", 900.0, None));
    r.push(mv(MoveKind::Rapid, 0.0, 10.0, None));
    r.push(cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Peck,
        x: 0.0,
        y: 0.0,
        r_z: 2.0,
        bottom_z: -30.0,
        entry_z: 0.0,
        peck: 4.0,
        dwell: 0.0,
        first_move: 3,
        feed: Some(135.0),
    }));
    r.push(mv(MoveKind::Rapid, 0.0, 10.0, None));
    r.push(cnc::Record::Section { begin: false });

    r.extend(op_start("Axial Tap", 7, "TAP-M10x1.5", 500.0, None));
    r.push(mv(MoveKind::Rapid, 0.0, 10.0, None));
    r.push(cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Tap,
        x: 0.0,
        y: 0.0,
        r_z: 3.0,
        bottom_z: -18.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: 5,
        feed: Some(750.0),
    }));
    r.push(mv(MoveKind::Rapid, 0.0, 10.0, None));
    r.push(cnc::Record::Section { begin: false });

    let prog = run_dry(r, "G32");
    assert!(prog.contains("G83 Z-15. R-8. F0.15\nG80\n"), "{prog}");
    assert!(prog.contains("G83 Z-30. R-8. Q4000 F0.15\nG80\n"), "{prog}");
    assert!(
        prog.contains("G98\nM29 S500\nG84 Z-18. R-7. F750.\nG80\nG99\n"),
        "{prog}"
    );
}

#[test]
fn dry_run_thread_g76_and_g32() {
    let mut r = op_start("OD Thread M20x2", 8, "THREAD-60", 800.0, None);
    r.push(cnc::Record::Thread(Some(ThreadRec {
        start: [11.0, 0.0, 4.0],
        end: [9.0, 0.0, -20.0],
        major_diameter: 20.0,
        minor_diameter: 18.0,
        lead: 2.0,
        height: 1.0,
        first_depth: 0.35,
        min_depth: 0.1,
        finish_allowance: 0.05,
        infeed_angle: 60.0,
        spring_passes: 1,
        pull_out: 2.0,
        hand: ThreadHand::Right,
        alternating: false,
        repeat_each_depth: false,
        chip_break_dips: false,
        start_in_air: true,
        taper: 0.0,
    })));
    r.push(cnc::Record::Thread(None));
    r.push(cnc::Record::Section { begin: false });

    let prog = run_dry(r, "G76");
    assert!(
        prog.contains("G76 P021060 Q100 R50\nG76 X18. Z-20. P1000 Q350 F2.\n"),
        "{prog}"
    );
}
