//! #8472: a "Do not touch" item beside a ring of the 2D Contour trims the
//! ring at a tabbed level, and the tabs of the ring still stand. The open
//! pieces used to run straight through every tab, with no note.
//!
//! Each case reads the stock that the path leaves beside the wall, with the
//! item and without it, on the same points.
//!
//! Gate map (#8472): covers camcraft_motion::machining2d (contour_avoid, tab_bridge).
//! Provenance: the input of issue #8472, our own test; no vendor material.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::path_picks::PathPicks;
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

pub(super) const TOP: f64 = 36.5;
pub(super) const BOTTOM: f64 = 21.5;
const TAB_TOP: f64 = 27.5;
pub(super) const R: f64 = 3.0;

pub(super) fn region() -> Region {
    let square = [(0.0, 0.0), (60.0, 0.0), (60.0, 60.0), (0.0, 60.0)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(square.to_vec()).unwrap()]).unwrap()
}

pub(super) fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 46.5,
        retract_z: 41.5,
        top_z: TOP,
        bottom_z: BOTTOM,
        stepdown: 4.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 5.0 },
        tolerance: 0.01,
        tab_count: 3,
        tab_width: 4.0,
        tab_height: TAB_TOP - BOTTOM,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links { level: Link::Clearance, transition: None, approach: Approach { tool_flute: 25.0, ..Approach::DEFAULT }, ..Links::PLANAR },
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The item of the issue: one triangle beside the wall at Y60, up to `top`.
pub(super) fn item(corners: [(f64, f64); 3], top: f64) -> AvoidSpec {
    let [a, b, c] = corners;
    let tri = Triangle::new(Point3::new(a.0, a.1, 22.0), Point3::new(b.0, b.1, 22.0), Point3::new(c.0, c.1, top));
    let cutter = Cutter::flat(&ToolGeom { radius: R, nose_radius: 0.0, flute_len: 25.0, shank_radius: R, shank_len: 30.0, holder_radius: 14.0, holder_len: 20.0 });
    AvoidSpec { items: vec![AvoidItem { label: "clamp".into(), tris: vec![tri], edges: vec![] }], cutter, clearance: 1.0 }
}

pub(super) const BESIDE_TOP: [(f64, f64); 3] = [(20.0, 67.0), (40.0, 67.0), (30.0, 74.0)];

/// Points 1 mm outside the wall, each 0.25 mm along the four sides.
fn beside_the_wall() -> Vec<Point2> {
    (0..=240)
        .flat_map(|i| {
            let s = f64::from(i) * 0.25;
            [(s, -1.0), (61.0, s), (s, 61.0), (-1.0, s)]
        })
        .map(|(x, y)| Point2::new(x, y))
        .collect()
}

/// The height of the stock that `t` leaves at each point.
fn left(t: &Toolpath, at: &[Point2]) -> Vec<f64> {
    let mut h = vec![TOP; at.len()];
    let r = R - 0.05;
    for m in &t.moves {
        for (a, b) in m.segments3(0.01) {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let steps = (dx.hypot(dy) / 0.1).ceil().max(1.0) as usize;
            if a.z.min(b.z) >= TOP {
                continue;
            }
            for s in 0..=steps {
                let f = s as f64 / steps as f64;
                let (x, y, z) = (a.x + f * dx, a.y + f * dy, a.z + f * (b.z - a.z));
                for (q, h) in at.iter().zip(h.iter_mut()) {
                    if (q.x - x).hypot(q.y - y) <= r {
                        *h = h.min(z);
                    }
                }
            }
        }
    }
    h
}

/// Each point where the plain contour leaves a tab, and the contour beside
/// `spec` leaves less. The count of the tab points comes first.
fn lost(p: &ContourParams, spec: &AvoidSpec, what: &str) -> (usize, Vec<String>) {
    let at = beside_the_wall();
    let plain = left(&contour(&region(), p).unwrap_or_else(|e| panic!("{what}: {e:?}")), &at);
    let t = contour_avoid(&region(), p, spec).unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert!(t.notes.iter().any(|n| n.contains("trimmed blocked contour")), "{what}: the item trims the ring: {:?}", t.notes);
    let beside = left(&t, &at);
    assert!(beside.iter().any(|&h| h <= BOTTOM + 1e-6), "{what}: the last level is cut");
    let tabs = plain.iter().filter(|&&h| h > TAB_TOP - 1e-6).count();
    let gone = at.iter().zip(plain.iter().zip(&beside)).filter(|(_, (h, b))| **h > TAB_TOP - 1e-6 && **b < TAB_TOP - 1e-6);
    (tabs, gone.map(|(q, (_, b))| format!("{what}: the tab at ({:.2}, {:.2}) is cut down to Z{b:.3}", q.x, q.y)).collect())
}

#[test]
fn the_tabs_of_a_ring_that_an_item_trims_still_stand() {
    for top in [34.0, 40.0] {
        let (tabs, gone) = lost(&params(), &item(BESIDE_TOP, top), &format!("item to Z{top}"));
        assert!(tabs >= 3 * 12, "3 tabs of 4 mm are read each 0.25 mm: {tabs}");
        assert!(gone.is_empty(), "{} points\n{}", gone.len(), gone.join("\n"));
    }
}

#[test]
fn no_link_lead_or_item_place_cuts_a_tab_beside_an_item() {
    let mut bad = Vec::new();
    // Beside the wall, over a tab window, and over a corner.
    let places = [BESIDE_TOP, [(67.0, 25.0), (67.0, 35.0), (74.0, 30.0)], [(56.0, 67.0), (67.0, 67.0), (67.0, 56.0)]];
    let leads = [Lead::None, Lead::Linear { length: 5.0 }, Lead::Arc { radius: 6.0 }, Lead::Tangential { radius: 6.0 }, Lead::Perpendicular { length: 10.0 }];
    for (k, place) in places.into_iter().enumerate() {
        for lead in leads {
            for level in [Link::Auto, Link::KeepDown, Link::Retract, Link::Clearance] {
                for (climb, tab_count) in [(true, 3), (false, 3), (true, 4), (false, 1)] {
                    let mut p = ContourParams { lead, climb, tab_count, ..params() };
                    p.links.level = level;
                    let what = format!("place {k} {lead:?} {level:?} climb={climb} tabs={tab_count}");
                    bad.extend(lost(&p, &item(place, 34.0), &what).1.into_iter().next());
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} inputs\n{}", bad.len(), bad.join("\n"));
}
