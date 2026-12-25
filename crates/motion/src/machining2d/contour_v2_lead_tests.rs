//! #8182: the leads of the V2 2D Contour, each proved by the finish stage:
//! the Perpendicular lead (a line square to the wall), the Tangential lead
//! (a half circle), the Arc lead, the Linear lead (a line along the wall)
//! and no lead. A lead that starts in the leave, or leaves cleared
//! material, is refused by name. Provenance: our own design record
//! `docs/decisions/8182-v2-contour-leads.md`; lead shapes as in machine-tool
//! handbooks (Smid, CNC Programming Handbook, 2003, ch. 26 and 28).

use super::tests::{R_TOOL, R_WALL, cut_points, inside, params, refusal, roughing, square_roughing, square_walls, walls};
use super::*;

/// The plunge of the first lap, and the end of the first move after it.
fn entry(path: &Toolpath) -> (Point3, Point3) {
    let k = path.moves.iter().position(|m| m.kind == MoveKind::Plunge).expect("a plunge");
    (path.moves[k].to, path.moves[k + 1].to)
}

fn xy(p: Point3) -> f64 {
    p.x.hypot(p.y)
}

#[test]
fn the_perpendicular_tangential_and_arc_leads_plan_on_a_roughed_round_wall_without_a_gouge() {
    let lap = R_WALL - R_TOOL;
    for (lead, plunge_at) in [
        (Lead::Perpendicular { length: 3.0 }, lap - 3.0),
        (Lead::Tangential { radius: 3.0 }, lap - 6.0),
        (Lead::Arc { radius: 3.0 }, f64::NAN),
    ] {
        let cp = ContourParams { lead, ..params() };
        let path = contour_v2(&cp, inside(&walls(), &[roughing(0.2, -5.0)])).unwrap_or_else(|e| panic!("{lead:?}: {e}"));
        let far = cut_points(&path, -5.0).iter().map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
        assert!(far <= lap + 0.005, "{lead:?}: no gouge, the tool centre reaches {far}");
        let (plunge, next) = entry(&path);
        if plunge_at.is_finite() {
            assert!((xy(plunge) - plunge_at).abs() < 0.01, "{lead:?}: the lead starts at {}", xy(plunge));
        }
        if let Lead::Perpendicular { length } = lead {
            assert!(((next.x - plunge.x).hypot(next.y - plunge.y) - length).abs() < 1e-6, "{lead:?}: one line of the length");
            assert!((xy(next) - lap).abs() < 0.01, "{lead:?}: the line ends on the lap");
        }
    }
}

#[test]
fn a_lead_that_starts_in_the_leave_or_leaves_cleared_material_is_refused_by_name() {
    let none = ContourParams { lead: Lead::None, ..params() };
    let text = refusal(&none, &[roughing(0.2, -5.0)]);
    assert!(text.contains("cannot enter by no lead") && text.contains("DEBUGGING V2 PATHS"), "{text}");
    // A straight lead of length 0 is no lead.
    let zero = ContourParams { lead: Lead::Perpendicular { length: 0.0 }, ..params() };
    assert!(refusal(&zero, &[roughing(0.2, -5.0)]).contains("cannot enter by no lead"));
    // Along a round wall the line leaves the lap area.
    let along = ContourParams { lead: Lead::Linear { length: 3.0 }, ..params() };
    assert!(refusal(&along, &[roughing(0.2, -5.0)]).contains("no straight lead of the length asked"));
    // Along a straight wall it stays on the lap line, in the leave.
    let path = contour_v2(&along, inside(&square_walls(), &[square_roughing(0.2, -5.0)]));
    let text = path.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(text.contains("cannot enter by the Linear lead"), "{text}");
}

#[test]
fn no_lead_and_the_linear_lead_plan_where_the_clearing_left_no_leave() {
    let lap = R_WALL - R_TOOL;
    // No lead: the plunge is on the lap, which the clearing already cut.
    let none = ContourParams { lead: Lead::None, ..params() };
    let path = contour_v2(&none, inside(&walls(), &[roughing(0.0, -5.0)])).expect("no lead on a wall cut to size");
    let (plunge, _) = entry(&path);
    assert!((xy(plunge) - lap).abs() < 0.01, "the plunge is on the lap: {}", xy(plunge));
    let far = cut_points(&path, -5.0).iter().map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
    assert!(far <= lap + 0.005, "no gouge: {far}");
    // The Linear lead on a square wall: one line of its length along the edge.
    let along = ContourParams { lead: Lead::Linear { length: 3.0 }, ..params() };
    let path = contour_v2(&along, inside(&square_walls(), &[square_roughing(0.0, -5.0)])).expect("a line along a wall cut to size");
    let (plunge, next) = entry(&path);
    assert!(((next.x - plunge.x).hypot(next.y - plunge.y) - 3.0).abs() < 1e-6, "one line of the length: {plunge:?} {next:?}");
    assert!((plunge.x.abs().max(plunge.y.abs()) - lap).abs() < 0.01 && (next.x.abs().max(next.y.abs()) - lap).abs() < 0.01, "along the lap: {plunge:?} {next:?}");
    let far = cut_points(&path, -5.0).iter().map(|p| p.x.abs().max(p.y.abs())).fold(0.0_f64, f64::max);
    assert!(far <= lap + 0.005, "no gouge: {far}");
}

/// The length of the feed moves at `z`, arcs by their chord.
fn cut_length(path: &Toolpath, z: f64) -> f64 {
    let mut at = path.moves.first().map_or(Point3::new(0.0, 0.0, 0.0), |m| m.to);
    let mut len = 0.0;
    for m in &path.moves {
        if m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9 && (at.z - z).abs() < 1e-9 {
            len += (m.to.x - at.x).hypot(m.to.y - at.y);
        }
        at = m.to;
    }
    len
}

#[test]
fn an_overlap_runs_the_lap_on_past_its_start_and_is_refused_under_compensation() {
    use crate::approach::{Approach, Compensation};
    use crate::links::Links;
    let with = |overlap: f64, compensation: Compensation| ContourParams {
        lead: Lead::Perpendicular { length: 3.0 },
        links: Links { approach: Approach { overlap, compensation, ..Approach::DEFAULT }, ..Links::PLANAR },
        ..params()
    };
    let passes = [square_roughing(0.2, -5.0)];
    let plain = contour_v2(&with(0.0, Compensation::Computer), inside(&square_walls(), &passes)).expect("no overlap");
    let over = contour_v2(&with(2.0, Compensation::Computer), inside(&square_walls(), &passes)).expect("an overlap of 2");
    let more = cut_length(&over, -5.0) - cut_length(&plain, -5.0);
    assert!((more - 2.0).abs() < 0.01, "the lap runs on by the overlap: {more}");
    let why = refusal(&with(2.0, Compensation::Control), &passes);
    assert!(why.contains("control compensation does not ride an overlap"), "the door of the old planner: {why}");
}

#[test]
fn the_leads_run_at_the_lead_feed_and_the_lap_at_the_cut_feed() {
    use crate::approach::Approach;
    use crate::links::Links;
    for lead in [Lead::Perpendicular { length: 3.0 }, Lead::Arc { radius: 3.0 }] {
        let cp = ContourParams { lead, links: Links { approach: Approach { lead_feed_pct: 50.0, ..Approach::DEFAULT }, ..Links::PLANAR }, ..params() };
        let path = contour_v2(&cp, inside(&walls(), &[roughing(0.2, -5.0)])).unwrap_or_else(|e| panic!("{lead:?}: {e}"));
        let k = path.moves.iter().position(|m| m.kind == MoveKind::Plunge).expect("a plunge");
        let feeds: Vec<f64> = path.moves[k + 1..].iter().filter(|m| m.kind == MoveKind::Feed).filter_map(|m| m.feed).collect();
        let half = 0.5 * cp.feed;
        assert_eq!(feeds.first().copied(), Some(half), "{lead:?}: the lead in at the lead feed");
        assert_eq!(feeds.last().copied(), Some(half), "{lead:?}: the lead out at the lead feed");
        assert!(feeds.contains(&cp.feed), "{lead:?}: the lap at the cut feed");
    }
}
