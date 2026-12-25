//! #6138: a lower level's ramp or helix entry of a 2D Contour or a 2D
//! Pocket rapids down no nearer than the plunge height to the floor of the
//! level above; the rest of the way down is a feed (the 2D twin of #3671).
//!
//! Gate map (#6138): covers camcraft_motion::machining2d (descent,
//! ladder_links, start_plane, contour_wall_ramp, contour_bore).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{contour, pocket, ContourParams, Lead, PocketParams, PocketStrategy, Side};

const CLEAR: f64 = 5.0;
const HOP: f64 = 2.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .unwrap()])
    .unwrap()
}

/// The moves from the last planar cut of one level to the first planar
/// cut of the next (deeper) one: `(above, below, moves)`.
fn transitions(t: &Toolpath) -> Vec<(f64, f64, Vec<Move>)> {
    let planar = |m: &Move| m.kind == MoveKind::Feed && m.from.z == m.to.z && m.to.z < CLEAR - 1e-9;
    let mut out = Vec::new();
    let mut level: Option<f64> = None;
    let mut between: Vec<Move> = Vec::new();
    for m in &t.moves {
        if planar(m) {
            if let Some(z) = level.filter(|z| m.to.z < z - 1e-9) {
                out.push((z, m.to.z, std::mem::take(&mut between)));
            }
            between.clear();
            level = Some(m.to.z);
        } else {
            between.push(*m);
        }
    }
    out
}

/// Every lower level's descent: each rapid that moves down ends at least
/// the plunge height above the floor of the level above (or stays at the
/// link plane it came from), and the descent to the new floor is a feed.
fn assert_clear_entries(t: &Toolpath, what: &str, levels: usize) {
    let bad = unclear_entries(t, what, levels);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// [`assert_clear_entries`]'s findings, one line each.
fn unclear_entries(t: &Toolpath, what: &str, levels: usize) -> Vec<String> {
    let ph = Links::PLANAR.approach.plunge_height;
    let tr = transitions(t);
    if tr.len() != levels {
        return vec![format!("{what}: {} level changes, not {levels}: {:?}", tr.len(), t.notes)];
    }
    let mut bad = Vec::new();
    for (above, below, ms) in &tr {
        if let Some(m) = ms.iter().find(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z - 1e-9 && m.to.z < above + ph - 1e-6) {
            bad.push(format!("{what}: {above} -> {below}: rapid down to Z {:.3}, nearer than the plunge height {ph} to the floor above", m.to.z));
        }
        if !ms.iter().any(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9) {
            bad.push(format!("{what}: {above} -> {below} does not descend by a feed: {ms:?}"));
        }
    }
    bad
}

fn wall(links: Links) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        retract_z: HOP,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Arc { radius: 2.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Ramp,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn pp(entry: Entry3D, links: Links) -> PocketParams {
    PocketParams {
        blend_radius: None,
        tool_diameter: 6.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: Some(HOP),
        entry,
        helix_radius: 2.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        links,
    }
}

/// The level links that lift between levels.
const LIFTS: [Link; 2] = [Link::Clearance, Link::Retract];

/// The one pin of the class (#6138 review): 2D Contour on both sides, with
/// each entry and each lead, and 2D Pocket with each entry, under each
/// lifting level link - no lower level rapids to the floor above.
#[test]
fn every_lower_level_entry_rapids_to_plunge_height_above_the_floor() {
    let mut bad = Vec::new();
    let r = rect(10.0, 10.0, 50.0, 40.0);
    for side in [Side::Outside, Side::Inside] {
        for entry in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge, Entry3D::Arc] {
            for lead in [Lead::None, Lead::Arc { radius: 2.0 }] {
                for level in LIFTS {
                    let p = ContourParams { side, entry, lead, ..wall(Links { level, ..Links::PLANAR }) };
                    let t = contour(&r, &p).expect("contour");
                    bad.extend(unclear_entries(&t, &format!("contour {side:?} {entry:?} {lead:?}, {level:?}"), 2));
                }
            }
        }
    }
    let r = rect(0.0, 0.0, 60.0, 40.0);
    for entry in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge] {
        for level in LIFTS {
            let t = pocket(&r, &pp(entry, Links { level, ..Links::PLANAR })).expect("pocket");
            bad.extend(unclear_entries(&t, &format!("pocket {entry:?}, {level:?}"), 2));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// #6138 review: where the ramp from the plunge height over the floor
/// above no longer fits its leg limit but the ramp from that floor does,
/// the level takes the stand-in (fed down to the floor, then that ramp),
/// never a dive into the level's stock. Only the first level dives.
#[test]
fn a_lifted_ramp_that_does_not_fit_feeds_down_and_ramps_from_the_floor() {
    let r = rect(0.0, 0.0, 30.0, 20.0);
    let approach = Approach { ramp_angle: 1.0, ramp_max_len: 1.0, center_cutting: true, ..Links::PLANAR.approach };
    for level in LIFTS {
        let p = PocketParams { bottom_z: -3.0, stepdown: 1.0, ..pp(Entry3D::Ramp, Links { level, approach, ..Links::PLANAR }) };
        let t = pocket(&r, &p).expect("pocket");
        let tr = transitions(&t);
        assert_eq!(tr.len(), 2, "{level:?}: {:?}", t.notes);
        for (above, below, ms) in &tr {
            let dive = ms.iter().find(|m| m.kind != MoveKind::Rapid && m.to.z < above - 1e-9 && m.from.x == m.to.x && m.from.y == m.to.y);
            assert!(dive.is_none(), "{level:?}: {above} -> {below} dives into the level's stock: {dive:?}, {:?}", t.notes);
        }
        assert_clear_entries(&t, &format!("short ramp pocket, {level:?}"), 2);
    }
}
