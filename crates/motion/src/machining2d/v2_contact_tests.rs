//! #7791: the contact angle of a flat path against values that are known
//! from its geometry: `acos(1 - step / r)` for a step on a straight wall, a
//! half turn for a slot, nothing for a second pass, and the peak of a corner
//! that the grid of `quality::measure` steps over.
//!
//! Gate map (#7791): covers motion::machining2d (v2_contact).

use super::*;
use crate::cl::PathBuilder;
use crate::geo2d::Loop;

const R: f64 = 3.0;

fn block(x: f64, y: f64) -> Region {
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(x, 0.0), Point2::new(x, y), Point2::new(0.0, y)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// Feeds through `pts` at Z -2, with a rapid to the first one.
fn feeds(runs: &[&[(f64, f64)]]) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(-20.0, -20.0, 5.0));
    for run in runs {
        for (i, (x, y)) in run.iter().enumerate() {
            let to = Point3::new(*x, *y, -2.0);
            if i == 0 {
                b.push(MoveKind::Rapid, to, None);
            } else {
                b.push(MoveKind::Feed, to, Some(600.0));
            }
        }
    }
    b.finish()
}

#[test]
fn a_step_along_a_wall_reads_its_angle_and_a_second_pass_reads_none() {
    let walls = block(60.0, 40.0);
    for step in [0.3, 1.2, 3.0, 4.5] {
        // The tool comes from outside and takes `step` off the lower edge.
        let y = step - R;
        let path = feeds(&[&[(-10.0, y), (70.0, y)]]);
        let want = (1.0 - step / R).acos().to_degrees();
        let (deg, _) = largest(&walls, &path, R);
        assert!((deg - want).abs() < 1.5, "step {step}: {deg}, expected {want}");
        let again = feeds(&[&[(-10.0, y), (70.0, y)], &[(-10.0, y), (70.0, y)]]);
        let mut second = again.clone();
        second.moves = again.moves[2..].to_vec();
        assert!(largest(&walls, &second, R).0 > 0.0, "alone it cuts");
        assert_eq!(largest(&walls, &again, R).0, deg, "the second pass adds nothing");
    }
}

#[test]
fn a_slot_reads_a_half_turn_and_a_lifted_return_over_it_reads_none() {
    let walls = block(60.0, 40.0);
    let slot = feeds(&[&[(-10.0, 20.0), (50.0, 20.0)]]);
    let (deg, _) = largest(&walls, &slot, R);
    assert!(deg > 177.0, "{deg}");
    let back = |z: f64| {
        let mut path = slot.clone();
        let mut b = PathBuilder::new(path.end().expect("end"));
        b.push(MoveKind::Feed, Point3::new(50.0, 20.0, z), Some(600.0));
        b.push(MoveKind::Feed, Point3::new(30.0, 20.0, z), Some(600.0));
        path.moves.extend(b.finish().moves);
        path
    };
    // Only the way back is read: the slot itself is a cut of a half turn.
    let only = |path: Toolpath| {
        let before: Vec<Track> = path.moves[..path.moves.len() - 1].iter().filter(|m| m.kind == MoveKind::Feed && m.to.z <= path.moves[path.moves.len() - 1].to.z + SAME_Z).map(Track::of).collect();
        one(&walls, &before, &Track::of(&path.moves[path.moves.len() - 1]), R, 0.0).0
    };
    // The points stand 0.01 mm outside the rim: a wall that the tool only
    // rubs reads acos((r + 0.005) / (r + 0.01)), and never less than it is.
    let rub = ((R + 0.5 * OUT) / (R + OUT)).acos().to_degrees();
    assert!(only(back(-1.8)) <= rub + 0.5, "over the slot it is in air: {}", only(back(-1.8)));
    assert!(only(back(-4.0)) > 177.0, "under the slot the block is solid");
}

/// The review of #8805: the contact has its peak a few hundredths before the
/// end of a straight move. Here a web of 0.1 mm stands between two cross
/// slots: the arc is one run until the nose of the tool is through it.
#[test]
fn a_peak_just_before_the_end_of_a_straight_move_is_read() {
    let walls = block(60.0, 40.0);
    let path = feeds(&[&[(20.0, -10.0), (20.0, 50.0)], &[(26.1, 50.0), (26.1, -10.0)], &[(19.8, 20.0), (20.13, 20.0)]]);
    let before: Vec<Track> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).take(2).map(Track::of).collect();
    let last = Track::of(path.moves.last().expect("the last move"));
    let (deg, at) = one(&walls, &before, &last, R, 0.0);
    let want = 2.0 * (1.0 - 0.1 / R).acos().to_degrees();
    assert!((deg - want).abs() < 3.0, "{deg}, expected {want}");
    // The nose is at the far side of the web at X 20.1, the points 0.01 before.
    assert!((at.x - 20.09).abs() < 0.025, "{at:?}");
}

#[test]
fn an_arc_reads_as_its_chords() {
    let walls = block(80.0, 80.0);
    let (c, rad) = (Point2::new(40.0, 40.0), 12.0);
    let hole = |b: &mut PathBuilder, rad: f64, arcs: bool| {
        b.push(MoveKind::Rapid, Point3::new(c.x + rad, c.y, -2.0), None);
        if arcs {
            b.push_arc(MoveKind::Feed, Point3::new(c.x - rad, c.y, -2.0), Some(600.0), c, true);
            b.push_arc(MoveKind::Feed, Point3::new(c.x + rad, c.y, -2.0), Some(600.0), c, true);
        } else {
            for i in 1..=720 {
                let a = TAU * f64::from(i) / 720.0;
                b.push(MoveKind::Feed, Point3::new(c.x + rad * a.cos(), c.y + rad * a.sin(), -2.0), Some(600.0));
            }
        }
    };
    let read = |arcs: bool| {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
        hole(&mut b, rad, arcs);
        let first = b.finish();
        let mut b = PathBuilder::new(first.end().expect("end"));
        hole(&mut b, rad + 1.0, arcs);
        let before: Vec<Track> = first.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(Track::of).collect();
        let next = b.finish();
        let cuts: Vec<Track> = next.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(Track::of).collect();
        // The first quarter: the closing end of the circle is cut twice.
        one(&walls, &before, &cuts[0], R, 0.0).0
    };
    // A step of 1 mm from the hole of radius 15: law of cosines.
    let want = ((15.0_f64 * 15.0 - 13.0 * 13.0 - 9.0) / (2.0 * 13.0 * 3.0)).acos().to_degrees();
    let (arc, chords) = (read(true), read(false));
    assert!((arc - want).abs() < 1.5 && (chords - want).abs() < 2.0, "{arc}, {chords}, expected {want}");
}

/// A helix is on the floor at its end only: a cut across it before its flat
/// circle takes the ramp that still stands, and after the circle nothing.
#[test]
fn a_helix_clears_the_floor_by_its_flat_circle_only() {
    let walls = block(60.0, 40.0);
    let c = Point2::new(30.0, 20.0);
    let at = |x: f64, z: f64| Point3::new(c.x + x, c.y, z);
    let read = |flat: bool| {
        let mut b = PathBuilder::new(at(2.9, 0.0));
        b.push_arc(MoveKind::Feed, at(-2.9, -1.0), Some(200.0), c, true);
        b.push_arc(MoveKind::Feed, at(2.9, -2.0), Some(200.0), c, true);
        if flat {
            b.push_arc(MoveKind::Feed, at(-2.9, -2.0), Some(600.0), c, true);
            b.push_arc(MoveKind::Feed, at(2.9, -2.0), Some(600.0), c, true);
        }
        b.push(MoveKind::Feed, at(-2.9, -2.0), Some(600.0));
        largest(&walls, &b.finish(), R).0
    };
    assert!(read(false) > 170.0, "{}", read(false));
    // At its end the tool rubs the wall of the hole: 2 * 4.7 degrees, by the
    // law of cosines for circles of 2.9 + 3.005 and 3.01 mm.
    assert!(read(true) < 10.0, "{}", read(true));
}

/// The bound from the coarse points hides no arc: with it and without it the
/// worst angle of a path is the same.
#[test]
fn the_coarse_bound_changes_no_reading() {
    let walls = block(60.0, 40.0);
    let path = feeds(&[&[(-10.0, -1.8), (70.0, -1.8)], &[(-10.0, 0.7), (40.0, 0.7), (40.0, 30.0)], &[(20.0, 45.0), (37.0, 12.0)]]);
    let tracks: Vec<Track> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(Track::of).collect();
    let alone = (0..tracks.len()).map(|i| one(&walls, &tracks[..i], &tracks[i], R, 0.0).0).fold(0.0_f64, f64::max);
    let (deg, _) = largest(&walls, &path, R);
    assert_eq!(deg, alone);
    // Each run of hits is within its bound, for each length and place.
    for n in 0..60 {
        for at in 0..COARSE {
            let hit = |k: usize| k >= at && k < at + n;
            let coarse = longest((0..RIM).step_by(COARSE).map(hit));
            assert!(longest((0..RIM).map(hit)) <= COARSE * (coarse + 1), "{n} at {at}");
        }
    }
}
