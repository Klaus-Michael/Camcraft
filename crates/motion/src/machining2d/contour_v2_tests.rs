//! #7774 laws of the V2 2D Contour: the walls are cut only where earlier
//! passes show them cleared, and each option that V2 does not honour is
//! refused by name. Provenance: our own tests over plane geometry of a
//! round pocket.

use super::*;
use crate::approach::Approach;
use crate::geo2d::Loop;
use crate::links::{Link, Links};

pub(super) const R_WALL: f64 = 20.0;
pub(super) const R_TOOL: f64 = 3.0;
const N: usize = 360;

fn circle(r: f64) -> Vec<Point2> {
    (0..N)
        .map(|k| {
            let a = std::f64::consts::TAU * (k as f64) / (N as f64);
            Point2::new(r * a.cos(), r * a.sin())
        })
        .collect()
}

/// The job of an inside contour: the walls and the passes, no stock.
pub(super) fn inside<'a>(walls: &'a Region, passes: &'a [WallPass]) -> ContourJob<'a> {
    ContourJob { walls, stock: None, passes }
}

pub(super) fn walls() -> Region {
    Region::new(vec![Loop::new(circle(R_WALL)).expect("loop")]).expect("region")
}

/// One ring of feeds at `z` through the first `upto` points of the circle.
fn ring(r: f64, z: f64, upto: usize) -> Vec<Move> {
    let mut pts = circle(r);
    pts.push(pts[0]);
    pts.truncate(upto);
    let at = |p: &Point2| Point3::new(p.x, p.y, z);
    let mut b = PathBuilder::new(at(&pts[0]));
    for p in &pts[1..] {
        b.push(MoveKind::Feed, at(p), Some(500.0));
    }
    b.finish().moves
}

/// A roughing that leaves `leave` on the wall at `z`: rings at most one
/// tool diameter apart, the innermost over the centre.
pub(super) fn roughing(leave: f64, z: f64) -> WallPass {
    let outer = R_WALL - R_TOOL - leave;
    let moves = [2.5, 7.0, 12.0, outer].iter().flat_map(|&r| ring(r, z, N + 1)).collect();
    WallPass { moves, leave }
}

pub(super) fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R_TOOL,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -5.0,
        stepdown: 5.0,
        stock_solid: None,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Arc { radius: 3.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
    }
}

pub(super) fn refusal(cp: &ContourParams, passes: &[WallPass]) -> String {
    match contour_v2(cp, inside(&walls(), passes)) {
        Ok(p) => panic!("must be refused, got {} moves", p.moves.len()),
        Err(e) => e.to_string(),
    }
}

/// The cut points of a path at `z`, arcs sampled.
pub(super) fn cut_points(path: &Toolpath, z: f64) -> Vec<Point2> {
    path.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9 && (m.from.z - z).abs() < 1e-9)
        .flat_map(|m| flattened(m).expect("xy"))
        .collect()
}

#[test]
fn a_roughed_round_wall_gets_a_lap_to_the_wall_on_each_level() {
    let cp = ContourParams { stepdown: 2.5, ..params() };
    let path = contour_v2(&cp, inside(&walls(), &[roughing(0.2, -5.0)])).expect("roughed");
    for z in [-2.5, -5.0] {
        let pts = cut_points(&path, z);
        let far = pts.iter().map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
        assert!(far <= R_WALL - R_TOOL + 0.005, "no gouge: the tool centre reaches {far}");
        // No rest: the lap comes to the wall in each direction.
        for k in 0..72 {
            let a = std::f64::consts::TAU * f64::from(k) / 72.0;
            let wall = Point2::new(R_WALL * a.cos(), R_WALL * a.sin());
            let near = pts.iter().map(|p| (p.x - wall.x).hypot(p.y - wall.y)).fold(f64::INFINITY, f64::min);
            assert!(near <= R_TOOL + 0.01, "rest at {k}: {near}");
        }
    }
    // Rapids move across only at or above the retract plane.
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Rapid) {
        let across = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
        assert!(!across || (m.from.z >= cp.retract_z && m.to.z >= cp.retract_z), "{m:?}");
    }
}

pub(super) fn square_walls() -> Region {
    let h = 20.0;
    Region::new(vec![Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]).expect("loop")]).expect("region")
}

/// A square loop of half-width `h` at `z`, closed, counter-clockwise.
fn square_ring(h: f64, z: f64) -> Vec<Move> {
    let pts = [
        Point2::new(-h, -h),
        Point2::new(h, -h),
        Point2::new(h, h),
        Point2::new(-h, h),
        Point2::new(-h, -h),
    ];
    let at = |q: &Point2| Point3::new(q.x, q.y, z);
    let mut b = PathBuilder::new(at(&pts[0]));
    for q in &pts[1..] {
        b.push(MoveKind::Feed, at(q), Some(500.0));
    }
    b.finish().moves
}

/// A square roughing that leaves `leave` on the walls at `z`.
pub(super) fn square_roughing(leave: f64, z: f64) -> WallPass {
    let outer = 20.0 - R_TOOL - leave;
    WallPass { moves: [2.5, 7.0, 12.0, outer].iter().flat_map(|&h| square_ring(h, z)).collect(), leave }
}

#[test]
fn a_roughed_square_wall_gets_line_moves_and_reaches_its_walls() {
    // #7776: a square wall plans. Its lap is line moves (G1) on the straight
    // walls and it comes to each wall. The sharp corners keep the physical
    // rest of a round tool at a corner (`docs/decisions/7776-straight-walls.md`).
    let cp = ContourParams { stepdown: 2.5, ..params() };
    let path = contour_v2(&cp, inside(&square_walls(), &[square_roughing(0.2, -5.0)])).expect("roughed");
    let lines = |z: f64| {
        path.moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.to.z - z).abs() < 1e-9 && (m.from.z - z).abs() < 1e-9)
            .count()
    };
    // The cut points at `z`, the line moves sampled along their chords.
    let dense = |z: f64| {
        let mut pts = cut_points(&path, z);
        for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.to.z - z).abs() < 1e-9) {
            let n = ((m.to.x - m.from.x).hypot(m.to.y - m.from.y) / 0.5).ceil().max(1.0) as usize;
            for k in 0..=n {
                let t = k as f64 / n as f64;
                pts.push(Point2::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t));
            }
        }
        pts
    };
    for z in [-2.5, -5.0] {
        let pts = dense(z);
        // No gouge: no tool centre past the wall band.
        let far = pts.iter().map(|q| q.x.abs().max(q.y.abs())).fold(0.0_f64, f64::max);
        assert!(far <= 20.0 - R_TOOL + 0.005, "no gouge: the tool centre reaches {far}");
        // The straight walls are line moves.
        assert!(lines(z) >= 4, "G1 moves on the straight walls at {z}");
        // No rest at the wall midpoints: the lap comes to each wall. The sharp
        // corners keep their physical rest and are not checked.
        for wall in [Point2::new(0.0, -20.0), Point2::new(20.0, 0.0), Point2::new(0.0, 20.0), Point2::new(-20.0, 0.0)] {
            let near = pts.iter().map(|q| (q.x - wall.x).hypot(q.y - wall.y)).fold(f64::INFINITY, f64::min);
            assert!(near <= R_TOOL + 0.01, "rest at {wall:?}: {near}");
        }
    }
}

#[test]
fn a_wall_that_no_earlier_pass_cleared_is_refused() {
    let cp = params();
    assert!(refusal(&cp, &[]).contains(V2_NOT_ROUGHED));
    // A roughing above the level proves nothing at the level.
    assert!(refusal(&cp, &[roughing(0.2, -2.0)]).contains(V2_NOT_ROUGHED));
    // Stated leave 0.2, but the outer ring stands 2 mm short of it.
    let short = WallPass { leave: 0.2, ..roughing(2.2, -5.0) };
    assert!(refusal(&cp, &[short]).contains(V2_NOT_ROUGHED));
    // Only half of the wall band was roughed.
    let mut half = roughing(0.2, -5.0);
    half.moves = [2.5, 7.0, 12.0].iter().flat_map(|&r| ring(r, -5.0, N + 1)).collect();
    half.moves.extend(ring(R_WALL - R_TOOL - 0.2, -5.0, N / 2));
    assert!(refusal(&cp, &[half]).contains(V2_NOT_ROUGHED));
}

#[test]
fn each_option_that_v2_does_not_honour_is_refused_by_name() {
    let base = params();
    let links = |l: Links| ContourParams { links: l, ..base.clone() };
    let approach = |a: Approach| links(Links { approach: a, ..Links::PLANAR });
    let cases = [
        (ContourParams { side: Side::Outside, ..approach(Approach { compensation: crate::approach::Compensation::Control, ..Approach::DEFAULT }) }, "compensation on an outside contour"),
        (ContourParams { side: Side::Outside, ..approach(Approach { compensation: crate::approach::Compensation::Wear, ..Approach::DEFAULT }) }, "compensation on an outside contour"),
        (ContourParams { climb: false, ..approach(Approach { compensation: crate::approach::Compensation::Control, ..Approach::DEFAULT }) }, "compensation with conventional"),
        (ContourParams { climb: false, ..approach(Approach { compensation: crate::approach::Compensation::Wear, ..Approach::DEFAULT }) }, "compensation with conventional"),
        (ContourParams { stock_to_leave: 0.1, ..base.clone() }, "stock to leave"),
        (ContourParams { tab_count: 2, ..base.clone() }, "tabs"),
        (ContourParams { entry: Entry3D::Arc, ..base.clone() }, "an arc entry yet: no kernel stage proves an arc ramp"),
        (
            ContourParams {
                picks: crate::path_picks::PathPicks {
                    start: vec![crate::path_picks::PathPick::xy(Point2::new(0.0, 0.0))],
                    ..Default::default()
                },
                ..base.clone()
            },
            "picked start point",
        ),
        (
            ContourParams {
                picks: crate::path_picks::PathPicks {
                    exit: vec![crate::path_picks::PathPick::xy(Point2::new(0.0, 0.0))],
                    ..Default::default()
                },
                ..base.clone()
            },
            "picked exit point",
        ),
        // #8182: the leads that start on the wall, where the leave is; a
        // line along a round wall leaves it.
        (ContourParams { lead: Lead::None, ..base.clone() }, "cannot enter by no lead"),
        (ContourParams { lead: Lead::Linear { length: 3.0 }, ..base.clone() }, "no straight lead of the length asked"),
        (links(Links { transition: Some(Entry3D::Arc), ..Links::PLANAR }), "an arc level transition yet: no kernel stage proves"),
        (approach(Approach { compensation: crate::approach::Compensation::Control, ..Approach::DEFAULT }), "needs a straight lead-in"),
        (approach(Approach { lead_out: Some(Lead::Linear { length: 2.0 }), ..Approach::DEFAULT }), "approach setting lead-out shape"),
        (approach(Approach { ext_in: 1.0, ..Approach::DEFAULT }), "approach setting extension in"),
        (approach(Approach { ext_out: 1.0, ..Approach::DEFAULT }), "approach setting extension out"),
        (approach(Approach { ramp_angle: Approach::DEFAULT.ramp_angle + 1.0, ..Approach::DEFAULT }), "approach setting ramp"),
        (approach(Approach { helix_cw: !Approach::DEFAULT.helix_cw, ..Approach::DEFAULT }), "approach setting helix"),
        (approach(Approach { level_exit_arc: true, ..Approach::DEFAULT }), "approach setting level lead-out arc"),
    ];
    for (cp, name) in cases {
        let text = refusal(&cp, &[roughing(0.2, -5.0)]);
        assert!(text.contains(name) && !text.contains(V2_NOT_ROUGHED), "{name}: {text}");
    }
}

/// `params()` under the compensation `c`, with the Perpendicular lead of `length`.
fn compensated(c: crate::approach::Compensation, length: f64) -> ContourParams {
    let approach = Approach { compensation: c, ..Approach::DEFAULT };
    ContourParams { lead: Lead::Perpendicular { length }, links: Links { approach, ..Links::PLANAR }, ..params() }
}

/// #7779: under In control the lap has straight leads square to it from
/// the cleared side, and one span programs the part contour (the wall)
/// between them; under Wear the span programs the centre moves.
#[test]
fn under_control_and_wear_a_roughed_round_wall_gets_one_span_with_straight_leads() {
    use crate::approach::Compensation;
    use crate::cl::CompSide;
    for c in [Compensation::Control, Compensation::Wear] {
        let path = contour_v2(&compensated(c, 4.0), inside(&walls(), &[roughing(0.2, -5.0)])).expect("compensated");
        assert_eq!(path.comps.len(), 1, "{c:?}: one span for the one level");
        let s = &path.comps[0];
        assert_eq!((s.side, s.radius, s.wear), (CompSide::Left, R_TOOL, c == Compensation::Wear), "{c:?}");
        for m in [path.moves[s.first], path.moves[s.last]] {
            let len = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            assert!(m.arc.is_none() && (len - 4.0).abs() < 1e-6, "{c:?}: a straight lead of 4 mm: {m:?}");
        }
        // Each centre point of the span stays inside the cleared ring.
        let far = path.moves[s.first..=s.last].iter().map(|m| m.to.x.hypot(m.to.y)).fold(0.0_f64, f64::max);
        assert!(far <= R_WALL - R_TOOL + 0.005, "{c:?}: no gouge: {far}");
        let on_wall = &s.programmed[..s.programmed.len() - 1];
        if c == Compensation::Wear {
            assert_eq!(s.programmed, path.moves[s.first..=s.last].to_vec(), "wear programs the centre moves");
        } else {
            for m in on_wall {
                assert!((m.to.x.hypot(m.to.y) - R_WALL).abs() <= 0.02, "control programs the wall: {m:?}");
            }
        }
    }
}

/// #7779: each compensated lap that the finish stage or the door cannot
/// prove is refused by name: a lead too long for the cleared room, a lead
/// shorter than the tool radius, an Arc lead.
#[test]
fn a_compensated_lap_without_a_proved_straight_lead_is_refused_by_name() {
    use crate::approach::Compensation;
    let rough = [roughing(0.2, -5.0)];
    let cases = [
        (compensated(Compensation::Control, 40.0), "no straight lead of the length asked"),
        (compensated(Compensation::Wear, 2.0), "at least the tool radius"),
        (ContourParams { lead: Lead::Arc { radius: 3.0 }, ..compensated(Compensation::Control, 4.0) }, "needs a straight lead-in"),
    ];
    for (cp, name) in cases {
        let text = refusal(&cp, &rough);
        assert!(text.contains(name), "{name}: {text}");
    }
}

/// `params()` with two levels and the level link `level`.
pub(super) fn two_levels(level: Link, max_stay_down: f64) -> ContourParams {
    ContourParams { stepdown: 2.5, links: Links { level, max_stay_down, ..Links::PLANAR }, ..params() }
}

/// The moves between the last cut of the first level and the first cut of
/// the second.
pub(super) fn between_levels(path: &Toolpath) -> Vec<Move> {
    let cuts = |m: &&Move| m.kind == MoveKind::Feed && m.from.z == m.to.z;
    let last_up = path.moves.iter().rposition(|m| cuts(&m) && (m.to.z + 2.5).abs() < 1e-9).expect("a cut at Z-2.5");
    let next = path.moves.iter().position(|m| cuts(&m) && (m.to.z + 5.0).abs() < 1e-9).expect("a cut at Z-5");
    path.moves[last_up + 1..next].to_vec()
}

/// #7781: the retract-plane level link crosses at the retract plane, the
/// keep-down level link stays at depth on a proved line and plunges in
/// cleared material, and one too long for the stay-down limit lifts to the
/// retract plane with a named note.
#[test]
fn each_level_link_is_proved_or_lifts_by_name() {
    let rough = [roughing(0.2, -5.0)];
    let retract = contour_v2(&two_levels(Link::Retract, 0.0), inside(&walls(), &rough)).expect("retract");
    let hop = between_levels(&retract);
    assert!(hop.iter().all(|m| m.kind != MoveKind::Feed && m.to.z <= 2.0 + 1e-9), "{hop:?}");
    assert!(hop.iter().any(|m| m.kind == MoveKind::Rapid && (m.to.z - 2.0).abs() < 1e-9), "{hop:?}");

    let down = contour_v2(&two_levels(Link::KeepDown, 0.0), inside(&walls(), &rough)).expect("keep down");
    // Only the first descent and the last lift are rapids: no lift between.
    assert_eq!(down.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count(), 2, "no lift between the levels");
    let dive = down.moves.iter().position(|m| m.kind == MoveKind::Plunge && (m.from.z + 2.5).abs() < 1e-9).expect("a plunge from Z-2.5");
    let (line, plunge) = (down.moves[dive - 1], down.moves[dive]);
    assert!(line.kind == MoveKind::Feed && line.arc.is_none() && (line.to.z + 2.5).abs() < 1e-9 && line.to == plunge.from, "a line at depth: {line:?}");
    assert!((plunge.to.z + 5.0).abs() < 1e-9, "down to the next level: {plunge:?}");
    for q in [line.from, line.to] {
        assert!(q.x.hypot(q.y) <= R_WALL - R_TOOL + 0.005, "in cleared material: {line:?}");
    }
    assert!(down.notes.iter().all(|n| !n.contains("lifts")), "{:?}", down.notes);

    let short = contour_v2(&two_levels(Link::KeepDown, 1e-3), inside(&walls(), &rough)).expect("short");
    assert!(between_levels(&short).iter().any(|m| m.kind == MoveKind::Rapid && (m.to.z - 2.0).abs() < 1e-9));
    assert!(short.notes.iter().any(|n| n.contains("lifts to the retract plane") && n.contains(crate::links::TOO_LONG)), "{:?}", short.notes);

    // The Plunge transition is the V2 entry of each level.
    let plunge = ContourParams { links: Links { transition: Some(Entry3D::Plunge), ..Links::PLANAR }, stepdown: 2.5, ..params() };
    assert!(contour_v2(&plunge, inside(&walls(), &rough)).is_ok());
}

/// #7781: a keep-down link between the laps of two pockets that no cut
/// joins crosses the wall between them: it lifts to the retract plane by
/// name, never cuts across.
#[test]
fn a_keep_down_link_across_uncut_material_lifts_by_name() {
    let shift = |m: &Move, dx: f64| Move { from: Point3::new(m.from.x + dx, m.from.y, m.from.z), to: Point3::new(m.to.x + dx, m.to.y, m.to.z), ..*m };
    let two = Region::new(
        [-30.0, 30.0]
            .iter()
            .map(|&dx| Loop::new(circle(R_WALL).into_iter().map(|p| Point2::new(p.x + dx, p.y)).collect()).expect("loop"))
            .collect(),
    )
    .expect("two walls");
    let rough = roughing(0.2, -5.0);
    let moves = [-30.0, 30.0].iter().flat_map(|&dx| rough.moves.iter().map(move |m| shift(m, dx))).collect();
    let cp = ContourParams { links: Links { pass: Link::KeepDown, ..Links::PLANAR }, ..params() };
    let path = contour_v2(&cp, inside(&two, &[WallPass { moves, leave: 0.2 }])).expect("two pockets");
    assert!(path.notes.iter().any(|n| n.contains("lifts to the retract plane") && n.contains(crate::links::NOT_PROVED)), "{:?}", path.notes);
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z) {
        let near = [-30.0, 30.0].iter().map(|dx| (m.to.x - dx).hypot(m.to.y)).fold(f64::INFINITY, f64::min);
        assert!(near <= R_WALL - R_TOOL + 0.005, "no cut across the wall: {m:?}");
    }
}

#[path = "contour_v2_side_tests.rs"]
mod side; // #7775: the outside contour

#[path = "contour_v2_blend_tests.rs"]
mod blend; // #8184: the turning-point blends
