//! #8076 slice 4: each named 4th-axis refusal of the FluidNC post, one row per cause, and each one the
//! same as the Grbl 1.1 post's (`in_step`). A refused program carries one warning, and nothing of the
//! refused move or after it is written.
//!
//! Provenance: original record streams over our own machine file and posts. No vendor material.
//!
//! Gate map (M4.4): covers assets/posts/fluidnc.cps, assets/machines/fluidnc-4axis.mch,
//! camcraft_post::post::rotary_a, camcraft_post::post::engine.

use super::{four, four_with, in_step};
use crate::grbl_indexed_a::{at, face, mv, param, section, side, words};
use crate::grbl_turning_a::{on, turning, TURNS};
use camcraft_post::cl::CycleKind;
use camcraft_post::cl::MoveKind::{Feed, Rapid};
use camcraft_post::post::cnc;
use serde_json::{json, Value};

/// `records` on `mch`, with a face after them, post one warning with `cause` in it and `cuts` G1 blocks.
fn refused(mch: &Value, records: Vec<cnc::Record>, cause: &str, cuts: usize) {
    let out = in_step(&json!({}), mch, &[records, face("After")].concat());
    assert_eq!(out.warnings.len(), 1, "{:?}\n{}", out.warnings, out.program);
    assert!(out.warnings[0].contains(cause), "want {cause:?} in {:?}", out.warnings);
    assert_eq!(words(&out.program, 'G').iter().filter(|g| *g == "G1").count(), cuts, "{cause}\n{}", out.program);
}

fn with_feed(mut r: cnc::Record, feed: Option<f64>) -> cnc::Record {
    if let cnc::Record::Move(m) = &mut r {
        m.feed = feed;
    }
    r
}

fn arc(mut r: cnc::Record) -> cnc::Record {
    if let cnc::Record::Move(m) = &mut r {
        m.center = Some((m.x - 5.0, m.y));
    }
    r
}

fn drill() -> cnc::Record {
    let (r_z, bottom_z, entry_z) = (25.0, 15.0, 20.0);
    cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Drill,
        x: 10.0,
        y: 0.0,
        r_z,
        bottom_z,
        entry_z,
        peck: 0.0,
        dwell: 0.0,
        first_move: 0,
        feed: Some(100.0),
    })
}

/// An operation of `mode` that stands at A10 on a 20 mm radius after one cut, then does `rest`.
fn then(mode: &str, rest: Vec<cnc::Record>) -> Vec<cnc::Record> {
    let mut moves = vec![on(Rapid, 0.0, 30.0, 10.0), on(Feed, 0.0, 20.0, 10.0)];
    moves.extend(rest);
    section("Op", mode, moves)
}

const INDEXED: &str = "3+2 indexed";
const TRAVEL: &str = r#""travel": { "min": -180.0, "max": 180.0 }"#;

#[test]
fn an_indexed_operation_refuses_by_name_what_it_cannot_write() {
    let m = four();
    refused(&m, then(INDEXED, vec![on(Feed, 5.0, 20.0, 15.0)]), "operation Op: A turns inside the operation - the FluidNC post", 1);
    refused(&m, then(INDEXED, vec![on(Rapid, 5.0, 30.0, 15.0)]), "A turns inside the operation", 1);
    refused(&m, section("Op", INDEXED, vec![mv(Rapid, 0.0, 0.0, 30.0, Some([0.0, 30.0, 0.0]))]), "tilt A0 B30 C0 - an A about X cannot reach it", 0);
    refused(&m, section("Op", INDEXED, vec![mv(Rapid, 0.0, 0.0, 30.0, Some([90.0, 0.0, 45.0]))]), "tilt A90 B0 C45", 0);
    refused(&m, then(INDEXED, vec![arc(on(Feed, 10.0, 20.0, 10.0))]), "indexed arc - the FluidNC post", 1);
    refused(&m, section("Op", INDEXED, vec![drill(), on(Rapid, 10.0, 25.0, 90.0), on(Feed, 10.0, 15.0, 90.0)]), "indexed drill cycle", 0);
    refused(&m, then(INDEXED, vec![mv(Rapid, 5.0, 2.0, 40.0, None)]), "without an A angle in or after an indexed section", 1);
    refused(&m, [side("Op", 90.0), section("Next", "", vec![mv(Rapid, 5.0, 2.0, 40.0, None)])].concat(), "operation Next: move without an A angle", 2);
    refused(&m, section("Op", INDEXED, vec![on(Feed, 5.0, 20.0, 90.0)]), "is a feed, and the section states no start point", 0);
    // Two of the three words are no start: the third would be the last section's.
    for missing in ["StartX", "StartY", "StartZ"] {
        let some = ["StartX", "StartY", "StartZ"].iter().filter(|n| **n != missing).map(|n| param(n, json!(0.0))).collect();
        refused(&m, [some, section("Op", INDEXED, vec![on(Feed, 5.0, 20.0, 90.0)])].concat(), "the section states no start point", 0);
    }
    let start = ["StartX", "StartY", "StartZ"].map(|n| param(n, json!(0.0))).to_vec();
    refused(&m, [start, section("Op", INDEXED, vec![with_feed(on(Feed, 5.0, 20.0, 90.0), None)])].concat(), "is a feed with no feed rate", 0);
}

#[test]
fn a_turning_operation_refuses_by_name_what_it_cannot_write() {
    let m = four();
    refused(&m, then(TURNS, vec![arc(on(Feed, 10.0, 20.0, 20.0))]), "operation Op: arc while A turns - the FluidNC post", 1);
    let mut short = on(Feed, 0.0, 20.0, 10.0); // too short to be written
    if let cnc::Record::Move(r) = &mut short {
        (r.center, r.abc) = (Some((r.x, r.y)), Some([20.0, 0.0, 0.0]));
    }
    refused(&m, then(TURNS, vec![short]), "arc while A turns", 1);
    refused(&m, section("Op", TURNS, vec![drill(), on(Rapid, 0.0, 25.0, 0.0), on(Feed, 0.0, 15.0, 0.0)]), "drill cycle in an operation that turns A", 0);
    refused(&m, then(TURNS, vec![with_feed(on(Feed, 1.0, 20.0, 11.0), None)]), "a feed that turns A has no feed rate", 1);
    refused(&m, then(TURNS, vec![with_feed(on(Feed, 1.0, 20.0, 10.0), None)]), "a feed move with no feed rate in or after", 1);
    refused(&m, then(TURNS, vec![with_feed(on(Feed, 1.0, 20.0, 11.0), Some(0.001))]), "its G93 F cannot be written", 1);
    refused(&m, then(TURNS, vec![on(Feed, 0.0, 0.0, 10.0), on(Feed, 0.0, 0.0, 20.0)]), "moves the tip no distance on the part", 2);
    refused(&m, section("Op", TURNS, vec![on(Feed, 0.0, 20.0, 10.0)]), "the first move of an operation that turns A is a feed", 0);
    refused(&m, section("Op", TURNS, vec![on(Rapid, 0.0, 250.0, 0.0), on(Feed, 0.0, 240.0, 0.0), on(Feed, 0.0, 240.0, 170.0)]), "in 256 pieces", 1);
    refused(&m, then(TURNS, vec![on(Feed, 0.0, 20.0, -170.0)]), "by a half turn in one move", 1);
}

#[test]
fn a_travel_or_a_rate_past_the_machine_file_is_refused() {
    let short = four_with(TRAVEL, r#""travel": { "min": -5.0, "max": 12.0 }"#);
    refused(&short, side("Op", 90.0), "A90 is outside the stated A travel -5 to 12", 0);
    refused(&short, then(TURNS, vec![on(Feed, 1.0, 20.0, 12.5)]), "A12.5 is outside the stated A travel -5 to 12 - A does not roll over", 1);
    refused(&short, then(TURNS, vec![on(Rapid, 1.0, 30.0, -6.0)]), "A-6 is outside the stated A travel -5 to 12", 1);
    refused(&four_with(&format!("{TRAVEL}, "), ""), side("Op", 90.0), "the machine states no A travel - the post cannot check A90", 0);
    let ring = |feed| section("Op", TURNS, vec![on(Rapid, 0.0, 2.0, 0.0), with_feed(on(Feed, 0.0, 2.0, 10.0), Some(feed))]);
    refused(&four(), ring(600.0), "runs A at 17205, over the 3600 deg/min that the machine states - at this move the feed can be 125 mm/min at most", 0);
    assert!(in_step(&json!({}), &four(), &ring(125.0)).warnings.is_empty(), "the feed that the refusal names posts");
    let slow = |axis: &str, was: &str, now: &str| four_with(&format!(r#""{axis}": {{ "coordinate": {was}"#), &format!(r#""{axis}": {{ "coordinate": {now}"#));
    let cut = |x, r| then(TURNS, vec![on(Feed, x, r, 11.0)]);
    refused(&slow("X", r#"0, "max_normal_speed": 4000.0"#, r#"0, "max_normal_speed": 500.0"#), cut(20.0, 20.0), "runs X at 600, over the 500 mm/min", 1);
    refused(&slow("Z", r#"2, "max_normal_speed": 1500.0"#, r#"2, "max_normal_speed": 400.0"#), cut(0.0, 10.0), "runs Z at", 1);
    let y = slow("Y", r#"1, "max_normal_speed": 4000.0"#, r#"1, "max_normal_speed": 400.0"#);
    refused(&y, then(TURNS, vec![at(Feed, 0.0, 10.0, 20.0, 11.0)]), "runs Y at", 1);
    refused(&slow("A", r#"3, "max_normal_speed": 3600.0, "#, "3, "), cut(1.0, 20.0), "the machine states no feed rate limit for A", 1);
}

/// Turned setups (slice 3 of #8076) stay refused, as on the Grbl 4-axis machine.
#[test]
fn a_setup_or_a_machine_that_the_a_cannot_serve_is_refused() {
    let turned = |r: Vec<cnc::Record>| [vec![param("PartTurn", json!("1 0 0 0 0 -1 0 1 0")), param("PartShift", json!("0 0 0"))], r].concat();
    refused(&four(), turned(face("Op")), "operation Op: the setup turns the part", 0);
    refused(&four(), turned(turning()), "the setup turns the part", 0);
    refused(&four(), [vec![param("WcsYaw", json!(30.0))], face("Op")].concat(), "a work offset turned about Z", 0);
    let none = four_with(r#" "safe_retract": -1.0,"#, "");
    refused(&none, side("Op", 90.0), "the machine states no safe Z", 0);
    refused(&none, face("Op"), "operation Op: the machine states no safe Z", 0);
    let a_with = |key: &str, value: Value| {
        let mut m = four();
        m["kinematics"]["static"]["rotaries"][0][key] = value;
        m
    };
    let mut two = four();
    let rs = two["kinematics"]["static"]["rotaries"].as_array_mut().expect("the rotaries");
    rs.push(rs[0].clone());
    for (mch, why) in [
        (two, "the machine does not state one rotary, an A"),
        (a_with("letter", json!("B")), "the machine does not state one rotary, an A"),
        (a_with("direction", json!([-1.0, 0.0, 0.0])), "its axis is not +X"),
        (a_with("turnsPart", json!(false)), "it does not turn the part"),
        (a_with("signConvention", json!("table_rh")), "its sign convention is table_rh, not tool_rh"),
        (a_with("rollover", json!(true)), "it rolls over"),
        (a_with("pivot", json!([0.0, 0.0, 5.0])), "it states a parent, a pivot, an offset or RTCP"),
    ] {
        let out = in_step(&json!({}), &mch, &side("Op", 90.0));
        assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
        assert!(out.warnings[0].starts_with("tilted move - the FluidNC post indexes one A about +X"), "{:?}", out.warnings);
        assert!(out.warnings[0].ends_with(why), "want {why:?} in {:?}", out.warnings);
        assert!(words(&out.program, 'A').is_empty(), "{}", out.program);
    }
}
