//! #8076: each named 4th-axis refusal of the Grbl 1.1 post, one pin per
//! cause. A refused program carries one warning and writes no cut of the
//! refused operation.
//!
//! Provenance: original record streams over our own machine files and post.
//! No vendor material.
//!
//! Gate map (M4.4): covers assets/posts/grbl.cps,
//! assets/machines/grbl-4axis.mch, camcraft_post::post::engine.

use super::{at, face, mirrored, mv, param, post, section, side, words, FOUR, THREE};
use camcraft_post::cl::{CycleKind, MoveKind};
use camcraft_post::post::{cnc, engine};
use serde_json::{json, Value};

const TILT_3AXIS: &str = "tilted move - the Grbl 1.1 post is 3-axis and has no rotary or RTCP output";

/// `records` on `mch` post one warning, the text of `cause` in it, and
/// `cuts` G1 blocks (those before the refusal).
fn refused(mch: &Value, records: &[cnc::Record], cause: &str, cuts: usize) {
    let out = post(mch, records);
    assert_eq!(out.warnings.len(), 1, "{:?}\n{}", out.warnings, out.program);
    assert!(out.warnings[0].contains(cause), "want {cause:?} in {:?}", out.warnings);
    assert_eq!(words(&out.program, 'G').iter().filter(|g| *g == "G1").count(), cuts, "{}", out.program);
}

fn four() -> Value {
    mirrored(FOUR)
}

/// The 4-axis file with one of its texts replaced.
fn four_with(from: &str, to: &str) -> Value {
    assert!(FOUR.contains(from), "the machine file states {from:?}");
    mirrored(&FOUR.replace(from, to))
}

/// The mirrored 4-axis machine with one key of its A changed.
fn a_with(key: &str, value: Value) -> Value {
    let mut m = four();
    m["kinematics"]["static"]["rotaries"][0][key] = value;
    m
}

/// A side at A90 whose moves after the second are `rest`.
fn at_a90(rest: Vec<cnc::Record>) -> Vec<cnc::Record> {
    let mut moves = vec![at(MoveKind::Rapid, 10.0, 0.0, 30.0, 90.0), at(MoveKind::Feed, 10.0, 0.0, 20.0, 90.0)];
    moves.extend(rest);
    section("Side", "3+2 indexed", moves)
}

#[test]
fn a_machine_without_an_a_keeps_the_3_axis_refusal() {
    refused(&mirrored(THREE), &side("Side", 90.0), TILT_3AXIS, 0);
    let out = post(&mirrored(THREE), &side("Side", 90.0));
    assert_eq!(out.warnings, [TILT_3AXIS]);
    assert!(words(&out.program, 'A').is_empty(), "{}", out.program);
}

#[test]
fn an_a_that_turns_inside_the_operation_is_refused() {
    let turn = at_a90(vec![at(MoveKind::Feed, 20.0, 0.0, 20.0, 95.0), at(MoveKind::Feed, 30.0, 0.0, 20.0, 95.0)]);
    refused(&four(), &turn, "operation Side: A turns inside the operation", 1);
    // Turning only between the cuts is still a turn inside the operation.
    refused(&four(), &at_a90(vec![at(MoveKind::Rapid, 20.0, 0.0, 30.0, 95.0)]), "A turns inside the operation", 1);
}

#[test]
fn a_b_or_c_tilt_is_refused() {
    for (abc, said) in [([0.0, 30.0, 0.0], "tilt A0 B30 C0"), ([90.0, 0.0, 45.0], "tilt A90 B0 C45")] {
        let records = section("Lean", "3+2 indexed", vec![mv(MoveKind::Rapid, 0.0, 0.0, 30.0, Some(abc))]);
        refused(&four(), &records, &format!("operation Lean: {said} - an A about X cannot reach it"), 0);
        let nc = post(&four(), &records).program;
        assert!("ABC".chars().all(|l| words(&nc, l).is_empty()), "{nc}");
    }
}

#[test]
fn an_a_past_its_stated_travel_is_refused() {
    let short = four_with(r#""travel": { "min": -180.0, "max": 180.0 }"#, r#""travel": { "min": 0.0, "max": 100.0 }"#);
    assert!(post(&short, &side("Side", 100.0)).warnings.is_empty(), "the end of the travel is inside it");
    assert!(post(&short, &side("Side", 0.0)).warnings.is_empty());
    refused(&short, &side("Side", 100.5), "A100.5 is outside the stated A travel 0 to 100", 0);
    refused(&short, &side("Side", -90.0), "A-90 is outside the stated A travel 0 to 100", 0);
}

#[test]
fn an_unstated_a_travel_is_refused() {
    let none = four_with(r#""travel": { "min": -180.0, "max": 180.0 }, "#, "");
    refused(&none, &side("Side", 90.0), "the machine states no A travel - the post cannot check A90", 0);
}

#[test]
fn a_machine_with_no_safe_z_is_refused_upright_or_not() {
    let none = four_with(r#" "safe_retract": 0.0,"#, "");
    refused(&none, &side("Side", 90.0), "operation Side: the machine states no safe Z", 0);
    refused(&none, &face("Face"), "operation Face: the machine states no safe Z", 0);
}

#[test]
fn an_arc_on_an_indexed_a_is_refused() {
    let arc = cnc::Record::Move(cnc::MoveRec {
        kind: MoveKind::Feed,
        x: 25.0,
        y: -18.0,
        z: 7.0,
        feed: Some(600.0),
        center: Some((20.0, -18.0)),
        ccw: true,
        plane: Default::default(),
        abc: Some([90.0, 0.0, 0.0]),
    });
    refused(&four(), &at_a90(vec![arc]), "operation Side: indexed arc", 1);
}

#[test]
fn a_drill_cycle_on_an_indexed_a_is_refused() {
    let cycle = cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Drill,
        x: 10.0,
        y: 0.0,
        r_z: 25.0,
        bottom_z: 15.0,
        entry_z: 20.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: 0,
        feed: Some(100.0),
    });
    let mut moves = vec![cycle];
    moves.extend([at(MoveKind::Rapid, 10.0, 0.0, 25.0, 90.0), at(MoveKind::Feed, 10.0, 0.0, 15.0, 90.0)]);
    refused(&four(), &section("Holes", "3+2 indexed", moves), "operation Holes: indexed drill cycle", 0);
}

#[test]
fn a_move_with_no_stated_angle_is_refused_in_and_after_an_indexed_section() {
    let bare = || mv(MoveKind::Rapid, 5.0, 2.0, 40.0, None);
    let said = "without an A angle in or after an indexed section";
    refused(&four(), &section("Side", "3+2 indexed", vec![bare()]), said, 0);
    refused(&four(), &at_a90(vec![bare()]), said, 1);
    // After a tilt, a section that states neither an angle nor "3-axis".
    refused(&four(), &[side("Side", 90.0), section("Next", "", vec![bare()])].concat(), said, 2);
}

#[test]
fn a_first_feed_with_no_stated_start_or_no_feed_is_refused() {
    let cut = |feed| {
        let mut m = at(MoveKind::Feed, 40.0, 0.0, 20.0, 90.0);
        if let cnc::Record::Move(r) = &mut m {
            r.feed = feed;
        }
        section("Side", "3+2 indexed", vec![m])
    };
    refused(&four(), &cut(Some(600.0)), "is a feed, and the section states no start point", 0);
    // The start that the section before it stated does not count.
    let start = || ["StartX", "StartY", "StartZ"].map(|n| param(n, json!(0.0))).to_vec();
    refused(&four(), &[start(), cut(Some(600.0)), cut(Some(600.0))].concat(), "states no start point", 2);
    refused(&four(), &[start(), cut(None)].concat(), "is a feed with no feed rate", 0);
}

/// Decision 3 of #8076 is open: a setup that turns the part is not posted
/// at a silent A0 on a machine with an A.
#[test]
fn a_setup_that_turns_the_part_is_refused_on_a_machine_with_an_a() {
    let turned = || {
        let mut r = vec![param("PartTurn", json!("1 0 0 0 0 -1 0 1 0")), param("PartShift", json!("0 0 0"))];
        r.extend(face("Face"));
        r
    };
    refused(&four(), &turned(), "operation Face: the setup turns the part", 0);
    let three = post(&mirrored(THREE), &turned());
    assert!(three.warnings.is_empty(), "without an A nothing changes: {:?}", three.warnings);
    assert_eq!(three.program, post(&mirrored(THREE), &face("Face")).program);
}

#[test]
fn a_work_offset_turned_about_z_is_refused_on_a_machine_with_an_a() {
    let mut records = vec![param("WcsYaw", json!(30.0))];
    records.extend(face("Face"));
    refused(&four(), &records, "operation Face: a work offset turned about Z", 0);
}

/// The engine refuses a mirrored program for this post before its script
/// runs, so no tilt is posted in a mirrored frame.
#[test]
fn a_flipped_work_offset_never_reaches_an_indexed_side() {
    let mut records = vec![param("WcsFlip", json!("Y"))];
    records.extend(side("Side", 90.0));
    let run = engine::run_with(super::POST, &four(), &cnc::serialize(&records), &json!({}));
    let posted = run.is_ok_and(|out| out.warnings.is_empty());
    assert!(!posted, "a flipped side must not post clean");
}

#[test]
fn an_a_that_the_post_cannot_turn_is_refused_with_its_reason() {
    let mut two = four();
    let rs = two["kinematics"]["static"]["rotaries"].as_array_mut().expect("the rotaries");
    let mut b = rs[0].clone();
    b["letter"] = json!("B");
    b["direction"] = json!([0.0, 1.0, 0.0]);
    rs.push(b);
    for (mch, why) in [
        (two, "the machine does not state one rotary, an A"),
        (a_with("letter", json!("B")), "the machine does not state one rotary, an A"),
        (a_with("direction", json!([-1.0, 0.0, 0.0])), "its axis is not +X"),
        (a_with("direction", json!([0.0, 1.0, 0.0])), "its axis is not +X"),
        (a_with("direction", json!([0.999, 0.0, 0.04])), "its axis is not +X"),
        (a_with("turnsPart", json!(false)), "it does not turn the part"),
        (a_with("signConvention", json!("table_rh")), "its sign convention is table_rh, not tool_rh"),
        (a_with("rollover", json!(true)), "it rolls over"),
        (a_with("pivot", json!([0.0, 0.0, 5.0])), "it states a parent, a pivot, an offset or RTCP"),
        (a_with("offset", json!([0.0, 1.0, 0.0])), "it states a parent, a pivot, an offset or RTCP"),
        (a_with("zeroOffset", json!(10.0)), "it states a parent, a pivot, an offset or RTCP"),
        (a_with("parent", json!("B")), "it states a parent, a pivot, an offset or RTCP"),
    ] {
        refused(&mch, &side("Side", 90.0), &format!("the A of this machine cannot be used: {why}"), 0);
        // An upright section on it is the 3-axis program, with no A word.
        let up = post(&mch, &face("Face"));
        assert!(up.warnings.is_empty() && words(&up.program, 'A').is_empty(), "{why}: {:?}", up.warnings);
    }
}

/// The narrow reading of decision 2: a stated A does not turn A output on.
#[test]
fn a_stated_a_on_another_machine_model_changes_nothing() {
    const SHIPPED: [&str; 6] = [
        include_str!("../../../../../assets/machines/linuxcnc-4axis.mch"),
        include_str!("../../../../../assets/machines/grblhal-4axis.mch"),
        include_str!("../../../../../assets/machines/haas-vf2-hrt210.mch"),
        include_str!("../../../../../assets/machines/doosan-dnm.mch"),
        include_str!("../../../../../assets/machines/tormach-770mx-microarc4.mch"),
        include_str!("../../../../../assets/machines/tormach-770mx-microarc4-right.mch"),
    ];
    let renamed = four_with(r#""model": "Grbl 4-axis""#, r#""model": "My mill""#);
    for mch in SHIPPED.iter().map(|m| mirrored(m)).chain([renamed]) {
        let name = mch["name"].clone();
        assert_eq!(post(&mch, &side("Side", 90.0)).warnings, [TILT_3AXIS], "{name}");
        // A tilt before an upright section is refused too, never posted at A0.
        assert_eq!(post(&mch, &[side("Side", 90.0), face("Face")].concat()).warnings, [TILT_3AXIS], "{name}");
        let up = post(&mch, &face("Face"));
        assert!(up.warnings.is_empty(), "{name}: {:?}", up.warnings);
        assert!(words(&up.program, 'A').is_empty(), "{name}: {}", up.program);
        assert!(super::NOTES.iter().all(|n| !up.program.contains(n)), "{name}: {}", up.program);
    }
}
