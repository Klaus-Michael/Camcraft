//! #8444, the entry arm: a pocket with a ledge along its walls and an
//! island in its middle. The outer ring stops at the ledge, so on the next
//! level the island's ring is the first one, and its start stands over the
//! core that no earlier move cut. With entry `Plunge` and no transition
//! (or transition `Plunge`) the dive in the room fed there at full depth.
//!
//! Gate map (#8444): covers camcraft_motion::machining2d (contour_bore,
//! contour_step, contour_peck, contour_region).
//! Provenance: deterministic synthetic boxes; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle, cube};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{Lead, contour_on_picked};

use super::bore_carried_ramp::{bore, max_bite_from};

const STEPDOWN: f64 = 2.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).expect("rectangle")
}

/// A 60 x 60 pocket with its floor at Z -10, a ledge 6 wide at Z -4 along
/// all four walls, and a 16 x 16 island at (-5, 5) up to Z 0.
fn ledge_and_island() -> (Vec<Triangle>, Vec<std::ops::Range<usize>>) {
    let mut part = Vec::new();
    let mut bodies = Vec::new();
    for (lo, hi) in [
        ([-36.0, -36.0, -16.0], [36.0, 36.0, -10.0]),
        ([-36.0, -36.0, -10.0], [36.0, -30.0, 0.0]),
        ([-36.0, 30.0, -10.0], [36.0, 36.0, 0.0]),
        ([-36.0, -30.0, -10.0], [-30.0, 30.0, 0.0]),
        ([30.0, -30.0, -10.0], [36.0, 30.0, 0.0]),
        ([-30.0, -30.0, -10.0], [30.0, -24.0, -4.0]),
        ([-30.0, 24.0, -10.0], [30.0, 30.0, -4.0]),
        ([-30.0, -24.0, -10.0], [-24.0, 24.0, -4.0]),
        ([24.0, -24.0, -10.0], [30.0, 24.0, -4.0]),
        ([-13.0, -3.0, -10.0], [3.0, 13.0, 0.0]),
    ] {
        let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
        let start = part.len();
        part.extend(cube(p(lo), p(hi)).facets.iter().copied());
        bodies.push(start..part.len());
    }
    (part, bodies)
}

fn path(transition: Option<Entry3D>, level: Link, carried: f64) -> Toolpath {
    let (part, bodies) = ledge_and_island();
    let region = Region::new(vec![rect(-30.0, -30.0, 30.0, 30.0), rect(-13.0, -3.0, 3.0, 13.0)]).expect("pocket");
    let mut links = Links { level, transition, ..Links::PLANAR };
    if carried > 0.0 {
        links.approach.material_top = Some(carried);
        links.approach.stock_top = Some(carried);
    }
    let mut p = bore(Entry3D::Plunge, STEPDOWN, links);
    p.bottom_z = -10.0;
    p.lead = Lead::None;
    contour_on_picked(&region, &part, &bodies, &p).expect("picked pocket contour")
}

/// Before the fix the feed to the island ring at Z -6 cut 6 mm, and 11 mm
/// under 5 mm of carried stock. The first level is not measured: it takes
/// the carried stock on each of its two rings.
#[test]
fn plunge_entry_never_feeds_to_the_island_ring_across_uncut_core() {
    let mut bad = Vec::new();
    for transition in [None, Some(Entry3D::Plunge)] {
        for level in [Link::Clearance, Link::Retract] {
            for carried in [0.0, 5.0] {
                let case = format!("{transition:?} {level:?} carried={carried}");
                let t = path(transition, level, carried);
                assert!(t.is_chained() && t.all_finite(), "{case}: chained");
                let low = t.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
                assert!((low + 10.0).abs() < 1e-6, "{case}: lowest level {low}; notes {:?}", t.notes);
                let first_z = if carried > 0.0 { 0.0 } else { -STEPDOWN };
                let lower = t
                    .moves
                    .iter()
                    .position(|m| m.kind != MoveKind::Rapid && m.to.z < first_z - 1e-6)
                    .expect("a lower level");
                let (bite, idx, z, kind) = max_bite_from(&t, carried, lower, 3.0);
                if bite > STEPDOWN + 1e-3 {
                    bad.push(format!("{case}: move {idx} ({kind:?} to Z {z:.3}) bit {bite:.3} mm"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
