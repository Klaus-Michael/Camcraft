//! Dry-run program tests for all 9 turning operation types on both variants
//! (808D and 801T) per issue #6332 "Done means".

use super::{lathe_mch, mv, param, run};
use camcraft_post::cl::{
    ArcPlane, Cycle, CycleKind, MoveKind, PathBuilder, ThreadCycle, ThreadHand,
};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{Dump, cnc, dump};
use serde_json::json;

fn op_stream(name: &str, moves: Vec<cnc::Record>) -> String {
    let mut recs = vec![
        param("OperationName", json!(name)),
        param("SpindleSpeed", json!(1200.0)),
        param("WorkOffset", json!(1)),
        cnc::Record::Tool {
            number: 1,
            name: name.into(),
        },
        cnc::Record::Section { begin: true },
    ];
    recs.extend(moves);
    recs.push(cnc::Record::Section { begin: false });
    cnc::serialize(&recs)
}

fn drill_stream(kind: CycleKind, peck: f64) -> String {
    let mut b = PathBuilder::new(Point3::new(15.0, 0.0, 10.0));
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 2.0), None);
    let fm = b.moves_len();
    b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, -14.0), Some(500.0));
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 2.0), None);
    b.push_cycle(Cycle {
        kind,
        xy: Point2::new(0.0, 0.0),
        r_z: 2.0,
        bottom_z: -14.0,
        entry_z: 0.0,
        peck,
        dwell: 0.0,
        first_move: fm,
        deep: None,
    });
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), None);
    let d = Dump {
        op_name: "AxialOp",
        tool_number: 2,
        tool_name: "DRILL",
        rpm: 500.0,
        clearance_z: 10.0,
        retract_z: 10.0,
        top_z: 0.0,
        wcs: 1,
        ..Dump::default()
    };
    cnc::serialize(&dump(&b.finish(), &d))
}

fn thread_stream() -> String {
    let mut b = PathBuilder::new(Point3::new(12.0, 0.0, 5.0));
    let start = Point3::new(11.0, 0.0, 2.0);
    b.push(MoveKind::Rapid, start, None);
    b.push(MoveKind::Feed, Point3::new(9.5, 0.0, 2.0), Some(600.0));
    b.push_arc(
        MoveKind::Feed,
        Point3::new(-9.5, 0.0, 1.0),
        Some(600.0),
        Point2::new(0.0, 0.0),
        false,
    );
    b.push_arc(
        MoveKind::Feed,
        Point3::new(9.5, 0.0, 0.0),
        Some(600.0),
        Point2::new(0.0, 0.0),
        false,
    );
    b.push(MoveKind::Feed, Point3::new(11.0, 0.0, 0.0), Some(600.0));
    let mut tp = b.finish();
    let last = tp.moves.len() - 1;
    tp.threads.push(ThreadCycle {
        start,
        end: Point3::new(9.08, 0.0, -15.0),
        major_diameter: 20.0,
        minor_diameter: 18.16,
        lead: 2.0,
        height: 0.92,
        first_depth: 0.3,
        min_depth: 0.3,
        finish_allowance: 0.05,
        infeed_angle: 0.0,
        spring_passes: 1,
        pull_out: 0.0,
        taper: 0.0,
        hand: ThreadHand::Right,
        alternating: false,
        repeat_each_depth: false,
        chip_break_dips: false,
        start_in_air: true,
        first: 0,
        last,
    });
    let d = Dump {
        op_name: "Thread",
        tool_number: 4,
        tool_name: "THRD",
        rpm: 400.0,
        wcs: 1,
        ..Dump::default()
    };
    cnc::serialize(&dump(&tp, &d))
}

#[test]
fn dry_run_all_nine_operations_on_808d_and_801t() {
    let mch = lathe_mch();
    let ops: Vec<(&str, String)> = vec![
        (
            "facing",
            op_stream(
                "Facing",
                vec![
                    mv(MoveKind::Rapid, 22.0, 0.0, None),
                    mv(MoveKind::Feed, 0.0, 0.0, Some(240.0)),
                    mv(MoveKind::Rapid, 22.0, 2.0, None),
                ],
            ),
        ),
        (
            "profile_rough",
            op_stream(
                "ProfileRough",
                vec![
                    mv(MoveKind::Rapid, 20.0, 2.0, None),
                    mv(MoveKind::Feed, 18.0, 2.0, Some(300.0)),
                    mv(MoveKind::Feed, 18.0, -25.0, Some(300.0)),
                    mv(MoveKind::Rapid, 22.0, 2.0, None),
                ],
            ),
        ),
        (
            "profile_finish",
            op_stream(
                "ProfileFinish",
                vec![
                    mv(MoveKind::Rapid, 15.0, 2.0, None),
                    mv(MoveKind::Feed, 15.0, 0.0, Some(180.0)),
                    cnc::Record::Move(cnc::MoveRec {
                        kind: MoveKind::Feed,
                        x: 18.0,
                        y: 0.0,
                        z: -3.0,
                        feed: Some(180.0),
                        center: Some((15.0, -3.0)),
                        ccw: true,
                        plane: ArcPlane::Xz,
                        abc: None,
                    }),
                    mv(MoveKind::Feed, 18.0, -25.0, Some(180.0)),
                ],
            ),
        ),
        (
            "groove",
            op_stream(
                "Groove",
                vec![
                    mv(MoveKind::Rapid, 20.0, -10.0, None),
                    mv(MoveKind::Feed, 14.0, -10.0, Some(120.0)),
                    mv(MoveKind::Rapid, 20.0, -10.0, None),
                ],
            ),
        ),
        (
            "part_off",
            op_stream(
                "PartOff",
                vec![
                    mv(MoveKind::Rapid, 20.0, -30.0, None),
                    mv(MoveKind::Feed, 0.0, -30.0, Some(100.0)),
                    mv(MoveKind::Rapid, 22.0, -30.0, None),
                ],
            ),
        ),
        ("axial_drill", drill_stream(CycleKind::Drill, 0.0)),
        ("axial_peck_drill", drill_stream(CycleKind::Peck, 3.0)),
        ("axial_tap", drill_stream(CycleKind::Tap, 0.0)),
        ("thread", thread_stream()),
    ];

    for variant in ["808d", "801t"] {
        for (name, stream) in &ops {
            let out = run(&mch, stream, &json!({"variant": variant}));
            assert!(
                out.warnings.is_empty(),
                "{variant}/{name} warnings: {:?}",
                out.warnings
            );
            assert!(
                out.program.lines().last().unwrap().ends_with(" M2"),
                "{variant}/{name}:\n{}",
                out.program
            );
            assert!(
                !out.program.contains('%'),
                "{variant}/{name}:\n{}",
                out.program
            );
            for line in out.program.lines() {
                assert!(
                    line.len() < 127,
                    "{variant}/{name} line > 127 chars: {line}"
                );
            }
            if variant == "801t" {
                assert!(
                    !out.program.contains("CYCLE"),
                    "801t must not emit 808D CYCLE calls:\n{}",
                    out.program
                );
                assert!(
                    !out.program.contains("LCYC"),
                    "801t must not emit LCYC:\n{}",
                    out.program
                );
            }
        }
    }
}
