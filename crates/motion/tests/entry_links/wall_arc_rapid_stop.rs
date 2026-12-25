//! #8279: the 2D Contour arc entry beside a wall ends its rapid at the
//! plunge height over the stock, as each other entry does. Before, the
//! rapid ended exactly on the stock top, with the tool over the stock,
//! unless the operation carried stock over its Top.
//!
//! Provenance: our own fixtures; the feed plane over the work before a
//! descent is general machining practice (the R plane of the public
//! RS-274 / ISO 6983 canned cycles).
//!
//! Gate map: covers camcraft_motion::machining2d (contour arc entry).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};
use camcraft_motion::path_picks::{PathPick, PathPicks};

/// The default plunge height (mm).
const PLUNGE_HEIGHT: f64 = 2.0;
const D: f64 = 6.0;
const PLUNGE_FEED: f64 = 300.0;

fn rect(x: f64, y: f64) -> Region {
    let l = Loop::new(vec![
        Point2::new(x, -y),
        Point2::new(x, y),
        Point2::new(-x, y),
        Point2::new(-x, -y),
    ]);
    Region::new(vec![l.expect("loop")]).expect("region")
}

/// The plate of the issue: 100 x 60 in a 110 x 70 blank, D6, stepdown 5,
/// a linear lead of 8 mm, the cut from `top` to 10 mm under it.
fn params(entry: Entry3D, top: f64) -> ContourParams {
    ContourParams {
        tool_diameter: D,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        retract_z: 15.0,
        top_z: top,
        bottom_z: top - 10.0,
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: PLUNGE_FEED,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 8.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        // The start in the middle of the front edge: the entry stands over
        // the blank, not beside its corner.
        picks: PathPicks { start: vec![PathPick::xy(Point2::new(0.0, -33.0))], ..Default::default() },
        stock_footprint: None,
        stock_solid: None,
    }
}

fn path(p: &ContourParams) -> Toolpath {
    let t = contour(&rect(50.0, 30.0), p).expect("contour");
    assert!(t.is_chained() && t.all_finite());
    t
}

/// The lowest Z a rapid reaches while the tool disc is over the blank.
fn lowest_rapid_over_blank(t: &Toolpath) -> f64 {
    let over = |x: f64, y: f64| {
        let (dx, dy) = ((x.abs() - 55.0).max(0.0), (y.abs() - 35.0).max(0.0));
        dx.hypot(dy) < D * 0.5
    };
    let low = t
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && over(m.to.x, m.to.y))
        .map(|m| m.to.z)
        .fold(f64::INFINITY, f64::min);
    assert!(low.is_finite(), "the entry stands over the blank");
    low
}

/// The vertical-plane arcs as (start Z, end Z, feed).
fn arcs(t: &Toolpath) -> Vec<(f64, f64, Option<f64>)> {
    t.moves
        .iter()
        .filter(|m| m.arc.is_some_and(|a| !a.plane.is_xy()))
        .map(|m| (m.from.z, m.to.z, m.feed))
        .collect()
}

#[test]
fn the_arc_entry_rapid_stops_at_the_plunge_height_over_the_stock() {
    // Top Z on the stock top, and 2 mm lower as after a Face: the face
    // took the stock down, so nothing is carried over the Top.
    for top in [0.0, -2.0] {
        let t = path(&params(Entry3D::Arc, top));
        assert_eq!(lowest_rapid_over_blank(&t), top + PLUNGE_HEIGHT, "Top Z {top}");
        // The arcs are the arcs of before, at the cutting feed.
        assert_eq!(
            arcs(&t),
            [(top, top - 5.0, Some(1200.0)), (top - 5.0, top - 10.0, Some(1200.0))],
            "Top Z {top}"
        );
        // Each arc is reached by a vertical move at the plunge feed.
        for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| m.arc.is_some_and(|a| !a.plane.is_xy())) {
            let d = &t.moves[i - 1];
            assert_eq!((d.kind, d.feed), (MoveKind::Plunge, Some(PLUNGE_FEED)), "before {m:?}");
            assert_eq!((d.from.x, d.from.y, d.from.z), (m.from.x, m.from.y, top + PLUNGE_HEIGHT));
        }
        // The Plunge entry keeps the same distance.
        let plunge = path(&params(Entry3D::Plunge, top));
        assert_eq!(lowest_rapid_over_blank(&plunge), top + PLUNGE_HEIGHT, "Plunge, Top Z {top}");
    }
}

#[test]
fn the_stop_follows_the_plunge_height_and_stays_under_the_retract_plane() {
    let mut p = params(Entry3D::Arc, 0.0);
    p.links.approach.plunge_height = 4.0;
    assert_eq!(lowest_rapid_over_blank(&path(&p)), 4.0);
    // A plunge height over the retract plane feeds from that plane.
    p.links.approach.plunge_height = 40.0;
    assert_eq!(lowest_rapid_over_blank(&path(&p)), 15.0);
    // Zero is the user's own choice: the rapid goes to the Top.
    p.links.approach.plunge_height = 0.0;
    assert_eq!(lowest_rapid_over_blank(&path(&p)), 0.0);
}
