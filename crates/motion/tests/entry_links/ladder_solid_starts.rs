//! Issue #2269 (follow-up of #2265): the planar ladders that do NOT opt
//! into the pocket's solid-restart rule (`Motion::with_solid_restart`),
//! each shown not to need it. The question per ladder: with a
//! centre-cutting tool and a helix or ramp entry asked, can a pass start
//! that is not the first of its level plunge into material in silence?
//!
//! - Slot: one walk a level, so no pass link at all; a walk split on a
//!   seated pre-drilled hole restarts on the column its first half just
//!   cut - never in material.
//! - Trace: the parameters carry no entry, so no helix or ramp can be
//!   asked; a later loop's start is the plunge the kerf law allows.
//! - Contour: its own ring law (`contour_link::ring_entry`, #3830 /
//!   #3917) gives a ring after another one the asked entry, or a stand-in
//!   an `entry:` note names (the wall side's graze, a tabbed level).
//!
//! "In material" is the centre-cutting law's own reading
//! (`plunge_law::column_cleared`).
//!
//! Provenance: our own fixtures over the ladders' entry laws (standard
//! helix / ramp / plunge entries of published CAM practice); no vendor
//! material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (slots, slot_predrilled,
//! ladder_links, contour, contour_link, contour_step),
//! camcraft_motion::plunge_law.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, PreHole, Side, SlotParams, TraceParams, contour, slot_drilled, trace};
use camcraft_motion::plunge_law::column_cleared;

const ASKED: [Entry3D; 2] = [Entry3D::Helix, Entry3D::Ramp];

/// One axial descent onto a level the path has already cut at: a pass
/// start that is not the first of its level.
#[derive(Debug)]
struct Restart {
    x: f64,
    y: f64,
    z: f64,
    /// No earlier cut cleared the column down to `z` (the plunge law).
    solid: bool,
    kind: MoveKind,
    feed: Option<f64>,
}

/// Every axial feed descent of `t` that lands on a level an earlier cut
/// move already ended on, read with a tool of radius `tool_r`.
fn restarts(t: &Toolpath, tool_r: f64) -> Vec<Restart> {
    let mut out = Vec::new();
    for (i, m) in t.moves.iter().enumerate() {
        let axial = m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z - 1e-9;
        if m.kind == MoveKind::Rapid || !axial {
            continue;
        }
        let before = &t.moves[..i];
        let engaged = before.iter().any(|q| q.kind != MoveKind::Rapid && (q.to.z - m.to.z).abs() < 1e-9);
        if engaged {
            let solid = !column_cleared(before, Point2::new(m.to.x, m.to.y), m.to.z, tool_r);
            out.push(Restart { x: m.to.x, y: m.to.y, z: m.to.z, solid, kind: m.kind, feed: m.feed });
        }
    }
    out
}

/// The first descent of the path lands in material by the same reading -
/// the control that `restarts`'s `solid` can tell stock from a cut column.
fn first_descent_is_solid(t: &Toolpath, tool_r: f64) -> bool {
    let Some(i) = t.moves.iter().position(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9) else {
        panic!("the path never descends")
    };
    let m = &t.moves[i];
    !column_cleared(&t.moves[..i], Point2::new(m.to.x, m.to.y), m.to.z, tool_r)
}

// ---------------------------------------------------------------- Slot

const A: Point2 = Point2 { x: -10.0, y: 0.0 };
const B: Point2 = Point2 { x: 10.0, y: 0.0 };
const SLOT_TOOL: f64 = 6.0;
const SLOT_LEVELS: usize = 3;

/// A slot (-10, 0) -> (10, 0) with a 6 mm tool, levels -2, -4, -6.
fn slot_params(width: f64, entry: Entry3D, climb: bool, predrilled: bool) -> SlotParams {
    SlotParams {
        tool_diameter: SLOT_TOOL,
        width,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: Some(2.0),
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        stepover: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links { approach: Approach { predrilled, center_cutting: true, ..Approach::DEFAULT }, ..Links::PLANAR },
    }
}

fn cut_slot(p: &SlotParams, holes: &[PreHole]) -> Toolpath {
    match slot_drilled(A, B, p, holes) {
        Ok(t) => t,
        Err(e) => panic!("slot refused: {e:?}"),
    }
}

/// No seated hole: the slot is one walk a level, so the ladder posts no
/// pass link - no pass start after the first exists, whatever the entry,
/// the width (full-width, two rows, four rows) or the direction.
#[test]
fn a_slot_has_no_pass_start_after_the_first_of_a_level() {
    for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp, Entry3D::Arc] {
        for width in [6.0, 8.0, 12.0, 20.0] {
            for climb in [true, false] {
                let t = cut_slot(&slot_params(width, entry, climb, false), &[]);
                let again = restarts(&t, SLOT_TOOL * 0.5);
                assert!(again.is_empty(), "{entry:?}, width {width}, climb {climb}: a second pass start at a level: {again:?}");
                assert!(t.moves.iter().any(|m| m.to.z <= -6.0 + 1e-9), "{entry:?}, width {width}: the slot reaches its floor");
            }
        }
    }
    // The control: the reading does see material under a first descent.
    let plunged = cut_slot(&slot_params(12.0, Entry3D::Plunge, true, false), &[]);
    assert!(first_descent_is_solid(&plunged, SLOT_TOOL * 0.5), "the first plunge of a slot is into material");
}

/// A seated pre-drilled hole is the one thing that splits the walk in
/// two passes. The second pass starts on the first pass's own start - a
/// column the tool has just cut at this level - on every level: those the
/// hole serves and those below its floor, where the asked helix or ramp
/// stands. So the pass link's plunge there is never into material.
#[test]
fn a_slot_split_on_a_pre_drilled_hole_restarts_on_a_column_it_just_cut() {
    let holes = [(0.0, 0.0), (4.0, 1.5), (-7.0, -2.0)];
    for entry in ASKED {
        for climb in [true, false] {
            for (hx, hy) in holes {
                for floor in [-10.0, -3.0] {
                    let what = format!("{entry:?}, climb {climb}, hole ({hx}, {hy}) to Z {floor}");
                    let hole = [PreHole { at: Point2::new(hx, hy), floor }];
                    let t = cut_slot(&slot_params(12.0, entry, climb, true), &hole);
                    let again = restarts(&t, SLOT_TOOL * 0.5);
                    assert_eq!(again.len(), SLOT_LEVELS, "{what}: one second pass a level: {again:?}; notes {:#?}", t.notes);
                    for r in &again {
                        assert!(!r.solid, "{what}: the second pass starts in material at ({:.3}, {:.3}) Z {:.3}; notes {:#?}", r.x, r.y, r.z, t.notes);
                    }
                }
            }
        }
    }
}

// --------------------------------------------------------------- Trace

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    let pts = vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)];
    match Loop::new(pts) {
        Ok(l) => l,
        Err(e) => panic!("fixture loop: {e:?}"),
    }
}

fn region(loops: Vec<Loop>) -> Region {
    match Region::new(loops) {
        Ok(r) => r,
        Err(e) => panic!("fixture region: {e:?}"),
    }
}

/// The trace has no entry to ask for. The destructuring names every field
/// of `TraceParams`: a new field (an entry, a helix radius, links) stops
/// this file compiling, and whoever adds it must answer #2269 for the
/// trace ladder then. What the ladder posts today at a later loop's start
/// is the one engagement its zero-width kerf allows: a rapid over the
/// start and a straight plunge at the plunge feed - into material, by
/// design - with no helix, no ramp and no entry note to stand in for one.
#[test]
fn a_trace_has_no_entry_to_ask_for_and_plunges_each_loop() {
    let p = TraceParams {
        clearance_z: 20.0,
        retract_z: Some(5.0),
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        stock_top: None,
    };
    let TraceParams { clearance_z: _, retract_z: _, top_z: _, bottom_z: _, stepdown: _, feed: _, plunge_feed, climb: _, stock_top: _ } = p;
    let two = region(vec![rect(-20.0, -15.0, 20.0, 15.0), rect(30.0, -5.0, 40.0, 5.0)]);
    let t = match trace(&two, &p) {
        Ok(t) => t,
        Err(e) => panic!("trace refused: {e:?}"),
    };
    // A 3 mm engraver's reading of "in material".
    let again = restarts(&t, 1.5);
    assert_eq!(again.len(), 2, "the second loop is entered once a level: {again:?}");
    for r in &again {
        assert!(r.solid, "a fresh line is material: {r:?}");
        assert_eq!((r.kind, r.feed), (MoveKind::Plunge, Some(plunge_feed)), "a straight plunge at the plunge feed: {r:?}");
    }
    let sloped = t.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9 && (m.from.x != m.to.x || m.from.y != m.to.y)).count();
    assert_eq!(sloped, 0, "no helix or ramp move anywhere in a trace");
    assert!(!t.notes.iter().any(|n| n.starts_with("entry:")), "no entry was asked, so none is substituted: {:#?}", t.notes);
}

// ------------------------------------------------------------- Contour

const RINGS: usize = 3;
const CONTOUR_LEVELS: usize = 3;

/// Three 16 mm squares side by side, centres 30 mm apart: three rings a
/// level on either side of the wall.
fn three_squares() -> Region {
    region([-30.0, 0.0, 30.0].iter().map(|&cx| rect(cx - 8.0, -8.0, cx + 8.0, 8.0)).collect())
}

/// A 6 mm tool, levels -2, -4, -6, a 5 degree ramp.
fn contour_params(side: Side, entry: Entry3D, tabs: u32) -> ContourParams {
    let mut links = Links::PLANAR;
    links.approach.ramp_angle = 5.0;
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 250.0,
        climb: true,
        side,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: tabs,
        tab_width: 3.0,
        tab_height: 2.0,
        entry,
        helix_radius: 2.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn cut_contour(p: &ContourParams) -> Toolpath {
    match contour(&three_squares(), p) {
        Ok(t) => t,
        Err(e) => panic!("contour refused: {e:?}"),
    }
}

/// Every axial feed descent of the path, first of its level or not.
fn axial_descents(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z - 1e-9).count()
}

/// The baseline the law is read against: under the plunge entry each of
/// the three rings dives at each of the three levels, so two of every
/// three dives are pass starts after the first of their level.
#[test]
fn a_plunge_entry_contour_dives_at_every_ring() {
    for side in [Side::Inside, Side::Outside] {
        let t = cut_contour(&contour_params(side, Entry3D::Plunge, 0));
        assert!(axial_descents(&t) >= RINGS * CONTOUR_LEVELS, "{side:?}: {} dives", axial_descents(&t));
        assert!(restarts(&t, 3.0).len() >= (RINGS - 1) * CONTOUR_LEVELS, "{side:?}: the later rings dive too: {:?}", restarts(&t, 3.0));
    }
}

/// With a helix or a ramp asked, no ring after the first of its level is
/// entered by an axial dive, on the bore side or the wall side: the ring
/// law gives each one the asked entry (the wall side's helix stands down
/// to the ramp along the ring, by name).
#[test]
fn a_contour_ring_after_the_first_takes_the_asked_helix_or_ramp() {
    for side in [Side::Inside, Side::Outside] {
        for entry in ASKED {
            let t = cut_contour(&contour_params(side, entry, 0));
            let again = restarts(&t, 3.0);
            assert!(again.is_empty(), "{side:?} {entry:?}: a later ring dives: {again:?}; notes {:#?}", t.notes);
            assert_eq!(axial_descents(&t), 0, "{side:?} {entry:?}: no ring dives at all; notes {:#?}", t.notes);
            assert!(t.moves.iter().any(|m| m.to.z <= -6.0 + 1e-9), "{side:?} {entry:?}: the path reaches the floor");
            if side == Side::Outside && entry == Entry3D::Helix {
                assert!(t.notes.iter().any(|n| n.starts_with("entry: the helix")), "the helix's stand-in is named: {:#?}", t.notes);
            }
        }
    }
}

/// Where the asked entry cannot stand - a level whose tabs are material
/// no certification sees - the rings dive, and an `entry:` note names the
/// stand-in and the tab: never a silent plunge. The levels over the tabs
/// still take the asked entry.
#[test]
fn a_contour_ring_on_a_tabbed_level_dives_by_name() {
    for side in [Side::Inside, Side::Outside] {
        for entry in ASKED {
            let t = cut_contour(&contour_params(side, entry, 2));
            let again = restarts(&t, 3.0);
            assert!(!again.is_empty(), "{side:?} {entry:?}: the tabbed level dives at its later rings");
            // Tabs stand 2 mm over the floor (-6): only the last level is tabbed.
            for r in &again {
                assert!(r.z < -4.0 - 1e-9, "{side:?} {entry:?}: a later ring dives over the tabs, at ({:.3}, {:.3}) Z {:.3}; notes {:#?}", r.x, r.y, r.z, t.notes);
            }
            assert!(
                t.notes.iter().any(|n| n.starts_with("entry:") && n.contains("tab")),
                "{side:?} {entry:?}: the dive on the tabbed level has no note naming it: {:#?}",
                t.notes
            );
        }
    }
}
