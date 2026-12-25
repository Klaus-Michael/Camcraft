//! #8152: the floors the cuts ahead cleared, read for a staged Face.
//! Provenance: our own fixtures (a 10 mm flat end mill on straight rows).

use super::*;
use crate::cl::Move;
use crate::geometry::Point3;

const R: f64 = 5.0;
const RAW: f64 = 25.4;
const FLOOR: f64 = 24.13;

fn feed(a: (f64, f64), b: (f64, f64), z: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, z), Point3::new(b.0, b.1, z), Some(1000.0))
}

/// Rows along X from -50 to 50 at Y -20, -16, .. 20 (4 mm stepover).
fn rows(z: f64, dy: f64) -> Vec<Move> {
    (0..11).map(|i| -20.0 + 4.0 * f64::from(i) + dy).map(|y| feed((-50.0, y), (50.0, y), z)).collect()
}

fn cut(moves: Vec<Move>) -> PriorCut {
    PriorCut { moves, radius: R, corner: 0.0, flute_len: 22.0 }
}

fn path(moves: Vec<Move>) -> Toolpath {
    Toolpath { moves, ..Toolpath::default() }
}

/// A grid that reads the raw top everywhere (the wall the grid pads into).
fn raw_grid(_: &Region) -> Option<f64> {
    Some(RAW)
}

fn proved(floors: &Floors, finish: Vec<Move>) -> Option<f64> {
    floors.proved(&path(finish), R, Some(RAW), &mut raw_grid).expect("the read runs")
}

#[test]
fn a_finish_on_the_rows_of_its_rough_reads_the_rough_floor() {
    let floors = Floors::of(&[cut(rows(FLOOR, 0.0))], RAW).expect("the rough is read");
    assert_eq!(proved(&floors, rows(24.003, 0.0)), Some(FLOOR));
}

#[test]
fn a_finish_past_the_rough_by_more_than_the_flank_ring_is_not_proved() {
    let floors = Floors::of(&[cut(rows(FLOOR, 0.0))], RAW).expect("the rough is read");
    // The top row moves 5 um out: inside the ring, still proved.
    assert_eq!(proved(&floors, vec![feed((-50.0, 20.005), (50.0, 20.005), 24.003)]), Some(FLOOR));
    // 0.1 mm out, past the ring: the tool's end meets the raw wall.
    assert_eq!(proved(&floors, vec![feed((-50.0, 20.1), (50.0, 20.1), 24.003)]), None);
}

/// The cuts ahead are read [`SURE`] small (the post's arc fit and rounding):
/// a top row 0.025 mm out is inside the flank ring of a cut read at its true
/// flat, but not of the cut as it is read, so it is not proved.
#[test]
fn a_finish_past_the_rough_by_the_post_tolerance_is_not_proved() {
    let floors = Floors::of(&[cut(rows(FLOOR, 0.0))], RAW).expect("the rough is read");
    assert_eq!(proved(&floors, vec![feed((-50.0, 20.025), (50.0, 20.025), 24.003)]), None);
}

/// A ramp ahead clears its disc only down to its upper end: the floor under
/// a finish on the ramp's run is that end, not its lower one.
#[test]
fn a_ramp_ahead_clears_down_to_its_upper_end_only() {
    let mut moves = rows(24.8, 0.0);
    moves.push(Move::new(MoveKind::Feed, Point3::new(-30.0, 0.0, 24.2), Point3::new(30.0, 0.0, 24.6), Some(300.0)));
    let floors = Floors::of(&[cut(moves)], RAW).expect("the rough is read");
    assert_eq!(proved(&floors, vec![feed((-30.0, 0.0), (30.0, 0.0), 24.0)]), Some(24.6));
}

#[test]
fn a_rapid_down_that_stops_in_the_grid_stock_is_not_proved() {
    let floors = Floors::of(&[cut(rows(FLOOR, 0.0))], RAW).expect("the rough is read");
    let down = |z: f64| Move::new(MoveKind::Rapid, Point3::new(-50.0, -20.0, 40.0), Point3::new(-50.0, -20.0, z), None);
    let mut over = vec![down(26.13)];
    over.extend(rows(24.003, 0.0));
    assert_eq!(proved(&floors, over), Some(FLOOR), "a rapid that stops over the wall's top");
    let mut into = vec![down(25.0)];
    into.extend(rows(24.003, 0.0));
    assert_eq!(proved(&floors, into), None, "a rapid that stops under the wall's top beside it");
}

#[test]
fn the_lowest_floor_that_holds_the_finish_is_read() {
    // A first level over the whole rows, a second deeper level on the
    // middle rows only.
    let mut moves = rows(24.8, 0.0);
    moves.extend(rows(24.2, 0.0).into_iter().skip(3).take(5));
    let floors = Floors::of(&[cut(moves)], RAW).expect("the rough is read");
    assert_eq!(proved(&floors, vec![feed((-30.0, 0.0), (30.0, 0.0), 24.0)]), Some(24.2));
    assert_eq!(proved(&floors, rows(24.0, 0.0)), Some(24.8));
}

#[test]
fn a_cut_whose_flute_does_not_reach_the_raw_top_is_not_read() {
    let short = PriorCut { flute_len: 1.0, ..cut(rows(FLOOR, 0.0)) };
    assert!(Floors::of(&[short], RAW).is_none());
}

#[test]
fn a_ball_is_not_read_and_a_bull_nose_reads_its_flat() {
    let ball = PriorCut { corner: R, ..cut(rows(FLOOR, 0.0)) };
    assert!(Floors::of(&[ball], RAW).is_none());
    let bull = PriorCut { corner: 1.0, ..cut(rows(FLOOR, 0.0)) };
    let floors = Floors::of(&[bull], RAW).expect("the flat is read");
    assert_eq!(proved(&floors, rows(24.003, 0.0)), None, "the corner's ring is not cleared to the floor");
    assert_eq!(proved(&floors, vec![feed((-40.0, 0.0), (40.0, 0.0), 24.0)]), Some(FLOOR));
}

#[test]
fn a_rapid_ahead_removes_nothing_and_a_posed_cut_is_not_read() {
    let rapids: Vec<Move> = rows(FLOOR, 0.0).into_iter().map(|m| Move { kind: MoveKind::Rapid, feed: None, ..m }).collect();
    assert!(Floors::of(&[cut(rapids)], RAW).is_none());
    let mut posed = rows(FLOOR, 0.0);
    posed[0].axis = Some([0.0, 0.0, 1.0]);
    assert!(Floors::of(&[cut(posed)], RAW).is_none());
}
