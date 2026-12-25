//! #8600: beside a "Do not touch" item a tabbed 2D Contour gives a true reason
//! for the leads that it does not cut, and an arc at the item does not turn
//! the round corners elsewhere on the level into short lines.
//!
//! Gate map (#8600): covers camcraft_motion::machining2d (contour_avoid_piece, contour_avoid_clip, tab_leads).
//! Provenance: the inputs of the reviews of #8472, our own test; no vendor material.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, TAB_LEAD_BESIDE, TAB_LEAD_IN, TAB_LEAD_OUT, contour_avoid};
use camcraft_motion::verify::AvoidSpec;

use super::contour_tab_beside_avoid::{BESIDE_TOP, BOTTOM, TOP, item, params, region};
use super::contour_tab_lead_depth::{STEPDOWN, deepest};

fn has(t: &Toolpath, note: &str) -> bool {
    t.notes.iter().any(|n| n == note)
}

#[test]
fn a_ring_with_no_whole_level_gives_the_reason_of_the_item_for_its_missing_leads() {
    for stepdown in [20.0, 4.0] {
        let p = ContourParams { stepdown, tab_height: TOP - BOTTOM, ..params() };
        let t = contour_avoid(&region(), &p, &item(BESIDE_TOP, 40.0)).expect("tabs as high as the cut");
        assert!(has(&t, TAB_LEAD_BESIDE), "stepdown {stepdown}: {:?}", t.notes);
        assert!(!has(&t, TAB_LEAD_IN) && !has(&t, TAB_LEAD_OUT), "stepdown {stepdown}: no level above is whole: {:?}", t.notes);
        let no_lead = contour_avoid(&region(), &ContourParams { lead: Lead::None, ..p }, &item(BESIDE_TOP, 40.0)).expect("no lead");
        assert!(!has(&no_lead, TAB_LEAD_BESIDE), "no lead is asked, so none is missing: {:?}", no_lead.notes);
    }
}

#[test]
fn a_ring_with_whole_levels_above_its_tabs_keeps_their_reason() {
    let t = contour_avoid(&region(), &params(), &item(BESIDE_TOP, 40.0)).expect("whole levels above the tabs");
    assert!(has(&t, TAB_LEAD_IN) && has(&t, TAB_LEAD_OUT) && !has(&t, TAB_LEAD_BESIDE), "{:?}", t.notes);
}

fn shape(points: Vec<(f64, f64)>) -> Region {
    Region::new(vec![Loop::new(points.into_iter().map(|(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap()
}

/// An upright wall through all levels, from `a` to `b`.
fn upright(a: (f64, f64), b: (f64, f64)) -> AvoidSpec {
    let at = |q: (f64, f64), z| Point3::new(q.0, q.1, z);
    let mut spec = item(BESIDE_TOP, 40.0);
    spec.items[0].tris = vec![Triangle::new(at(a, 20.0), at(b, 20.0), at(b, 40.0)), Triangle::new(at(a, 20.0), at(b, 40.0), at(a, 40.0))];
    spec
}

/// The flat feeds of `t` at `z`.
fn flat(t: &Toolpath, z: f64) -> Vec<&Move> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == z && m.to.z == z).collect()
}

/// A plate 60 mm wide, its lower side bows out with R40. The item stands on
/// the bow: the arc of the bow touches it, and the corners do not.
#[test]
fn an_arc_at_the_item_leaves_the_round_corners_of_the_level_as_arcs() {
    let (cy, a) = (700_f64.sqrt(), (700_f64.sqrt()).atan2(30.0));
    let bow = (0..=96).map(|i| {
        let t = std::f64::consts::PI + a + (std::f64::consts::PI - 2.0 * a) * f64::from(i) / 96.0;
        (30.0 + 40.0 * t.cos(), cy + 40.0 * t.sin())
    });
    let plate = shape(bow.chain([(60.0, 60.0), (0.0, 60.0)]).collect());
    let p = ContourParams { side: Side::Inside, climb: false, tab_count: 2, blend_turns: true, blend_radius: Some(3.0), lead: Lead::None, ..params() };
    let t = contour_avoid(&plate, &p, &upright((25.0, -12.0), (35.0, -12.0))).expect("an item on the bow");
    assert!(t.is_chained() && t.all_finite());
    let z = TOP - STEPDOWN;
    let moves = flat(&t, z);
    let short = moves.iter().filter(|m| m.arc.is_none() && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 0.2).count();
    let arcs = moves.iter().filter(|m| m.arc.is_some()).count();
    assert!(arcs >= 4 && short <= 12, "Z{z}: {arcs} arcs and {short} lines shorter than 0.2 mm of {} feeds", moves.len());
}

/// Blend turns, tabs and an item in one job, on a part with an inside corner:
/// no feed is deeper than the stepdown.
#[test]
fn blend_turns_tabs_and_an_item_together_cut_no_deeper_than_the_stepdown() {
    let part = shape(vec![(0.0, 0.0), (60.0, 0.0), (60.0, 25.0), (25.0, 25.0), (25.0, 60.0), (0.0, 60.0)]);
    let mut bad = Vec::new();
    for side in [Side::Inside, Side::Outside] {
        let y = if side == Side::Inside { 1.0 } else { -7.0 };
        for lead in [Lead::None, Lead::Linear { length: 5.0 }, Lead::Tangential { radius: 8.0 }] {
            for (climb, level) in [(true, Link::Auto), (true, Link::KeepDown), (false, Link::Clearance)] {
                let mut p = ContourParams { side, lead, climb, blend_turns: true, ..params() };
                p.links.level = level;
                let what = format!("{side:?} {lead:?} climb={climb} {level:?}");
                let t = contour_avoid(&part, &p, &upright((25.0, y), (35.0, y))).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                let (d, k) = deepest(&t);
                if d > STEPDOWN + 1e-6 {
                    bad.push(format!("{what}: move {k} cuts {d:.3} mm: {:?}", t.moves[k]));
                }
                // The inside corner leaves no room for the tabs beside this lead:
                // the tabbed levels are refused by name there, and only there.
                let refused = t.notes.iter().any(|n| n.contains("the tabbed levels cut nothing on this loop"));
                assert_eq!(refused, side == Side::Inside && matches!(lead, Lead::Tangential { .. }), "{what}: {:?}", t.notes);
                assert_eq!(flat(&t, BOTTOM).is_empty(), refused, "{what}: the last level is cut, or refused by name");
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
