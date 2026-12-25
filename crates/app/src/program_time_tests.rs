//! #7222: the program's time by operation - an operation of rapids
//! only, a drill-cycle dwell, an operation with no time, and the label.
//! Provenance: our own tests; no vendor material.

use super::{counted, OpCut, ProgramTime, NOT_COUNTED};
use crate::cl::{Cycle, CycleKind, Move, MoveKind, Toolpath as ClPath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::op_time::{cached, OpTime};
use crate::schema::Toolpath;
use crate::tool_list::{RAPID_MM_S, TOOL_CHANGE_S};
use flecs_ecs::prelude::IdOperations;

fn mv(kind: MoveKind, a: (f64, f64, f64), b: (f64, f64, f64), feed: Option<f64>) -> Move {
    Move::new(kind, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), feed)
}

/// The estimate of one cached path, by the one law.
fn time_of(path: ClPath) -> OpTime {
    let world = crate::world::new_world();
    let e = world.entity().set(Toolpath::new(path, Vec::new())).id();
    cached(&world, &e).unwrap_or_else(|| panic!("a cached path has a time"))
}

fn op(key: &str, time: Option<OpTime>) -> OpCut {
    OpCut { key: key.to_owned(), name: key.to_owned(), tool: "T1".to_owned(), time }
}

#[test]
fn an_operation_of_rapids_only_has_no_cutting_time_and_its_whole_time_is_rapid() {
    // 37.3 mm and 12.7 mm of rapid: 50 mm, a length no other test uses.
    let moves = vec![
        mv(MoveKind::Rapid, (0.0, 0.0, 20.0), (37.3, 0.0, 20.0), None),
        mv(MoveKind::Rapid, (37.3, 0.0, 20.0), (37.3, 0.0, 7.3), None),
    ];
    let t = time_of(ClPath { moves, ..Default::default() });
    assert_eq!((t.cut_s, t.cut_mm, t.dwell_s), (0.0, 0.0, 0.0), "{t:?}");
    assert!((t.rapid_mm - 50.0).abs() < 1e-9, "{t:?}");
    assert!((t.rapid_s - 50.0 / RAPID_MM_S).abs() < 1e-9, "{t:?}");

    let p = ProgramTime { ops: vec![op("R1", Some(t))], tool_changes: 1 };
    assert_eq!(p.cut_s(), 0.0);
    assert_eq!(p.share(&p.ops[0]), Some(1.0), "the one operation is the whole");
    assert!((p.total_s() - (t.rapid_s + TOOL_CHANGE_S)).abs() < 1e-9, "{p:?}");
    let v = p.to_json();
    assert_eq!(v["operations"][0]["cut_s"], serde_json::json!(0.0), "{v}");
    assert_eq!(v["operations"][0]["feed_mm"], serde_json::json!(0.0), "{v}");
}

#[test]
fn a_drill_cycle_dwell_is_cutting_time_and_is_also_listed_apart() {
    // One 6 mm plunge at 120 mm/min (3 s) and a 0.75 s dwell at the bottom.
    let moves = vec![mv(MoveKind::Plunge, (5.0, 5.0, 2.0), (5.0, 5.0, -4.0), Some(120.0))];
    let cycles = vec![Cycle {
        kind: CycleKind::Spot,
        xy: Point2::new(5.0, 5.0),
        r_z: 2.0,
        bottom_z: -4.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.75,
        first_move: 0, deep: None,
    }];
    let t = time_of(ClPath { moves, cycles, ..Default::default() });
    assert!((t.dwell_s - 0.75).abs() < 1e-9, "{t:?}");
    assert!((t.cut_s - 3.75).abs() < 1e-9, "the dwell rides in the cutting time: {t:?}");
    let p = ProgramTime { ops: vec![op("D1", Some(t))], tool_changes: 1 };
    assert!((p.dwell_s() - 0.75).abs() < 1e-9 && (p.cut_s() - 3.75).abs() < 1e-9, "{p:?}");
    // The label says where the dwell went.
    assert!(counted().contains("drill-cycle dwells (in the cutting time)"), "{}", counted());
}

#[test]
fn an_operation_with_no_time_is_listed_and_left_out_of_the_totals() {
    let t = OpTime { cut_mm: 100.0, rapid_mm: 20.0, cut_s: 30.0, rapid_s: 10.0, dwell_s: 0.0 };
    let p = ProgramTime { ops: vec![op("F1", Some(t)), op("F2", None)], tool_changes: 2 };
    assert_eq!(p.not_current(), vec!["F2"]);
    assert_eq!(p.share(&p.ops[1]), None);
    assert_eq!(p.share(&p.ops[0]), Some(1.0));
    assert!((p.total_s() - (40.0 + 2.0 * TOOL_CHANGE_S)).abs() < 1e-9, "{p:?}");
    let v = p.to_json();
    assert_eq!(v["operations"][1]["not_current"], serde_json::json!(true), "{v}");
    assert!(v["operations"][1].get("cut_s").is_none(), "no time, not zero: {v}");
    assert_eq!(v["tool_change_s"], serde_json::json!(2.0 * TOOL_CHANGE_S), "{v}");
}

#[test]
fn a_program_that_takes_no_time_shares_zero_not_nan() {
    let p = ProgramTime { ops: vec![op("Z1", Some(OpTime::default()))], tool_changes: 0 };
    assert_eq!(p.share(&p.ops[0]), Some(0.0));
    assert_eq!(p.total_s(), 0.0);
    // An empty program reads +0.0, not -0.0 (`-0.0` in the JSON).
    let empty = ProgramTime::default();
    assert!(empty.cut_s().is_sign_positive() && empty.dwell_s().is_sign_positive(), "{empty:?}");
    let t = time_of(ClPath::default());
    assert!(t.dwell_s.is_sign_positive(), "{t:?}");
}

#[test]
fn the_label_names_the_rates_and_what_is_left_out() {
    let c = counted();
    assert!(c.contains("6000 mm/min") && c.contains("20 s for each tool change"), "{c}");
    for word in ["acceleration", "spindle", "dwells and stops outside a drill cycle", "rapid rates are not read"] {
        assert!(NOT_COUNTED.contains(word), "{word}: {NOT_COUNTED}");
    }
}
