//! #7511: Rotary Flow's stepdown after earlier operations of its setup:
//! each level skips the air that their cuts surely left. On the stepdown
//! suite's oval tube in its round blank, after an indexed (3+2) rough
//! from two sides and after a ring rough that turns the part, each one
//! leaving a ledge across the band, the pins:
//! - the ladder skips more than it does with no earlier operation;
//! - every move a level drops keeps the whole tool - ball, flute, shank
//!   and holder, sampled along the move's motion in the level planned
//!   whole - out of the stock left, or is a move a level above cut. What
//!   is left is written down by hand from the fixture's numbers, not read
//!   from the kernel. The same moves without the ledge would drop moves
//!   that meet it, so the pin can see one;
//! - with no earlier operation, and with one that cut nothing that
//!   counts, the program is the same, byte for byte;
//! - where the earlier operations left nothing, the stepdown is planned
//!   as if they had cut nothing, and says so.
//!
//! Gate map (#7511): covers camcraft_motion::multiaxis
//! (rotary_ladder_carve, rotary_flow_ladder) on this crate's fixtures.
//!
//! Provenance: our own fixtures; nothing from vendor binaries.

use std::collections::HashSet;

use camcraft_motion::cl::{Move, MoveKind};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{
    rotary_flow_held_level, rotary_flow_ladder, rotary_flow_ladder_after, rotary_flow_levels, rotary_flow_levels_after, AxisControl, Levels, PriorCut,
};

use crate::fixture::*;
use crate::stepdown::{ladder, oval_pair, oval_tube, tool, BALL_R, BLANK_R, LEAVE};
use crate::stepdown_station::{add, feeds, round, skipped, Chord, Feed};

/// The station from which on a rough leaves its ledge, inside the band
/// (-2 to 2).
const LEDGE: f64 = 1.0;
/// The ring rough's tip radius.
const RING_R: f64 = 8.4;

fn feed(from: Point3, to: Point3, pose: [f64; 3]) -> Move {
    Move::new(MoveKind::Feed, from, to, Some(400.0)).with_axis(pose)
}

fn rapid(from: Point3, to: Point3, pose: [f64; 3]) -> Move {
    Move::new(MoveKind::Rapid, from, to, None).with_axis(pose)
}

fn end_mill(moves: Vec<Move>) -> PriorCut {
    PriorCut { moves, radius: 4.0, corner: 0.0, flute_len: 14.0 }
}

/// Lanes along X at the stations `zs`, the d8 end mill held on `side` Y,
/// its tip 8 from the axis.
fn lanes(side: f64, zs: &[f64]) -> PriorCut {
    let pose = [0.0, side, 0.0];
    let mut out: Vec<Move> = Vec::new();
    for &z in zs {
        let (a, b) = (p3(-16.0, 8.0 * side, z), p3(16.0, 8.0 * side, z));
        let from = out.last().map_or(p3(-16.0, 20.0 * side, z), |m| m.to);
        out.push(rapid(from, a, pose));
        out.push(feed(a, b, pose));
    }
    end_mill(out)
}

/// Rings at the stations `zs`, the d8 end mill radial, its tip at the
/// radius `tip`, a turn of 3 deg a move.
fn rings(tip: f64, zs: &[f64]) -> PriorCut {
    let mut out: Vec<Move> = Vec::new();
    for &z in zs {
        let at = |k: usize| {
            let th = TAU * (k % 120) as f64 / 120.0;
            (gp(tip, th, z), [th.cos(), th.sin(), 0.0])
        };
        let from = out.last().map_or(p3(20.0, 0.0, z), |m| m.to);
        out.push(rapid(from, at(0).0, at(0).1));
        out.extend((0..120).map(|k| feed(at(k).0, at(k + 1).0, at(k + 1).1)));
    }
    end_mill(out)
}

/// An earlier rough: its cuts, the same with the ledge cut too, and
/// whether a point of the blank still stands after the first.
type Rough = (&'static str, Vec<PriorCut>, Vec<PriorCut>, fn(Point3) -> bool);

fn roughs() -> [Rough; 2] {
    // Flat at y 8 on one side; on the other the ledge past z 1 stands.
    fn indexed(p: Point3) -> bool {
        !(p.y >= 8.0 || (p.y <= -8.0 && p.z <= LEDGE))
    }
    // Half a move's turn lifts the floor between two poses by 0.003.
    fn ringed(p: Point3) -> bool {
        !(p.x.hypot(p.y) >= RING_R + 0.01 && p.z <= LEDGE)
    }
    let all = [-6.0, -3.0, 0.0, 3.0, 6.0];
    let short = [-6.0, LEDGE - 4.0];
    [
        ("indexed", vec![lanes(1.0, &all), lanes(-1.0, &short)], vec![lanes(1.0, &all), lanes(-1.0, &all)], indexed),
        ("ringed", vec![rings(RING_R, &short)], vec![rings(RING_R, &all)], ringed),
    ]
}

fn lean(lead: f64, lag: f64) -> AxisControl {
    AxisControl { lead_deg: lead, lag_deg: lag, max_tilt_deg: Some(60.0) }
}

/// Whether the whole tool, sampled along the feed move, holds a point of
/// the blank that `stands`.
fn meets(f: &Feed, stands: fn(Point3) -> bool) -> bool {
    let t = tool();
    let bands = [(t.flute_len - BALL_R, BALL_R), (t.shank_len, 0.5 * t.shank_d), (t.holder_len, 0.5 * t.holder_d)];
    let radius_at = |h: f64| {
        if h < 0.0 {
            return (BALL_R * BALL_R - h * h).max(0.0).sqrt();
        }
        let mut top = 0.0;
        bands.iter().find(|(len, _)| { top += len; h <= top }).map_or(0.0, |b| b.1)
    };
    (0..=6).any(|k| {
        let s = k as f64 / 6.0;
        let l = [0, 1, 2].map(|i| f.p0[i] + (f.p1[i] - f.p0[i]) * s);
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        let n = p3(l[0] / n, l[1] / n, l[2] / n);
        let c = add(add(f.from, f.to - f.from, s), n, BALL_R);
        // Two directions across the tool (its pose is never along Z).
        let u = p3(n.y, -n.x, 0.0);
        let u = add(p3(0.0, 0.0, 0.0), u, 1.0 / u.dot(u).sqrt());
        let w = p3(n.y * u.z - n.z * u.y, n.z * u.x - n.x * u.z, n.x * u.y - n.y * u.x);
        (0..=20).any(|j| {
            let h = -BALL_R + 0.5 * j as f64;
            let rad = radius_at(h);
            (0..16).any(|q| {
                let (sin, cos) = (TAU * q as f64 / 16.0).sin_cos();
                [0.0, 0.5, 1.0].iter().any(|&k| {
                    let p = add(add(add(c, n, h), u, rad * k * cos), w, rad * k * sin);
                    p.x.hypot(p.y) < BLANK_R - 1e-6 && p.z.abs() < 7.0 && stands(p)
                })
            })
        })
    })
}

fn levels(c: &AxisControl, prior: &[PriorCut]) -> Levels {
    let (facets, t) = (oval_tube(), tool());
    let q = params(&t, Some(1.0));
    rotary_flow_levels_after(&oval_pair(), &facets, Some(&round()), &stated_axis(), &q, c, LEAVE, &ladder(), prior).expect("the oval ladder plans")
}

/// The dropped moves of `lv` that keep clear of what `stands`, and the
/// dropped moves that meet it and that no level above cut.
fn drops(lv: &Levels, c: &AxisControl, stands: fn(Point3) -> bool) -> (usize, usize) {
    let (facets, t) = (oval_tube(), tool());
    let q = params(&t, Some(1.0));
    let (mut clear, mut wrong) = (0, 0);
    let mut above: HashSet<Chord> = HashSet::new();
    for (floor, kept) in &lv.cut {
        let whole = rotary_flow_held_level(&oval_pair(), &facets, &round(), &stated_axis(), &q, c, LEAVE, lv.hop, *floor).expect("the whole level");
        let mine: HashSet<Chord> = feeds(kept).iter().map(|f| f.chord).collect();
        for f in feeds(&whole).iter().filter(|f| !mine.contains(&f.chord)) {
            if !meets(f, stands) {
                clear += 1;
            } else if !above.contains(&f.chord) {
                wrong += 1;
            }
        }
        above.extend(mine);
    }
    (clear, wrong)
}

#[test]
fn a_level_skips_what_an_earlier_operation_cut_and_never_the_ledge_it_left() {
    for (tag, prior, bare, stands) in roughs() {
        for (lt, c) in [("quiet", lean(0.0, 0.0)), ("lead 8", lean(8.0, 0.0)), ("lag 8", lean(0.0, 8.0))] {
            let tag = format!("{tag}, {lt}");
            let (with, without) = (levels(&c, &prior), levels(&c, &[]));
            let (a, b): (usize, usize) = (skipped(&with).iter().sum(), skipped(&without).iter().sum());
            assert!(a > b + 20, "{tag}: {a} moves skipped after the rough, {b} with no rough");
            let said = format!("skips the air that {} earlier operation(s)", prior.len());
            assert!(with.notes.iter().any(|n| n.contains(&said)), "{tag}: {:?}", with.notes);
            let (clear, wrong) = drops(&with, &c, stands);
            assert!(clear > 20 && wrong == 0, "{tag}: {clear} drops in air, {wrong} drops meet the stock left");
            // With the ledge cut away too, moves over it drop: the oracle
            // sees a ledge that a level skips.
            let (_, over) = drops(&levels(&c, &bare), &c, stands);
            assert!(over > 0, "{tag}: the fixture's ledge must stand in the way of a skipped move");
        }
    }
}

#[test]
fn the_joined_program_after_an_earlier_operation_is_proved_and_shorter() {
    let (facets, t) = (oval_tube(), tool());
    let q = params(&t, Some(1.0));
    for (tag, prior, _, _) in roughs() {
        let run = |prior: &[PriorCut]| {
            rotary_flow_ladder_after(&oval_pair(), &facets, Some(&round()), &stated_axis(), &q, &lean(0.0, 0.0), LEAVE, &ladder(), prior).expect(tag)
        };
        let (with, without) = (run(&prior), run(&[]));
        assert!(with.is_chained() && with.all_finite(), "{tag}");
        let fed = |p: &camcraft_motion::cl::Toolpath| p.moves.iter().filter(|m| m.kind == MoveKind::Feed).count();
        assert!(fed(&with) < fed(&without), "{tag}: {} feed moves, {} without the rough", fed(&with), fed(&without));
        no_gouge(&with, &facets, BALL_R);
    }
}

#[test]
fn with_nothing_cut_ahead_the_program_is_byte_for_byte_the_same() {
    let (facets, t): (Vec<Triangle>, _) = (oval_tube(), tool());
    let q = params(&t, Some(1.0));
    let c = lean(0.0, 0.0);
    let today = rotary_flow_ladder(&oval_pair(), &facets, Some(&round()), &stated_axis(), &q, &c, LEAVE, &ladder()).expect("today");
    let mut parked = lanes(1.0, &[-3.0, 0.0, 3.0]);
    for m in &mut parked.moves {
        (m.kind, m.feed) = (MoveKind::Rapid, None);
    }
    for (tag, prior) in [("none", vec![]), ("only rapids", vec![parked])] {
        let after = rotary_flow_ladder_after(&oval_pair(), &facets, Some(&round()), &stated_axis(), &q, &c, LEAVE, &ladder(), &prior).expect(tag);
        assert_eq!(format!("{after:?}"), format!("{today:?}"), "{tag}");
    }
    let lv = rotary_flow_levels(&oval_pair(), &facets, Some(&round()), &stated_axis(), &q, &c, LEAVE, &ladder()).expect("levels");
    assert!(lv.notes.iter().all(|n| !n.contains("earlier operation")), "{:?}", lv.notes);
}

#[test]
fn after_an_operation_that_left_nothing_the_stepdown_is_planned_whole() {
    let (facets, t) = (oval_tube(), tool());
    let q = params(&t, Some(1.0));
    let c = lean(0.0, 0.0);
    // Inside the oval's least radius, 6: no move of the band meets stock.
    let prior = [rings(5.5, &[-6.0, -3.0, 0.0, 3.0, 6.0])];
    let run = |prior: &[PriorCut]| rotary_flow_ladder_after(&oval_pair(), &facets, Some(&round()), &stated_axis(), &q, &c, LEAVE, &ladder(), prior).expect("planned");
    let (after, today) = (run(&prior), run(&[]));
    assert_eq!(format!("{:?}", after.moves), format!("{:?}", today.moves));
    let extra: Vec<&String> = after.notes.iter().filter(|n| !today.notes.contains(n)).collect();
    assert!(extra.len() == 1 && extra[0].contains("already cut all"), "{extra:?}");
}
