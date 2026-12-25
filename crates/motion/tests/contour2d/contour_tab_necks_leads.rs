//! 2D Contour tabs cut free by their own leads (#6747): two islands close
//! together, each ring with a lead at both ends of each tab. The lead-out
//! before a tab and the lead-in after it run out across the material beside
//! the tab; with the kerf of the other ring they can cut that material away
//! on both sides, so the tab joins nothing. Read from the material that the
//! posted moves leave (shape mask, `common::tab_neck`) or from the named
//! hold.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour, tab_clear).

use crate::common;

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};
use camcraft_motion::path_picks::PathPicks;
use common::tab_neck::{Neck, tab_necks};

const D: f64 = 6.0;
const W: f64 = 4.0;
const BOTTOM: f64 = -4.0;
const TAB_TOP: f64 = BOTTOM + 1.0;
/// The meter reads a neck to about one cell (0.1 mm).
const TOL: f64 = 0.25;

const LEADS: [Lead; 3] = [Lead::Perpendicular { length: 4.0 }, Lead::Arc { radius: 3.0 }, Lead::Tangential { radius: 2.0 }];

fn lp(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()
}

/// Two islands `g` apart: 30 x 30, and 30 x 50 beside it (the `pair` of
/// `contour_tab_necks`).
fn pair(g: f64) -> Region {
    Region::new(vec![
        lp(&[(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)]),
        lp(&[(30.0 + g, 0.0), (60.0 + g, 0.0), (60.0 + g, 50.0), (30.0 + g, 50.0)]),
    ])
    .unwrap()
}

/// Tool D 6, 4 tabs W 4 and 1 high, as in `contour_tab_necks`.
fn cut(part: &Region, lead: Lead) -> Toolpath {
    let p = ContourParams {
        tool_diameter: D,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: BOTTOM,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 4,
        tab_width: W,
        tab_height: TAB_TOP - BOTTOM,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    };
    contour(part, &p).unwrap()
}

fn necks(part: &Region, t: &Toolpath) -> Vec<Neck> {
    tab_necks(part, t, D, TAB_TOP, 0.1).unwrap()
}

/// The tab of the small island on its wall that faces the other island
/// (x = 30, the ring at x = 33), as the meter finds it.
fn facing(n: &[Neck]) -> Option<Neck> {
    n.iter().copied().find(|k| k.at.x > 29.0 && k.at.x < 37.0 && k.at.y > 0.0 && k.at.y < 30.0)
}

/// The notes on the tabs themselves, not the ones on a dropped lead (#8369).
fn tab_notes(t: &Toolpath) -> Vec<&String> {
    t.notes.iter().filter(|s| s.starts_with("tabs:") && !s.contains("the tabbed levels have no lead-")).collect()
}

/// The `leaves only N mm` number of the note on the tab near `(x, _)`.
fn thin_note(t: &Toolpath, x: f64) -> Option<f64> {
    let head = format!("tab near ({x:.3},");
    t.notes.iter().filter(|s| s.contains(&head)).find_map(|s| {
        let rest = s.split("leaves only ").nth(1)?;
        rest.split(' ').next()?.parse().ok()
    })
}

/// The small island's loop is held by name: its tab is cut free.
fn cut_free(t: &Toolpath) -> bool {
    t.notes.iter().any(|s| {
        s.starts_with("tabs:")
            && s.contains("the tab near (33.000,")
            && s.contains("is cut free: its own two leads")
            && s.contains("cut nothing on this loop")
    })
}

#[test]
fn without_leads_the_narrow_strip_keeps_its_note() {
    // pair(14): 8 mm between the two ring centre lines, 2 mm of stock
    // between the kerfs. No lead crosses it: the tab keeps the 2 mm strip,
    // and the note says so.
    let part = pair(14.0);
    let t = cut(&part, Lead::None);
    assert!(!cut_free(&t), "{:?}", tab_notes(&t));
    assert_eq!(thin_note(&t, 33.0), Some(2.0), "{:?}", tab_notes(&t));
    let k = facing(&necks(&part, &t)).expect("the facing tab");
    assert!((k.width - 2.0).abs() <= TOL, "{k:?}");
}

#[test]
fn a_tab_cut_free_by_its_own_leads_and_the_next_ring_holds_the_loop() {
    // #6747: pair(14) with a lead. On main the note read "leaves only 2.000
    // (1.824, 0.417) mm", but the lead-out before the tab and the lead-in
    // after it reach the other ring's kerf: the 2 mm strip is cut on both
    // sides, and the shape mask reads a neck of 0. Now the small island's
    // loop is held by name and its tabbed levels cut nothing.
    let part = pair(14.0);
    for lead in LEADS {
        let t = cut(&part, lead);
        assert!(cut_free(&t), "{lead:?}: {:?} necks {:?}", tab_notes(&t), necks(&part, &t));
        let low: Vec<_> = t.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.from.z.min(m.to.z) < TAB_TOP - 1e-9).collect();
        assert!(!low.is_empty(), "{lead:?}: the other island is still cut under the tab top");
        assert!(low.iter().all(|m| m.from.x.min(m.to.x) > 35.0), "{lead:?}: the held loop cuts nothing under the tab top");
        // The other island is not held: its tab beside the small island's
        // corner keeps material, at least what its note says.
        assert_eq!(t.notes.iter().filter(|s| s.contains("cut nothing on this loop")).count(), 1, "{lead:?}: {:?}", tab_notes(&t));
        let x = 30.0 + 14.0 - 0.5 * D;
        let note = thin_note(&t, x).unwrap_or_else(|| panic!("{lead:?}: a note on the tab near x = {x}: {:?}", tab_notes(&t)));
        let k = necks(&part, &t).into_iter().find(|k| (k.at.x - 44.0).abs() < 1.0 && k.at.y > 28.0 && k.at.y < 40.0).expect("its tab");
        assert!(k.width > 0.0 && note <= k.width + TOL, "{lead:?}: note {note} mm, neck {k:?}");
    }
}

#[test]
fn a_tab_whose_leads_leave_a_thin_way_out_is_named() {
    // A gap of 18 (16 for the arc): the strip is 6 (4) mm wide, but each
    // lead ends 2 (1) mm short of the other ring's kerf. The tab joins the
    // stock only through those 2 (1) mm. On main: no note (Perpendicular,
    // Tangential at 18) or the strip's 3.231 mm (Arc at 16). Since #8369
    // these levels drop the leads, and the fit still counts them: the tab
    // keeps at least what its note says.
    for (g, lead, room) in [(18.0, LEADS[0], 2.0), (16.0, LEADS[1], 1.0), (18.0, LEADS[2], 2.0)] {
        let part = pair(g);
        let t = cut(&part, lead);
        assert!(!cut_free(&t), "pair({g}) {lead:?}: {:?}", tab_notes(&t));
        assert_eq!(thin_note(&t, 33.0), Some(room), "pair({g}) {lead:?}: {:?}", tab_notes(&t));
        let k = facing(&necks(&part, &t)).expect("the facing tab");
        assert!(k.width >= room - TOL, "pair({g}) {lead:?}: {k:?}");
    }
}

#[test]
fn islands_far_apart_keep_every_tab_with_any_lead() {
    // No false hold: 20 mm apart, the leads end 4 mm or more from the other
    // ring's kerf. Each tab near the parts keeps the tab width. (A patch
    // farther out is where a lead of a level above the tab top cut.)
    let part = pair(20.0);
    for lead in LEADS {
        let t = cut(&part, lead);
        assert!(tab_notes(&t).is_empty(), "{lead:?}: {:?}", tab_notes(&t));
        let (lo, hi) = part.bounds().unwrap();
        let n: Vec<_> = necks(&part, &t)
            .into_iter()
            .filter(|k| k.at.x >= lo.x - D && k.at.x <= hi.x + D && k.at.y >= lo.y - D && k.at.y <= hi.y + D)
            .collect();
        assert_eq!(n.len(), 8, "{lead:?}: {n:?}");
        assert!(n.iter().all(|k| k.width >= W - TOL), "{lead:?}: {n:?}");
    }
}
