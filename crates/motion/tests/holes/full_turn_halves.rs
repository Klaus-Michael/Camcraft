//! #3491 item 2: a generator writes a full turn as two halves, never as
//! one arc record whose end is its start: no arc of these generators turns
//! more than half a circle, and each fixture's arcs turn exactly the
//! circles its parameters ask for. Float noise can put the end of
//! a one-record full turn a little ahead of its start, and the arc floor
//! (`cl::arc_floor`, #4675) and the stream writer (#3442) then read it as
//! a short arc and write a straight move. The law is stated in
//! `docs/decisions/4675-arc-floor.md`; this pins it over the
//! generators that make full turns: Circular with its helix entry, both
//! Bore strategies and Thread.
//!
//! Provenance: our own invariant; the full-circle reading of an arc record
//! whose end is its start is RS-274 / ISO 6983 circular interpolation.
//!
//! Gate map: covers camcraft_motion::machining2d (circular, bore,
//! bore_helix, thread_ride), camcraft_motion::entry.

use std::f64::consts::{PI, TAU};

use camcraft_motion::cl::{ARC_FLOOR_CHORD, ArcPlane, Move, ThreadHand, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{
    BoreHole, BoreParams, BoreStrategy, CircularParams, PassStart, ThreadHole, ThreadParams, ThreadPasses, bore, circular,
    thread_mill,
};

/// The true sweep (radians, in the sense of travel) of each arc of `t`,
/// by move index; an arc whose in-plane ends are equal (a full turn stated
/// as one record) reads as a whole turn.
fn sweeps(t: &Toolpath) -> Vec<(usize, f64)> {
    t.moves
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let a = m.arc?;
            let (u0, v0, _) = a.plane.uvw(m.from);
            let (u1, v1, _) = a.plane.uvw(m.to);
            let (cu, cv) = match a.plane {
                ArcPlane::Xz => (a.center.y, a.center.x),
                _ => (a.center.x, a.center.y),
            };
            if u0 == u1 && v0 == v1 {
                return Some((i, TAU));
            }
            let (a0, a1) = ((v0 - cv).atan2(u0 - cu), (v1 - cv).atan2(u1 - cu));
            Some((i, (if a.ccw { a1 - a0 } else { a0 - a1 }).rem_euclid(TAU)))
        })
        .collect()
}

/// The law over one toolpath that must cut exactly `arcs` arc records
/// turning `half_turns` half circles in all: no arc turns more than half a
/// circle, the arc count and the summed sweep are exact, and no straight
/// move is shorter than the arc floor. The exact counts catch a one-record
/// full turn whose end float noise put a little *ahead* of its start: the
/// floor makes it a line of about 1e-8 mm, or, where the generator snaps
/// the ends to its lattice first, a move with equal in-plane ends (a
/// vertical feed, or nothing at all). It leaves no arc past half a turn,
/// but its turn is gone (#3491 item 2), and a lower bound would not see
/// one turn of many go.
fn law(name: &str, t: &Toolpath, arcs: usize, half_turns: usize) {
    assert!(t.arc_count() > 0, "{name}: the fixture makes arcs");
    let all = sweeps(t);
    let past: Vec<_> = all.iter().filter(|&&(_, s)| s > PI + 1e-9).collect();
    assert!(past.is_empty(), "{name}: arcs past half a turn (move, sweep) {past:?}");
    assert_eq!(all.len(), arcs, "{name}: arc records");
    let got = all.iter().map(|&(_, s)| s).sum::<f64>() / PI;
    assert!((got - half_turns as f64).abs() < 1e-6, "{name}: the arcs turn {got:.6} half circles, not {half_turns}");
    let len = |m: &Move| {
        let d = m.to - m.from;
        d.dot(d).sqrt()
    };
    let crumbs: Vec<_> = t
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.arc.is_none() && m.from != m.to && len(m) < ARC_FLOOR_CHORD)
        .map(|(i, m)| (i, len(m)))
        .collect();
    assert!(crumbs.is_empty(), "{name}: straight moves under the arc floor (move, length) {crumbs:?}");
}

fn square(h: f64) -> Region {
    let l = Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]);
    Region::new(vec![l.expect("loop")]).expect("region")
}

#[test]
fn circular_writes_each_full_turn_as_two_halves() {
    for start in [PassStart::Inside, PassStart::Outside] {
        let p = CircularParams {
            pass_start: start,
            links: Links::PLANAR,
            center: Point2::new(0.0, 0.0),
            radius: 12.0,
            vault: false,
            bottom_z: -6.0,
            top_z: 0.0,
            tool_diameter: 6.0,
            stock_to_leave: 0.0,
            stepover: 2.0,
            stepdown: 2.0,
            clearance_z: 10.0,
            retract_z: Some(2.0),
            feed: 1000.0,
            plunge_feed: 300.0,
            climb: true,
            entry: Entry3D::Helix,
            helix_radius: 1.5,
        };
        let t = circular(&square(12.0), &p).unwrap_or_else(|e| panic!("circular: {e}"));
        // Three levels (6 mm at 2 mm), each of five rings (radius 9 to 1 at
        // 2 mm) of two halves and four half-turn steps of radius 1 between
        // them: 14 halves. The helix entry adds two turns (4 halves) into
        // each level: a later level's helix starts at the floor above plus
        // the plunge height (#6138), not on that floor.
        // 18 + 18 + 18 = 54 arcs, every one a half turn.
        law(&format!("circular {start:?}"), &t, 54, 54);
    }
}

#[test]
fn bore_writes_each_full_turn_as_two_halves() {
    let strategies = [BoreStrategy::Rings, BoreStrategy::Helical { spring_pass: true }];
    for strategy in strategies {
        let p = BoreParams {
            strategy,
            holes: vec![BoreHole { xy: Point2::new(10.0, 5.0), radius: 5.5, top_z: 0.0, floor_z: -7.0, through: false, stepped: false }],
            tool_diameter: 6.0,
            corner_radius: 0.0,
            stock_to_leave: 0.0,
            stepdown: 1.0,
            through_allowance: 1.0,
            clearance_z: 10.0,
            retract_z: Some(5.0),
            feed: 600.0,
            plunge_feed: 200.0,
            climb: true,
            tolerance: 0.01,
            entry: if strategy == BoreStrategy::Rings { Entry3D::Helix } else { Entry3D::Plunge },
            helix_radius: 1.0,
            links: Links::PLANAR,
        };
        let t = bore(&p).unwrap_or_else(|e| panic!("bore {strategy:?}: {e}"));
        // Seven levels of 1 mm.
        let (arcs, half_turns) = match strategy {
            // The helix entry: two turns (4 halves) into each level, as a
            // later level's helix starts at the floor above plus the plunge
            // height (#6138), 28 halves; then the 6 mm cutter in the 11 mm
            // hole rides one ring per level, and #3756 writes each ring as
            // the shared ring set's two exact half turns:
            // 28 + 14 = 42 arcs, 28 + 14 half turns.
            BoreStrategy::Rings => (42, 42),
            // A helix of 1 mm pitch from z 2 down to the 7 mm
            // floor: 9 turns, 18 halves; then the floor circle and its
            // spring pass, 2 halves each: 22 arcs, every one a half turn.
            BoreStrategy::Helical { .. } => (22, 22),
        };
        law(&format!("bore {strategy:?}"), &t, arcs, half_turns);
    }
}

#[test]
fn thread_writes_each_full_turn_as_two_halves() {
    let p = ThreadParams {
        through_run: None,
        holes: vec![ThreadHole { xy: Point2::new(0.0, 0.0), radius: 12.0, top_z: 0.0, floor_z: -6.0, stepped: false, through: false }],
        pitch: 1.5,
        tool_diameter: 6.0,
        rows: 1,
        infeed: 0.3,
        external: false,
        hand: ThreadHand::Right,
        climb: true,
        passes: ThreadPasses::default(),
        clearance_z: 10.0,
        r_z: None,
        retract_z: None,
        feed: 400.0,
        plunge_feed: 120.0,
        form: Default::default(),
    };
    let t = thread_mill(&p).unwrap_or_else(|e| panic!("thread: {e:?}"));
    // The 1.5 mm pitch is cut in three radial passes at the 0.3 mm infeed.
    // Each pass is a half-turn lead in, 6 mm of thread at the 1.5 mm pitch
    // (4 turns, 8 halves) and a half-turn lead out: 3 x 10 = 30 arcs,
    // every one a half turn.
    law("thread", &t, 30, 30);
}
