//! #8369: on a tabbed level of the 2D Contour no feed cuts deeper than the
//! stepdown. The cuts of a tabbed level start and end beside a tab, not at
//! the seam where the levels above have their leads, so a lead there used to
//! run through the full height of the stock.
//!
//! Each case measures the axial engagement of each feed on a height grid
//! that the moves before it have cut.
//!
//! Gate map (#8369): covers camcraft_motion::machining2d (contour, tab_bridge).
//! Provenance: the input of issue #8369, our own test; no vendor material.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::path_picks::{PathPick, PathPicks};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

pub(super) const TOP: f64 = 36.5;
pub(super) const STEPDOWN: f64 = 4.0;
pub(super) const R: f64 = 3.0;
const CELL: f64 = 0.5;
/// The grid spans the part and this margin on each side.
const MARGIN: f64 = 15.0;
const SPAN: f64 = 60.0 + 2.0 * MARGIN;

pub(super) fn square(lo: f64, hi: f64) -> Loop {
    Loop::new([(lo, lo), (hi, lo), (hi, hi), (lo, hi)].map(|(x, y)| Point2::new(x, y)).to_vec()).unwrap()
}

pub(super) fn region(hole: bool) -> Region {
    let mut loops = vec![square(0.0, 60.0)];
    if hole {
        loops.push(square(15.0, 45.0));
    }
    Region::new(loops).unwrap()
}

pub(super) fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 46.5,
        retract_z: 41.5,
        top_z: TOP,
        bottom_z: 21.5,
        stepdown: STEPDOWN,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Linear { length: 5.0 },
        tolerance: 0.01,
        tab_count: 3,
        tab_width: 4.0,
        tab_height: 6.0,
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

/// The deepest axial engagement of a feed that moves in XY, and its index.
/// A straight dive is the entry's own law, so it only cuts the grid.
pub(super) fn deepest(t: &Toolpath) -> (f64, usize) {
    deepest_at(t, R - 0.05, R - 0.05)
}

/// [`deepest`] with the stock cut at the radius `r` and read at `core`: on a
/// curved wall the arcs of two levels differ by some micrometers, and a core
/// a little smaller than the cut does not read that as uncut stock.
pub(super) fn deepest_at(t: &Toolpath, r: f64, core: f64) -> (f64, usize) {
    let n = (SPAN / CELL) as usize;
    let at = |i: usize| (i as f64 + 0.5) * CELL - MARGIN;
    let mut h = vec![TOP; n * n];
    let mut worst = (0.0, 0);
    for (k, m) in t.moves.iter().enumerate() {
        let flat = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
        let mut cut: Vec<(usize, f64, bool)> = Vec::new();
        for (a, b) in m.segments3(0.01) {
            let steps = ((b.x - a.x).hypot(b.y - a.y) / (CELL * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let f = s as f64 / steps as f64;
                let (x, y, z) = (a.x + f * (b.x - a.x), a.y + f * (b.y - a.y), a.z + f * (b.z - a.z));
                if z >= TOP {
                    continue;
                }
                let range = |v: f64| (((v - R + MARGIN) / CELL).floor().max(0.0) as usize)..(((v + R + MARGIN) / CELL).ceil().max(0.0) as usize).min(n);
                for j in range(y) {
                    for i in range(x) {
                        let d = (at(i) - x).hypot(at(j) - y);
                        if d <= r {
                            cut.push((j * n + i, z, d <= core));
                        }
                    }
                }
            }
        }
        if flat {
            for &(c, z, read) in &cut {
                if read && h[c] - z > worst.0 {
                    worst = (h[c] - z, k);
                }
            }
        }
        for (c, z, _) in cut {
            h[c] = h[c].min(z);
        }
    }
    worst
}

fn check(p: &ContourParams, hole: bool, what: &str, bad: &mut Vec<String>) {
    let t = contour(&region(hole), p).unwrap_or_else(|e| panic!("{what}: {e:?}"));
    let (d, k) = deepest(&t);
    if d > STEPDOWN + 1e-6 {
        let m = &t.moves[k];
        bad.push(format!("{what}: move {k} of {} cuts {d:.3} mm: ({:.3}, {:.3}, {:.3}) to ({:.3}, {:.3}, {:.3})", t.moves.len(), m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z));
    }
}

#[test]
fn the_input_of_the_issue_has_no_feed_deeper_than_the_stepdown() {
    let mut bad = Vec::new();
    for arm in [Some(Entry3D::Arc), None] {
        let mut p = params();
        p.links.transition = arm;
        check(&p, true, &format!("transition {arm:?}"), &mut bad);
        let t = contour(&region(true), &p).expect("the input of the issue");
        assert!(t.moves.iter().any(|m| m.kind == MoveKind::Feed && m.to.z < 24.5 + 1e-6), "the tabbed levels are cut");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Review of #8409: with Keep down the levels under the top start at the
/// same point but cut no lead-in, so the first tabbed level met the stock of
/// each of them. The leads are longer than the tool is wide here, so the
/// ring and the plunge do not cover them.
#[test]
fn no_long_lead_of_a_tabbed_level_cuts_deeper_with_any_level_link() {
    let mut bad = Vec::new();
    let leads = [Lead::Arc { radius: 6.0 }, Lead::Arc { radius: 8.0 }, Lead::Tangential { radius: 6.0 }, Lead::Perpendicular { length: 10.0 }, Lead::Linear { length: 10.0 }];
    for lead in leads {
        for side in [Side::Inside, Side::Outside] {
            for level in [Link::Auto, Link::KeepDown, Link::Retract, Link::Clearance] {
                for (hole, bottom_z) in [(false, 21.5), (true, 21.5), (false, 9.5)] {
                    let mut p = ContourParams { lead, side, bottom_z, ..params() };
                    p.links.level = level;
                    p.links.approach.tool_flute = 40.0;
                    check(&p, hole, &format!("{lead:?} {side:?} {level:?} hole={hole} bottom={bottom_z}"), &mut bad);
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} inputs\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn no_lead_of_a_tabbed_level_cuts_deeper_than_the_stepdown() {
    let mut bad = Vec::new();
    let leads = [Lead::Linear { length: 5.0 }, Lead::Arc { radius: 3.0 }, Lead::Tangential { radius: 2.0 }, Lead::Perpendicular { length: 4.0 }, Lead::None];
    for lead in leads {
        for side in [Side::Inside, Side::Outside] {
            for (climb, hole) in [(true, true), (true, false), (false, true), (false, false)] {
                for tab_count in [1, 3, 4] {
                    let p = ContourParams { lead, side, climb, tab_count, ..params() };
                    check(&p, hole, &format!("{lead:?} {side:?} climb={climb} hole={hole} tabs={tab_count}"), &mut bad);
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} inputs\n{}", bad.len(), bad.join("\n"));
}

/// The second review of #8409: on the L the whole levels start at the point
/// of the tabbed ones, but the room law refused their lead-in there. The
/// lead of the first tabbed level then met the stock of each of them.
#[test]
fn a_lead_that_the_whole_levels_were_refused_is_not_cut_on_a_tabbed_one() {
    let shape = |c: &[(f64, f64)]| Region::new(vec![Loop::new(c.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap();
    let shapes = [
        ("L", shape(&[(0.0, 0.0), (60.0, 0.0), (60.0, 25.0), (25.0, 25.0), (25.0, 60.0), (0.0, 60.0)])),
        ("bar", shape(&[(0.0, 0.0), (60.0, 0.0), (60.0, 15.0), (0.0, 15.0)])),
        ("U", shape(&[(0.0, 0.0), (60.0, 0.0), (60.0, 60.0), (40.0, 60.0), (40.0, 20.0), (20.0, 20.0), (20.0, 60.0), (0.0, 60.0)])),
    ];
    let leads = [Lead::Linear { length: 5.0 }, Lead::Arc { radius: 6.0 }, Lead::Tangential { radius: 8.0 }, Lead::Perpendicular { length: 10.0 }];
    let (mut bad, mut cut) = (Vec::new(), 0);
    for (name, region) in &shapes {
        for lead in leads {
            for side in [Side::Inside, Side::Outside] {
                for (climb, level) in [(true, Link::Auto), (true, Link::Clearance), (true, Link::KeepDown), (false, Link::Clearance)] {
                    for overlap in [0.0, 3.0] {
                        let mut p = ContourParams { lead, side, climb, ..params() };
                        p.links.level = level;
                        p.links.approach.overlap = overlap;
                        // A shape too narrow for its tabs is refused by name.
                        let Ok(t) = contour(region, &p) else { continue };
                        cut += 1;
                        let (d, k) = deepest(&t);
                        if d > STEPDOWN + 1e-6 {
                            bad.push(format!("{name} {lead:?} {side:?} climb={climb} {level:?} overlap={overlap}: move {k} cuts {d:.3} mm: {:?}", t.moves[k]));
                        }
                    }
                }
            }
        }
    }
    assert!(cut >= 150, "most of the 192 inputs are cut: {cut}");
    assert!(bad.is_empty(), "{} inputs\n{}", bad.len(), bad.join("\n"));
    // The input of the review, by itself: it must be cut, not refused.
    let t = contour(&shapes[0].1, &ContourParams { side: Side::Outside, ..params() }).expect("the L of the review");
    let (d, k) = deepest(&t);
    assert!(d <= STEPDOWN + 1e-6, "move {k} cuts {d:.3} mm: {:?}", t.moves[k]);
}

/// Reviews of `8010c3b10f`: with a picked start and Keep down, a tabbed level
/// drops its lead-in as each other one. It was refused as a lead that does
/// not fit at the pick, but it fits there. The two emitters agree.
#[test]
fn a_picked_start_with_keep_down_drops_the_lead_and_is_not_refused() {
    let mut bad = Vec::new();
    for side in [Side::Inside, Side::Outside] {
        for level in [Link::KeepDown, Link::Clearance] {
            let mut p = ContourParams { side, lead: Lead::Perpendicular { length: 10.0 }, ..params() };
            p.links.level = level;
            p.picks = PathPicks { start: vec![PathPick::xy(Point2::new(20.0, 0.0))], ..PathPicks::default() };
            let what = format!("picked start {side:?} {level:?}");
            check(&p, false, &what, &mut bad);
            let t = contour(&region(false), &p).expect("cut, not refused");
            let dropped = t.notes.iter().any(|n| n.starts_with("tabs: the tabbed levels have no lead-in"));
            assert!(level != Link::KeepDown || dropped, "{what}: the note names the dropped lead-in: {:?}", t.notes);
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The number of straight feeds of 5 mm at `z`: the leads of this input.
fn leads_at(t: &Toolpath, z: f64) -> usize {
    let long = |m: &&camcraft_motion::cl::Move| ((m.to.x - m.from.x).hypot(m.to.y - m.from.y) - 5.0).abs() < 1e-6;
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && m.from.z == z && m.to.z == z).filter(long).count()
}

#[test]
fn a_lead_that_the_levels_above_cut_too_stays() {
    // One ring: the whole levels start at the first cut after a tab, so the
    // lead-in of a tabbed level is cut free. The bottom level is tabbed.
    let t = contour(&region(false), &params()).expect("one ring with tabs");
    assert_eq!((leads_at(&t, 32.5), leads_at(&t, 21.5)), (2, 1), "both leads on a whole level, the lead-in on a tabbed one");
    // Tabs as tall as the cut: each level is tabbed, and each leaves the
    // ring at the same place, one stepdown below the last.
    let p = ContourParams { tab_height: 15.0, ..params() };
    let t = contour(&region(false), &p).expect("tabs as tall as the cut");
    assert_eq!(leads_at(&t, 21.5), 2, "both leads stay");
    let mut bad = Vec::new();
    check(&p, false, "tabs as tall as the cut", &mut bad);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_protected_part_away_from_the_ring_changes_nothing() {
    // The "Do not touch" emitter takes its own copy of the level loop.
    let tri = Triangle::new(Point3::new(200.0, 200.0, 0.0), Point3::new(210.0, 200.0, 0.0), Point3::new(200.0, 210.0, 10.0));
    let cutter = Cutter::flat(&ToolGeom { radius: R, nose_radius: 0.0, flute_len: 25.0, shank_radius: R, shank_len: 30.0, holder_radius: 14.0, holder_len: 20.0 });
    let spec = AvoidSpec { items: vec![AvoidItem { label: "far block".into(), tris: vec![tri], edges: vec![] }], cutter, clearance: 1.0 };
    for side in [Side::Inside, Side::Outside] {
        for hole in [true, false] {
            for (level, lead) in [(Link::Clearance, params().lead), (Link::KeepDown, Lead::Arc { radius: 6.0 })] {
                let mut p = ContourParams { side, lead, ..params() };
                p.links.level = level;
                let t = contour_avoid(&region(hole), &p, &spec).expect("far from the ring");
                let (d, k) = deepest(&t);
                assert!(d <= STEPDOWN + 1e-6, "{side:?} hole={hole} {level:?}: move {k} cuts {d:.3} mm: {:?}", t.moves[k]);
            }
        }
    }
}
