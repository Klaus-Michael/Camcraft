//! #7523 slice 2: a turn past the letters' pole is cut there; the
//! controller then walks the circle the seat proved.

use super::*;
use crate::cl::MoveKind;

const DEG: f64 = std::f64::consts::PI / 180.0;

/// The radial pose at `deg` about X (the bar of the app's fixtures).
fn about_x(deg: f64) -> [f64; 3] {
    [0.0, (deg * DEG).cos(), (deg * DEG).sin()]
}

/// A feed on a radius-2.51 ring about X from `d0` to `d1` degrees, held
/// before at the pose of `d0`.
fn turn(d0: f64, d1: f64, pose: impl Fn(f64) -> [f64; 3]) -> Vec<Move> {
    let at = |d: f64| {
        let p = pose(d);
        Point3::new(p[0] * 2.51 + 1.0, p[1] * 2.51, p[2] * 2.51)
    };
    let mut held = Move::new(MoveKind::Feed, at(d0), at(d0), Some(100.0));
    held.axis = Some(pose(d0));
    let mut m = Move::new(MoveKind::Feed, at(d0), at(d1), Some(100.0));
    m.axis = Some(pose(d1));
    vec![held, m]
}

/// The largest angle (rad) between the letters' walk of each move and the
/// great circle between its poses.
fn off_circle(moves: &[Move]) -> f64 {
    let mut held = moves[0].axis.map(p3);
    let mut worst = 0.0f64;
    for m in moves {
        let (a, b) = (held.unwrap(), m.axis.map(p3).unwrap());
        held = Some(b);
        let (la, lb) = (axis_to_angles([a.x, a.y, a.z]), axis_to_angles([b.x, b.y, b.z]));
        for k in 0..=64 {
            let u = f64::from(k) / 64.0;
            let l = [la[0] + (lb[0] - la[0]) * u, la[1] + (lb[1] - la[1]) * u, 0.0];
            worst = worst.max(angle(p3(angles_to_axis(l).unwrap()), slerp(a, b, u)));
        }
    }
    worst
}

#[test]
fn a_turn_past_the_pole_is_cut_there_and_its_letters_keep_the_circle() {
    // 187.5 -> 180 degrees ends on the pole (the axis along -Y): the B
    // letter flips 180 -> 0 over the move. 187.5 -> 172.5 passes it.
    for (d0, d1, pieces) in [(187.5, 180.0, 3), (187.5, 172.5, 4), (-7.5, 7.5, 4), (180.0, 187.5, 3)] {
        let moves = turn(d0, d1, about_x);
        assert!(off_circle(&moves) > 0.05, "{d0} -> {d1}: the letters leave the circle uncut");
        let out = walk_letters("Rotary Flow", moves.clone()).unwrap();
        assert_eq!(out.len(), pieces, "{d0} -> {d1}: {out:#?}");
        assert!(off_circle(&out) < 1e-7, "{d0} -> {d1}: {}", off_circle(&out));
        // The pieces are the proved motion: one line, one circle, the same ends.
        let (m, last) = (&moves[1], out.last().unwrap());
        assert_eq!((out[1].from, last.to, last.axis), (m.from, m.to, m.axis));
        for p in &out[1..] {
            let (ab, ap) = (m.to - m.from, p.to - m.from);
            assert!(ab.cross(ap).dot(ab.cross(ap)).sqrt() < 1e-12, "{p:?} is off the line");
            let a = p3(p.axis.unwrap());
            let (t, ta, tb) = (angle(p3(about_x(d0)), p3(about_x(d1))), angle(p3(about_x(d0)), a), angle(a, p3(about_x(d1))));
            assert!((ta + tb - t).abs() < 1e-9, "{p:?} is off the circle");
        }
    }
}

/// A bar tilted about Y still turns through the pole, but its ends read
/// `B` = the tilt, not exactly 0 or 180: a cut pose too near the pole
/// reads `B` off by float noise there, its pieces leave the circle, and
/// the turn was refused as a `B` wrap (#8554, the twin of #8171's pin).
/// Each turn is cut, and keeps the circle.
#[test]
fn a_turn_past_the_pole_of_a_bar_tilted_about_y_is_cut_there() {
    let mut wrong = Vec::new();
    for tilt in [2.0, 7.0, 20.0, -12.0] {
        let (s, c) = ((tilt * DEG).sin(), (tilt * DEG).cos());
        let tilted = move |d: f64| {
            let p = about_x(d);
            [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s]
        };
        // Short turns and the long ones (to 170 degrees), where the cut
        // pose's `B` noise weighs the most.
        for (d0, d1, pieces) in [(-7.5, 7.5, 4), (187.5, 172.5, 4), (-5.0, 10.0, 4), (187.5, 180.0, 3), (-20.0, 20.0, 4), (-45.0, 45.0, 4), (-85.0, 85.0, 4), (260.0, 100.0, 4)] {
            let moves = turn(d0, d1, tilted);
            assert!(off_circle(&moves) > 0.05, "{tilt} deg, {d0} -> {d1}: the letters leave the circle uncut");
            match walk_letters("Rotary Flow", moves) {
                Ok(out) if out.len() == pieces && off_circle(&out) < 1e-7 => {}
                Ok(out) => wrong.push(format!("{tilt} deg, {d0} -> {d1}: {} moves, {} rad off", out.len(), off_circle(&out))),
                Err(e) => wrong.push(format!("{tilt} deg, {d0} -> {d1}: {e}")),
            }
        }
    }
    assert!(wrong.is_empty(), "{} of 32 turns are not cut at the pole:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_turn_the_letters_follow_is_left_whole() {
    for (d0, d1) in [(172.5, 180.0), (7.5, 0.0), (-82.5, -90.0), (90.0, 97.5)] {
        let moves = turn(d0, d1, about_x);
        assert_eq!(walk_letters("Rotary Flow", moves.clone()).unwrap(), moves, "{d0} -> {d1}");
    }
}

#[test]
fn a_turn_through_the_b_wrap_is_refused_by_name() {
    // About Y the axis is (sin, 0, cos): B wraps from 180 to -180 under the bar.
    let about_y = |d: f64| [(d * DEG).sin(), 0.0, (d * DEG).cos()];
    let e = walk_letters("Rotary Flow", turn(172.5, 187.5, about_y)).unwrap_err().to_string();
    assert!(e.contains("Rotary Flow: move 1 turns the tool") && e.contains("B wraps through 180 degrees"), "{e}");
}

/// Where a turn is cut, the tip and the pose are cut at the SAME share of
/// the move: the pieces are the proved motion only so. The pole off the
/// middle (-5 -> +10 degrees: +Y at a third; 190 -> 175: -Y at two thirds).
#[test]
fn each_piece_ends_its_tip_and_its_pose_at_one_share_of_the_turn() {
    for (d0, d1) in [(-5.0, 10.0), (190.0, 175.0), (-1.0, 14.0)] {
        let moves = turn(d0, d1, about_x);
        let m = moves[1];
        let (a, b) = (p3(about_x(d0)), p3(about_x(d1)));
        let out = walk_letters("Rotary Flow", moves).unwrap();
        assert_eq!(out.len(), 4, "{d0} -> {d1}: {out:#?}");
        let line = m.to - m.from;
        for p in &out[1..] {
            // The pose stops SHORT before (after) the pole where the tip
            // stands on it: a share of SHORT / t between them, no more.
            let tip = (p.to - m.from).dot(line) / line.dot(line);
            let pose = angle(a, p3(p.axis.unwrap())) / angle(a, b);
            let slack = SHORT / angle(a, b) + 1e-12;
            assert!((tip - pose).abs() < slack, "{d0} -> {d1}: the tip ends at {tip}, the pose at {pose}: {p:?}");
        }
        let pole = (0.0 - d0) / (d1 - d0);
        let pole = if d0 > 90.0 { (180.0 - d0) / (d1 - d0) } else { pole };
        let flip = &out[2];
        assert_eq!(flip.from, flip.to, "the flip does not travel");
        let at = (flip.to - m.from).dot(line) / line.dot(line);
        assert!((at - pole).abs() < 1e-9, "{d0} -> {d1}: the flip stands at {at}, the pole at {pole}");
    }
}

/// A zero `x` of either sign is one pose: a turn under the bar whose
/// poses read -0 and +0 is no B wrap (it was refused before).
#[test]
fn a_signed_zero_is_no_b_wrap() {
    let mut moves = turn(-100.0, -95.0, about_x);
    moves[0].axis = moves[0].axis.map(|a| [-0.0, a[1], a[2]]);
    let out = walk_letters("Rotary Flow", moves.clone()).expect("no wrap");
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|m| m.axis.unwrap()[0].is_sign_positive()), "{out:?}");
}
