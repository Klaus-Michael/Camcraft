//! The written numbers of an exact ride (#6594 S3a).

use std::f64::consts::FRAC_PI_2;

use super::*;

const ZERO: [f64; 3] = [0.0; 3];

#[test]
fn a_short_arc_that_the_rounding_turns_round_is_refused() {
    // 0.0011 mm long, anticlockwise. As written it goes from (8, 2.001) to
    // (8.002, 2.001) about (0, 0): nearly a whole circle.
    let (a, b) = ([8.000_490, 2.000_510], [8.001_510, 2.000_900]);
    let turn = Piece::arc(a, b, [0.0, 0.0], true).expect("arc").turn();
    assert!(turn > 0.0 && turn < 2e-5, "{turn}");
    let written = Piece::arc([8.0, 2.001], [8.002, 2.001], [0.0, 0.0], true).expect("arc").turn();
    assert!(written > 6.0, "{written}");
    for inch in [false, true] {
        assert!(Words::new(ZERO, inch).arc(a, b, [0.0, 0.0], true, 9.0).is_err(), "inch {inch}");
    }
}

#[test]
fn an_arc_is_given_as_its_words_state_it() {
    let said = Words::new(ZERO, false).arc([10.000_4, 0.0], [0.0, 10.000_4], [0.000_4, 0.0], true, 9.0).expect("written");
    assert_eq!(said.len(), 1, "each post writes the same numbers: {said:?}");
    let Piece::Arc { c, r, turn, ramp, .. } = said[0] else { panic!("an arc") };
    assert!(c[0].abs() < 1e-9 && c[1].abs() < 1e-9 && (r - 10.0).abs() < 1e-9 && ramp < 1e-9, "{said:?}");
    assert!((turn - FRAC_PI_2).abs() < 1e-9);
}

#[test]
fn a_centre_that_a_post_moves_is_in_the_list() {
    // The written radii differ by 0.003 mm: over the limit of 0.002 mm, so
    // LinuxCNC and Tormach move the centre by one digit or two.
    let said = Words::new(ZERO, false).arc([10.0, 0.0], [0.0, 10.003], [0.0, 0.0], true, 9.0).expect("written");
    assert_eq!(said.len(), 2, "{said:?}");
    let centre = |p: &Piece| match p {
        Piece::Arc { c, .. } => *c,
        Piece::Line { .. } => panic!("an arc"),
    };
    let ramp = |p: &Piece| match p {
        Piece::Arc { ramp, .. } => *ramp,
        Piece::Line { .. } => panic!("an arc"),
    };
    assert!(ramp(&said[0]) > 0.002 && ramp(&said[1]) < 0.002, "{said:?}");
    let moved = centre(&said[1]);
    assert!(moved[0].hypot(moved[1]) > 0.000_9 && moved[0].hypot(moved[1]) < 0.003, "{moved:?}");
}

#[test]
fn the_share_of_a_straight_word_counts_each_rounding() {
    let half = |origin, inch| Words::new(origin, inch).half();
    assert!((half(ZERO, false) - 0.000_5).abs() < 1e-12);
    assert!((half([22.0, 89.5, 15.001], false) - 0.000_5).abs() < 1e-12);
    // An origin between two micrometres makes the post round again.
    assert!((half([22.000_3, 0.0, 0.0], false) - 0.001).abs() < 1e-12);
    assert!((half(ZERO, true) - 0.001_77).abs() < 1e-12);
    let off = Words::new([0.000_3, 0.0, 0.0], false).arc([10.0, 0.0], [0.0, 10.0], [0.0, 0.0], true, 9.0).expect("written");
    assert!(off.len() > 1, "three and four decimals are other numbers: {off:?}");
    // Half a digit: the post may write either number.
    assert!(Words::new([0.000_5, 0.0, 0.0], false).arc([10.0, 0.0], [0.0, 10.0], [0.0, 0.0], true, 9.0).is_err());
}

#[test]
fn an_arc_that_the_stream_writes_straight_is_judged_straight() {
    // Both ends round to points on one ray from the centre.
    let said = Words::new(ZERO, false).arc([10.0, 0.0], [10.001, 0.000_4], [0.0, 0.0], true, 9.0).expect("written");
    assert!(matches!(said.as_slice(), [Piece::Line { .. }]), "{said:?}");
}

#[test]
fn the_second_of_two_blocks_counts_its_centre_from_the_point_that_is_not_rounded() {
    // Over half a turn about (0, 0), radius 3.0004, the work offset 0.0004 in
    // Y. The middle point stands at -3000.8 digits and is written as -3001.
    // The increment to the centre is 3000.4, written as 3000, so the control
    // turns about -1 digit: Y -0.0006.
    let said = Words::new([0.0, 0.000_4, 0.0], false).arc([-3.0, 0.049], [3.0, 0.049], [0.0, 0.0], true, 9.0).expect("written");
    let found = said.iter().any(|p| match p {
        Piece::Arc { c, t0, r, .. } => c[0].abs() < 1e-9 && (c[1] + 0.000_6).abs() < 1e-9 && (t0 + FRAC_PI_2).abs() < 1e-9 && (r - 3.0).abs() < 1e-9,
        Piece::Line { .. } => false,
    });
    assert!(found, "{said:?}");
}
