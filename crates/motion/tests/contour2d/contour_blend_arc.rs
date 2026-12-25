//! #8795: 2D Contour that stays down between its levels by an arc. The feed
//! back to the start of the arc runs at the level just cut. Where Blend
//! turns left stock in an inside corner, that feed must not go into it: no
//! feed cuts deeper than one stepdown.
//!
//! Provenance: the input of issue #8795 and the height map of
//! `contour_blend_ramp`; no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_link,
//! contour_way_cut, contour_avoid_emit).

use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Region;
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

use super::contour_blend_ramp::{assert_one_stepdown, keep_down, params, ring};

const LEADS: [Lead; 2] = [Lead::Linear { length: 1.5 }, Lead::Arc { radius: 1.5 }];
/// Three depths with a thin last level, whose arc has its own chord, and
/// one where each step is 4 mm.
const BOTTOMS: [f64; 4] = [26.0, 22.0, 18.0, 20.5];

/// The issue's cross: four inside corners at (+-6, +-6) and eight in the arms.
fn cross() -> Region {
    let pts = [
        (-6.0, -20.0),
        (6.0, -20.0),
        (6.0, -6.0),
        (20.0, -6.0),
        (20.0, 6.0),
        (6.0, 6.0),
        (6.0, 20.0),
        (-6.0, 20.0),
        (-6.0, 6.0),
        (-20.0, 6.0),
        (-20.0, -6.0),
        (-6.0, -6.0),
    ];
    Region::new(vec![ring(&pts)]).expect("cross")
}

pub(super) fn arc_params(blend_turns: bool, lead: Lead, bottom_z: f64) -> ContourParams {
    ContourParams { side: Side::Inside, lead, bottom_z, ..params(Entry3D::Ramp, blend_turns, keep_down(Entry3D::Arc)) }
}

/// The path stays down at each level link.
fn assert_stays_down(t: &Toolpath, case: &str) {
    assert!(t.is_chained() && t.all_finite(), "{case}");
    assert!(!t.notes.iter().any(|n| n.contains("retract and re-enter")), "{case}: it stays down: {:?}", t.notes);
}

#[test]
fn the_feed_back_to_a_stay_down_arc_cuts_one_stepdown() {
    for lead in LEADS {
        for bottom in BOTTOMS {
            for blend in [true, false] {
                let t = contour(&cross(), &arc_params(blend, lead, bottom)).expect("a legal contour");
                let case = format!("{lead:?}, Bottom Z {bottom}, blend {blend}");
                assert_stays_down(&t, &case);
                assert_one_stepdown(&t, &case);
            }
        }
    }
}

/// Without a rounded corner the ring itself cut the chord, so the arc stays:
/// the law does not replace an arc that was correct.
#[test]
fn a_sharp_ring_keeps_its_stay_down_arc() {
    for lead in LEADS {
        for bottom in BOTTOMS {
            let t = contour(&cross(), &arc_params(false, lead, bottom)).expect("a legal contour");
            assert!(!t.notes.iter().any(|n| n.contains("no stay-down arc")), "{lead:?}, {bottom}: {:?}", t.notes);
        }
    }
}

/// A "Do not touch" box from `lo` to `hi`, for the 6 mm tool.
pub(super) fn box_item(lo: [f64; 3], hi: [f64; 3]) -> AvoidSpec {
    let v = |i: usize| {
        let pick = |k: usize| if i >> k & 1 == 1 { hi[k] } else { lo[k] };
        Point3::new(pick(0), pick(1), pick(2))
    };
    let quads = [[4, 5, 7, 6], [0, 2, 3, 1], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let tris = quads.iter().flat_map(|q| [Triangle::new(v(q[0]), v(q[1]), v(q[2])), Triangle::new(v(q[0]), v(q[2]), v(q[3]))]);
    let cutter = Cutter::flat(&ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: 3.0,
        shank_len: 30.0,
        holder_radius: 3.0,
        holder_len: 20.0,
    });
    AvoidSpec { items: vec![AvoidItem { label: "item".into(), tris: tris.collect(), edges: vec![] }], cutter, clearance: 1.0 }
}

/// The emitter of a contour with a "Do not touch" item calls the same link.
#[test]
fn the_same_feed_beside_a_do_not_touch_item_cuts_one_stepdown() {
    let item = box_item([12.0, 12.0, 10.0], [16.0, 16.0, 30.0]); // in the wall, 3 mm away from the reach of the ring
    for lead in LEADS {
        for bottom in BOTTOMS {
            let t = contour_avoid(&cross(), &arc_params(true, lead, bottom), &item).expect("a legal contour");
            let case = format!("Do not touch, {lead:?}, Bottom Z {bottom}");
            assert_stays_down(&t, &case);
            assert_one_stepdown(&t, &case);
        }
    }
}
