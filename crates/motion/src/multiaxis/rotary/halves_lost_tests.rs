//! #7072 review: Rotary Parallel keeps the lost-coverage mark of each
//! half when it joins them, and its own reach notes carry the mark. A
//! path that says it left material uncut never reads `ok`.
//!
//! Provenance: our own fixtures (a turned bar with a dovetail groove).

use super::super::{rotary_parallel, AxisControl};
use super::*;
use crate::finishing3d::{self, Finish3DParams};

const STILL: AxisControl = AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: None };

fn pass(x: f64) -> Toolpath {
    Toolpath::new(vec![Move::new(MoveKind::Feed, Point3::new(x, 0.0, 1.0), Point3::new(x + 1.0, 0.0, 1.0), Some(100.0))])
}

/// A profile (x, radius) that starts and ends on the axis, turned about it.
fn turned_bar(profile: &[(f64, f64)]) -> Vec<Triangle> {
    const N: usize = 64;
    let p = |(x, rho): (f64, f64), k: usize| {
        let th = std::f64::consts::TAU * (k % N) as f64 / N as f64;
        Point3::new(x, rho * th.cos(), rho * th.sin())
    };
    let mut t = Vec::new();
    for w in profile.windows(2) {
        for k in 0..N {
            let (a, b, c, d) = (p(w[0], k), p(w[0], k + 1), p(w[1], k + 1), p(w[1], k));
            if w[0].1 > 0.0 {
                t.push(Triangle::new(a, b, c));
            }
            if w[1].1 > 0.0 {
                t.push(Triangle::new(a, c, d));
            }
        }
    }
    t
}

fn params() -> Finish3DParams {
    Finish3DParams {
        gap_link: finishing3d::GapLink::Jump,
        pattern: finishing3d::FinishPattern::Parallel,
        stepover: Some(1.5),
        tool_diameter: 6.0,
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 10.0,
        bottom_z: -10.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// Each half has a lost note of its own, a lost note of both, and an
/// information note: the joined path has each lost note once, in `notes`
/// and in `lost`, and the information note stays information.
#[test]
fn the_joined_halves_keep_the_lost_mark_of_both() {
    let half = |x: f64, own: &str| {
        let mut h = pass(x);
        h.notes = vec!["an entry ramps".into(), own.into(), "both: refused".into()];
        h.lost = vec![own.into(), "both: refused".into()];
        h
    };
    let path = joined(half(0.0, "half A: 2 samples refused"), half(5.0, "half B: 3 samples refused"));
    let lost = ["half A: 2 samples refused", "both: refused", "half B: 3 samples refused"];
    assert_eq!(path.lost, lost, "a join drops no lost mark");
    assert_eq!(path.notes.len(), 4, "each note once: {:?}", path.notes);
    assert!(lost.iter().all(|n| path.notes.iter().any(|m| m == n)), "{:?}", path.notes);
}

/// Through the generator: the ball cannot enter the undercut of a dovetail
/// groove, so the raster refuses samples there. The finished path has that
/// note as lost coverage, not only as text.
#[test]
fn a_dovetail_groove_marks_rotary_parallel_incomplete() {
    let bar = turned_bar(&[(0.0, 0.0), (0.0, 10.0), (22.0, 10.0), (17.0, 5.0), (43.0, 5.0), (38.0, 10.0), (60.0, 10.0), (60.0, 0.0)]);
    let path = rotary_parallel(&bar, &params(), &STILL).expect("the two halves");
    let refused: Vec<&String> = path.notes.iter().filter(|n| n.contains("reported not cut")).collect();
    assert!(!refused.is_empty(), "the fixture refuses samples: {:?}", path.notes);
    for n in refused {
        assert!(path.lost.contains(n), "a refused note reads as information: {n}; lost {:?}", path.lost);
    }
}

/// A reach note says that a surface stays uncut: it is lost coverage. The
/// full-turn note of a path that reaches all of it is information.
#[test]
fn a_reach_note_is_lost_coverage_and_the_full_turn_note_is_not() {
    let bar = turned_bar(&[(0.0, 0.0), (0.0, 3.0), (20.0, 3.0), (20.0, 0.0)]);
    let ring = |from: i32, to: i32| {
        let moves = (from..=to)
            .step_by(5)
            .map(|deg| {
                let th = f64::from(deg).to_radians();
                let (y, z) = (4.0 * th.sin(), 4.0 * th.cos() - 1.0);
                Move::new(MoveKind::Feed, Point3::new(0.5, y, z), Point3::new(19.5, y, z), Some(100.0))
            })
            .collect();
        Toolpath::new(moves)
    };
    let mut upper = ring(-90, 90);
    finish_notes(&mut upper, &bar, 1.0, 0.55, -10.0, 0.05, true);
    assert!(!upper.notes.is_empty() && upper.notes.iter().all(|n| n.contains("stays uncut")), "{:?}", upper.notes);
    assert_eq!(upper.lost, upper.notes, "a surface that stays uncut is lost coverage");
    let mut whole = ring(-180, 175);
    finish_notes(&mut whole, &bar, 1.0, 0.55, -10.0, 0.05, true);
    assert_eq!(whole.notes, [UNDER.to_owned()]);
    assert!(whole.lost.is_empty(), "{:?}", whole.lost);
}

/// #7472 with #7207: the stepdown ladder lays down the same raster, so a
/// sample it refuses is lost coverage in the laddered program too, not
/// only text in its notes.
#[test]
fn a_dovetail_groove_marks_the_rotary_parallel_ladder_incomplete() {
    use crate::multiaxis::{axis, rotary_parallel_ladder, Ladder, ParallelJob, RadialHeights};
    let bar = turned_bar(&[(0.0, 0.0), (0.0, 10.0), (22.0, 10.0), (17.0, 5.0), (43.0, 5.0), (38.0, 10.0), (60.0, 10.0), (60.0, 0.0)]);
    let blank = turned_bar(&[(0.0, 0.0), (0.0, 11.0), (60.0, 11.0), (60.0, 0.0)]);
    let ax = axis::fit(&bar).expect("the bar's axis");
    let p = params();
    let job = ParallelJob { facets: &bar, stock: Some(&blank), picked: None, ax, p: &p, c: &STILL, radial: RadialHeights::default(), leave: 0.0, avoid: None };
    let path = rotary_parallel_ladder(&job, &Ladder { stepdown: 8.0, max_passes: None }).expect("the one-level ladder plans");
    let refused: Vec<&String> = path.notes.iter().filter(|n| n.contains("reported not cut")).collect();
    assert!(!refused.is_empty(), "the fixture refuses samples: {:?}", path.notes);
    for n in refused {
        assert!(path.lost.contains(n), "a refused note reads as information: {n}; lost {:?}", path.lost);
    }
}
