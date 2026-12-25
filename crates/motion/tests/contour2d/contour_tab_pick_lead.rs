//! A picked start that the first tab grows over (#2734): the tabbed levels
//! start after that tab (#2561, the `tabs:` note), so the picked start's
//! lead law (refuse a pick no lead-in fits at) does not hold there - the
//! first cut takes the after-tab lead law, like every later cut. Before,
//! the program was refused in the name of the moved point, which the user
//! never picked. A first cut that does start at the pick keeps the law.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour,
//! contour_start, tab_bridge), camcraft_motion::verify.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{contour, ContourParams, Lead, Side};
use camcraft_motion::path_picks::{PathPick, PathPicks};
use camcraft_motion::verify::{verify, Mode, ToolGeom, VerifyContext, Warning};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

/// The 50 x 50 part of #2561 and a 2 mm bar beside one wall: the cutter
/// passes between them (10.5 mm > D = 10), but no lead-in fits there, not
/// even halved four times (0.5 mm of room off the wall's cutter ring).
fn part_with_bar(bar: Loop) -> Region {
    Region::new(vec![rect(0.0, 0.0, 50.0, 50.0), bar]).unwrap()
}

/// D = 10, every level under the tab top (-0.5), a 20 mm perpendicular lead.
fn params(tab_count: u32, pick: Point2) -> ContourParams {
    ContourParams {
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Perpendicular { length: 20.0 },
        tolerance: 0.01,
        tab_count,
        tab_width: 4.0,
        tab_height: 3.5,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: PathPicks { start: vec![PathPick::xy(pick)], exit: Vec::new(), tabs: Vec::new() },
        stock_footprint: None,
        stock_solid: None,
    }
}

#[test]
fn a_start_a_tab_moved_is_not_refused_in_the_name_of_the_moved_point() {
    // #2561's case: 15 tabs, the pick (4.5, -5) near the corner (0, 0).
    // The first tab grows back over it; the levels start at (-5, 3.076)
    // on the left wall, where the bar leaves no room for a lead-in.
    let region = part_with_bar(rect(-12.5, -3.0, -10.5, 9.0));
    let p = params(15, Point2::new(4.5, -5.0));
    let t = match contour(&region, &p) {
        Ok(t) => t,
        Err(e) => panic!("the after-tab start keeps the after-tab lead law, not the pick's: {e}"),
    };
    let moved = t.notes.iter().find(|s| s.starts_with("tabs:") && s.contains("start point (4.500, -5.000)"));
    assert!(moved.is_some_and(|s| s.contains("start at (-5.000, 3.076)")), "the tabs: note names the move: {:?}", t.notes);
    // The after-tab lead law: the lead-in is dropped where it does not fit,
    // named at the point where the cut starts.
    let lead = t.notes.iter().find(|s| s.starts_with("lead: no perpendicular lead-in fits"));
    assert!(lead.is_some_and(|s| s.contains("at (-5.000, 3.076)")), "{:?}", t.notes);
    let tool = ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 5.0, shank_len: 10.0, holder_radius: 15.0, holder_len: 30.0 };
    let cx = VerifyContext { region: &region, tool: &tool, mode: Mode::Boundary, stock_top_z: p.top_z, clearance_z: p.clearance_z, gouge_tol: 0.01, z_tol: 0.05, ..VerifyContext::default() };
    let bad: Vec<Warning> = verify(&t, &cx).into_iter().filter(|w| matches!(w, Warning::Gouge { .. })).collect();
    assert!(bad.is_empty(), "no gouge on the part or the bar: {bad:?}");
}

#[test]
fn a_tabbed_first_cut_at_the_pick_keeps_the_picked_start_lead_law() {
    // Control: 3 tabs leave the pick (25, -5) on a straight run, so every
    // tabbed level starts there; the bar below it leaves no lead-in room,
    // and the pick is refused by its own coordinates.
    let region = part_with_bar(rect(19.0, -12.5, 31.0, -10.5));
    let why = match contour(&region, &params(3, Point2::new(25.0, -5.0))) {
        Ok(t) => panic!("a pick no lead-in fits at is refused: {:?}", t.notes),
        Err(e) => e.to_string(),
    };
    assert!(why.contains("start point (25.000, -5.000)") && why.contains("no lead-in fits"), "{why}");
}
