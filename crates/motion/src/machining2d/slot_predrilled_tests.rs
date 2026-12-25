//! Pins of the Slot's pre-drilled entry (#1449, third slice): a proved
//! hole inside the cutter-centre stadium is plunged straight down to each
//! level it is open to, the cut leaves it inside the stadium, and every
//! level or slot it cannot serve keeps the asked entry, said by name.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::links::{Approach, Links};

use super::super::predrilled::PreHole;
use super::super::slots::{SlotParams, slot_drilled};
use super::slot;

const A: Point2 = Point2 { x: -10.0, y: 0.0 };
const B: Point2 = Point2 { x: 10.0, y: 0.0 };

/// A 12 mm slot (-10, 0) -> (10, 0) cut with a 6 mm tool: the cutter
/// centre band is 3 mm either side of the axis. Levels -2, -4, -6.
fn params(width: f64, entry: Entry3D, predrilled: bool) -> SlotParams {
    SlotParams {
        tool_diameter: 6.0,
        width,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: Some(2.0),
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        stepover: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links { approach: Approach { predrilled, center_cutting: true, ..Approach::DEFAULT }, ..Links::PLANAR },
    }
}

fn run(p: &SlotParams, holes: &[PreHole]) -> Toolpath {
    slot_drilled(A, B, p, holes).unwrap_or_else(|e| panic!("slot: {e:?}"))
}

fn hole(x: f64, y: f64, floor: f64) -> Vec<PreHole> {
    vec![PreHole { at: Point2::new(x, y), floor }]
}

/// The first descent onto `z`: a straight feed down at `(x, y)`?
fn plunged_at(t: &Toolpath, z: f64, x: f64, y: f64) -> bool {
    t.moves
        .iter()
        .find(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9 && (m.to.z - z).abs() < 1e-9)
        .is_some_and(|m| m.arc.is_none() && (m.to.x - x).abs() < 1e-9 && (m.to.y - y).abs() < 1e-9 && m.from.x == m.to.x && m.from.y == m.to.y)
}

fn helix_moves(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.arc.is_some() && m.to.z < m.from.z - 1e-9).count()
}

fn noted(t: &Toolpath, s: &str) -> bool {
    t.notes.iter().any(|n| n.contains(s))
}

/// Every move under the top keeps the cutter centre in the band.
fn inside_band(t: &Toolpath, h: f64) -> bool {
    t.moves.iter().filter(|m| m.to.z < 0.0).all(|m| m.to.x.abs() <= 10.0 + h + 1e-6 && m.to.y.abs() <= h + 1e-6)
}

#[test]
fn a_hole_in_the_band_is_plunged_on_every_level_and_the_cut_leaves_it() {
    let t = run(&params(12.0, Entry3D::Helix, true), &hole(0.0, 0.0, -10.0));
    for z in [-2.0, -4.0, -6.0] {
        assert!(plunged_at(&t, z, 0.0, 0.0), "level {z}: {:?}", t.notes);
    }
    assert_eq!(helix_moves(&t), 0, "no helix where the hole serves: {:?}", t.notes);
    assert!(noted(&t, "down the pre-drilled hole at (0.000, 0.000)"), "{:?}", t.notes);
    // The plunge is followed by a sideways cut at the level, from the hole.
    let at = t.moves.iter().position(|m| m.to.z == -2.0 && m.from.z > -2.0).unwrap_or_else(|| panic!("no plunge"));
    let next = &t.moves[at + 1];
    assert!(next.kind == MoveKind::Feed && next.from.z == -2.0 && next.to.z == -2.0, "{next:?}");
    assert!(inside_band(&t, 3.0), "the cutter centre left the slot's band");
}

/// Do two straight feeds at one plane cross in XY away from their ends?
fn crossing(t: &Toolpath) -> Option<(usize, usize)> {
    let flat: Vec<(usize, &crate::cl::Move)> = t
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind == MoveKind::Feed && m.arc.is_none() && m.from.z == m.to.z)
        .collect();
    let cross = |p: (f64, f64), q: (f64, f64), r: (f64, f64), s: (f64, f64)| {
        let o = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        let (d1, d2, d3, d4) = (o(r, s, p), o(r, s, q), o(p, q, r), o(p, q, s));
        d1 * d2 < -1e-12 && d3 * d4 < -1e-12
    };
    for (x, (i, a)) in flat.iter().enumerate() {
        for (j, b) in flat.iter().skip(x + 1) {
            if a.from.z == b.from.z
                && cross((a.from.x, a.from.y), (a.to.x, a.to.y), (b.from.x, b.from.y), (b.to.x, b.to.y))
            {
                return Some((*i, *j));
            }
        }
    }
    None
}

#[test]
fn the_split_walk_crosses_none_of_its_own_moves_and_still_cuts_both_walls() {
    for (x, y) in [(0.0, 0.0), (-10.0, 0.0), (6.0, -2.0)] {
        for blend in [false, true] {
            let mut p = params(12.0, Entry3D::Helix, true);
            p.blend_turns = blend;
            let t = run(&p, &hole(x, y, -10.0));
            assert_eq!(crossing(&t), None, "hole ({x}, {y}), blend {blend}: {:?}", t.notes);
            assert!(plunged_at(&t, -2.0, x, y), "hole ({x}, {y}), blend {blend}: {:?}", t.notes);
            for z in [-2.0, -4.0, -6.0] {
                let at = |wy: f64| t.moves.iter().any(|m| m.to.z == z && (m.to.y - wy).abs() < 1e-6);
                assert!(at(-3.0) && at(3.0), "level {z}: a wall row is missing");
            }
            assert!(inside_band(&t, 3.0), "hole ({x}, {y}), blend {blend}");
        }
    }
}

#[test]
fn a_plunge_entry_slot_proves_the_hole_too() {
    // Under Plunge the slot used to dive at its row start on the wall;
    // with a hole it plunges down the hole instead.
    let t = run(&params(12.0, Entry3D::Plunge, true), &hole(-4.0, 1.0, -10.0));
    assert!(plunged_at(&t, -2.0, -4.0, 1.0), "{:?}", t.notes);
    assert!(inside_band(&t, 3.0));
}

#[test]
fn a_shallow_hole_serves_only_the_levels_it_reaches() {
    let t = run(&params(12.0, Entry3D::Helix, true), &hole(0.0, 0.0, -3.0));
    assert!(plunged_at(&t, -2.0, 0.0, 0.0), "{:?}", t.notes);
    assert!(!plunged_at(&t, -4.0, 0.0, 0.0));
    assert!(helix_moves(&t) > 0, "the deeper levels keep the helix");
    assert!(noted(&t, "above this level at Z -4.000"), "{:?}", t.notes);
    assert!(inside_band(&t, 3.0));
}

#[test]
fn a_hole_outside_the_band_leaves_the_slot_as_it_was_and_says_so() {
    let p = params(12.0, Entry3D::Plunge, true);
    let t = run(&p, &hole(0.0, 5.0, -10.0));
    assert!(noted(&t, "no proved hole lies inside the slot's cutter-centre band"), "{:?}", t.notes);
    let plain = slot(A, B, &p).unwrap_or_else(|e| panic!("slot: {e:?}"));
    assert_eq!(format!("{:?}", t.moves), format!("{:?}", plain.moves));
}

#[test]
fn a_full_width_slot_keeps_its_dive_and_says_so() {
    let p = params(6.0, Entry3D::Plunge, true);
    let t = run(&p, &hole(-10.0, 0.0, -10.0));
    assert!(noted(&t, "a full-width slot has no room beside its centre line"), "{:?}", t.notes);
    let plain = slot(A, B, &p).unwrap_or_else(|e| panic!("slot: {e:?}"));
    assert_eq!(format!("{:?}", t.moves), format!("{:?}", plain.moves));
}

#[test]
fn with_the_flag_off_the_holes_are_never_read() {
    let p = params(12.0, Entry3D::Helix, false);
    let t = run(&p, &hole(0.0, 0.0, -10.0));
    let plain = slot(A, B, &p).unwrap_or_else(|e| panic!("slot: {e:?}"));
    assert_eq!(format!("{:?}", t.moves), format!("{:?}", plain.moves));
    assert_eq!(t.notes, plain.notes);
}

#[test]
fn a_tool_that_is_not_centre_cutting_goes_down_the_hole_too() {
    // #1449: the proof opens the tool's whole disc to the hole's floor.
    let mut p = params(12.0, Entry3D::Helix, true);
    p.links.approach.center_cutting = false;
    let t = run(&p, &hole(0.0, 0.0, -10.0));
    for z in [-2.0, -4.0, -6.0] {
        assert!(plunged_at(&t, z, 0.0, 0.0), "level {z}: {:?}", t.notes);
    }
    assert_eq!(helix_moves(&t), 0, "{:?}", t.notes);
    assert!(!noted(&t, "not centre-cutting"), "{:?}", t.notes);
    assert!(inside_band(&t, 3.0));
}
