//! #8076 slice 2: each named refusal of a turning A in the Grbl 1.1 post, one pin per cause. A
//! refused program carries one warning, and nothing of the refused move or after it is written.
//!
//! Provenance: original record streams over our own machine file and post. No vendor material.
//!
//! Gate map (M4.4): covers assets/posts/grbl.cps, assets/machines/grbl-4axis.mch,
//! camcraft_post::post::engine.

use super::{on, travel, turning, TURNS};
use crate::grbl_indexed_a::{face, mirrored, mv, param, post, section, words, FOUR};
use camcraft_post::cl::CycleKind;
use camcraft_post::cl::MoveKind::{Feed, Rapid};
use camcraft_post::post::cnc;
use serde_json::{json, Value};

/// `records` on `mch` post one warning with `cause` in it, `cuts` G1 blocks, and no A but `angles`.
fn refused(mch: &Value, records: &[cnc::Record], cause: &str, cuts: usize, angles: &[&str]) {
    let out = post(mch, records);
    assert_eq!(out.warnings.len(), 1, "{:?}\n{}", out.warnings, out.program);
    assert!(out.warnings[0].contains(cause), "want {cause:?} in {:?}", out.warnings);
    assert_eq!(words(&out.program, 'G').iter().filter(|g| *g == "G1").count(), cuts, "{}", out.program);
    assert_eq!(words(&out.program, 'A'), angles, "{}", out.program);
}

fn four() -> Value {
    mirrored(FOUR)
}

fn four_with(from: &str, to: &str) -> Value {
    assert!(FOUR.contains(from), "the machine file states {from:?}");
    mirrored(&FOUR.replace(from, to))
}

fn at_feed(mut r: cnc::Record, feed: Option<f64>) -> cnc::Record {
    if let cnc::Record::Move(m) = &mut r {
        m.feed = feed;
    }
    r
}

/// An operation that stands at A10 on a 20 mm radius after one cut, then does `rest`.
fn then(rest: Vec<cnc::Record>) -> Vec<cnc::Record> {
    let mut moves = vec![on(Rapid, 0.0, 30.0, 10.0), on(Feed, 0.0, 20.0, 10.0)];
    moves.extend(rest);
    section("Wrap", TURNS, moves)
}

fn arc(a: f64, x: f64) -> cnc::Record {
    let mut r = on(Feed, x, 20.0, a);
    if let cnc::Record::Move(m) = &mut r {
        m.center = Some((x / 2.0 + 2.5, m.y));
        m.ccw = true;
    }
    r
}

#[test]
fn an_arc_that_turns_a_is_refused() {
    refused(&four(), &then(vec![arc(20.0, 10.0)]), "operation Wrap: arc while A turns", 1, &["A10"]);
    // Back to upright, where an arc without a turn may post.
    refused(&four(), &then(vec![arc(0.0, 10.0)]), "operation Wrap: arc while A turns", 1, &["A10"]);
    // An arc too short to be written still turns A.
    let mut short = on(Feed, 0.0, 20.0, 10.0);
    if let cnc::Record::Move(m) = &mut short {
        m.center = Some((m.x, m.y));
        m.abc = Some([20.0, 0.0, 0.0]);
    }
    refused(&four(), &then(vec![short]), "operation Wrap: arc while A turns", 1, &["A10"]);
}

#[test]
fn a_drill_cycle_in_an_operation_that_turns_a_is_refused() {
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
    // Also at A0, where an operation that does not turn A may drill.
    let moves = vec![cycle, on(Rapid, 0.0, 25.0, 0.0), on(Feed, 0.0, 15.0, 0.0)];
    refused(&four(), &section("Holes", TURNS, moves), "operation Holes: drill cycle in an operation that turns A", 0, &[]);
}

#[test]
fn an_a_past_its_travel_is_refused_in_a_cut_and_between_cuts() {
    let short = travel(-5.0, 12.0);
    assert!(post(&short, &then(vec![on(Feed, 1.0, 20.0, 12.0)])).warnings.is_empty(), "the end of the travel is inside it");
    refused(&short, &then(vec![on(Feed, 1.0, 20.0, 12.5)]), "A12.5 is outside the stated A travel -5 to 12 - A does not roll over", 1, &["A10"]);
    refused(&short, &then(vec![on(Rapid, 1.0, 30.0, -6.0)]), "A-6 is outside the stated A travel -5 to 12", 1, &["A10"]);
    // 180 is the end of the template's travel: a cut across it is not written as a turn back.
    let across = vec![on(Rapid, 0.0, 30.0, 179.0), on(Feed, 0.0, 20.0, 179.0), on(Feed, 1.0, 20.0, -179.0)];
    refused(&four(), &section("Lap", TURNS, across), "A181 is outside the stated A travel -180 to 180", 1, &["A179"]);
}

#[test]
fn an_unstated_a_travel_is_refused() {
    let none = four_with(r#""travel": { "min": -180.0, "max": 180.0 }, "#, "");
    refused(&none, &turning(), "the machine states no A travel - the post cannot check A-90", 0, &[]);
}

/// 600 mm/min at a radius of 2 mm is about 17,200 degrees a minute; the template states 3,600.
#[test]
fn a_feed_that_would_turn_a_too_fast_is_refused_and_not_slowed() {
    let ring = |feed| section("Ring", TURNS, vec![on(Rapid, 0.0, 2.0, 0.0), at_feed(on(Feed, 0.0, 2.0, 10.0), Some(feed))]);
    refused(&four(), &ring(600.0), "runs A at 17205, over the 3600 deg/min that the machine states - at this move the feed can be 125 mm/min at most", 0, &["A0"]);
    assert!(post(&four(), &ring(125.0)).warnings.is_empty(), "the feed that the refusal names posts");
    refused(&four(), &ring(126.0), "runs A at", 0, &["A0"]);
}

/// The linear axes, each against its own limit and not against the fastest one.
#[test]
fn a_feed_that_would_run_a_linear_axis_too_fast_is_refused() {
    let limit = |axis: &str, v: &str| {
        let was = if axis == "Z" { "1500.0" } else { "4000.0" };
        let place = ["X", "Y", "Z"].iter().position(|a| *a == axis).expect("an axis");
        let text = |v: &str| format!(r#""{axis}": {{ "coordinate": {place}, "max_normal_speed": {v}"#);
        four_with(&text(was), &text(v))
    };
    let cut = |x, r| then(vec![on(Feed, x, r, 11.0)]);
    refused(&limit("X", "500.0"), &cut(20.0, 20.0), "runs X at 600, over the 500 mm/min", 1, &["A10"]);
    refused(&limit("Z", "400.0"), &cut(0.0, 10.0), "runs Z at", 1, &["A10"]);
    // The tip crosses the bar at 20 mm above the axis: only Y moves the machine.
    let side = vec![crate::grbl_indexed_a::at(Feed, 0.0, 10.0, 20.0, 11.0)];
    refused(&limit("Y", "400.0"), &then(side), "runs Y at", 1, &["A10"]);
}

#[test]
fn an_axis_with_no_stated_feed_limit_is_refused_when_it_moves_with_a() {
    let no = |line: &str| four_with(line, &line.replace(r#""max_normal_speed""#, r#""note""#));
    let a = no(r#""A": { "coordinate": 3, "max_normal_speed": 3600.0"#);
    refused(&a, &then(vec![on(Feed, 1.0, 20.0, 11.0)]), "moves A, and the machine states no feed rate limit for A", 1, &["A10"]);
    let x = no(r#""X": { "coordinate": 0, "max_normal_speed": 4000.0"#);
    refused(&x, &then(vec![on(Feed, 1.0, 20.0, 11.0)]), "moves X, and the machine states no feed rate limit for X", 1, &["A10"]);
    assert!(post(&x, &then(vec![on(Feed, 0.0, 20.0, 11.0)])).warnings.is_empty(), "X does not move");
}

/// The tip on the A centerline: the turn cuts no length, so F would not be finite.
#[test]
fn a_turn_that_moves_the_tip_no_distance_is_refused() {
    let moves = vec![on(Rapid, 0.0, 30.0, 0.0), on(Feed, 0.0, 0.0, 0.0), on(Feed, 0.0, 0.0, 10.0)];
    refused(&four(), &section("Pole", TURNS, moves), "moves the tip no distance on the part", 1, &["A0"]);
}

#[test]
fn an_f_that_rounds_to_zero_is_refused() {
    let crawl = at_feed(on(Feed, 1.0, 20.0, 11.0), Some(0.001));
    refused(&four(), &then(vec![crawl]), "would take over 1000 minutes - its G93 F cannot be written", 1, &["A10"]);
}

#[test]
fn a_feed_with_no_rate_is_refused_in_and_after_a_turning_operation() {
    refused(&four(), &then(vec![at_feed(on(Feed, 1.0, 20.0, 11.0), None)]), "a feed that turns A has no feed rate", 1, &["A10"]);
    let said = "a feed move with no feed rate in or after an operation that turns A";
    refused(&four(), &then(vec![at_feed(on(Feed, 1.0, 20.0, 10.0), None)]), said, 1, &["A10"]);
    // 0.4 mm/min would be written F0.
    refused(&four(), &then(vec![at_feed(on(Feed, 1.0, 20.0, 10.0), Some(0.4))]), said, 1, &["A10"]);
    // The next operation, whose first feed would run at the F of the last G93 line.
    let mut next = section("Next", "3-axis", vec![mv(Rapid, 5.0, 2.0, 32.0, None)]);
    let end = next.len() - 1;
    next.insert(end, at_feed(mv(Feed, 5.0, 2.0, 27.0, None), None));
    refused(&four(), &[then(vec![on(Feed, 1.0, 20.0, 11.0)]), next].concat(), said, 2, &["A10", "A11", "A0"]);
}

#[test]
fn a_half_turn_in_one_feed_is_refused() {
    let half = vec![on(Rapid, 0.0, 30.0, 0.0), on(Feed, 0.0, 20.0, 0.0), on(Feed, 0.0, 20.0, 180.0)];
    refused(&travel(-360.0, 360.0), &section("Half", TURNS, half), "by a half turn in one move - its direction is not stated", 1, &["A0"]);
}

#[test]
fn a_turn_that_leaves_its_straight_path_is_refused() {
    let swing = vec![on(Rapid, 0.0, 250.0, 0.0), on(Feed, 0.0, 240.0, 0.0), on(Feed, 0.0, 240.0, 170.0)];
    refused(&four(), &section("Swing", TURNS, swing), "leaves its straight path by more than 0.005 mm in 256 pieces", 1, &["A0"]);
}

#[test]
fn a_move_with_no_angle_or_a_b_or_c_tilt_is_refused_while_a_is_turned() {
    refused(&four(), &then(vec![mv(Feed, 5.0, 2.0, 27.0, None)]), "move without an A angle while A stands at A10 in an operation that turns A", 1, &["A10"]);
    let lean = |abc| then(vec![mv(Feed, 5.0, 2.0, 27.0, Some(abc))]);
    refused(&four(), &lean([10.0, 5.0, 0.0]), "tilt A10 B5 C0 - an A about X cannot reach it", 1, &["A10"]);
    refused(&four(), &lean([10.0, 0.0, 5.0]), "tilt A10 B0 C5 - an A about X cannot reach it", 1, &["A10"]);
}

/// Slice 3 of #8076 stays refused.
#[test]
fn a_turned_setup_is_refused_for_a_turning_operation() {
    let mut r = vec![param("PartTurn", json!("1 0 0 0 0 -1 0 1 0")), param("PartShift", json!("0 0 0"))];
    r.extend(turning());
    refused(&four(), &r, "operation Wrap: the setup turns the part", 0, &[]);
}

#[test]
fn a_second_rotary_is_refused_for_a_turning_operation() {
    let mut two = four();
    let rs = two["kinematics"]["static"]["rotaries"].as_array_mut().expect("the rotaries");
    let mut b = rs[0].clone();
    b["letter"] = json!("B");
    b["direction"] = json!([0.0, 1.0, 0.0]);
    rs.push(b);
    refused(&two, &turning(), "the A of this machine cannot be used: the machine does not state one rotary, an A", 0, &[]);
}

/// After a refusal nothing of a later operation is written either.
#[test]
fn nothing_posts_after_a_refused_turn() {
    let records = [then(vec![arc(20.0, 10.0)]), face("Face")].concat();
    refused(&four(), &records, "arc while A turns", 1, &["A10"]);
}
