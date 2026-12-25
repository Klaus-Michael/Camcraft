//! #6254: with a centre-cutting tool and an asked Helix, Ramp or Arc
//! entry, a 2D Contour that starts a later clipped piece of an avoid
//! contour (path A), or a later ring after a keep-down link that failed
//! (path B), by an axial plunge into stock that the level has not cut
//! names that plunge as a stand-in dive - an `entry:` note and one
//! `StandInDive` warning - never a silent plunge. On path B the asked Arc
//! enters the ring where it fits, so no dive is left there.
//! Provenance: our own tests over the plunge law (`plunge_law::
//! column_cleared`) and the stand-in dive rule of #5730; no vendor
//! material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_link, contour_avoid_piece, contour_avoid_emit, entry_warn, contour_entry).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid, entry_warnings, is_stand_in_dive};
use camcraft_motion::plunge_law::column_cleared;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, Warning};
use camcraft_motion::tools::ToolGeom;

const R: f64 = 3.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn params(entry: Entry3D, lead: Lead, links: Links) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        retract_z: 10.0,
        top_z: 0.0,
        bottom_z: -5.0,
        stepdown: 2.5,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 4.0,
        tab_height: 1.5,
        entry,
        helix_radius: 1.5,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The axial dives of `t` into stock its level has not cut: a straight
/// descent below the top, after a cut at its own level (a later piece or
/// ring of a level that is already engaged), over a column no earlier
/// cutting move cleared down to its depth.
fn later_dives(t: &Toolpath) -> Vec<Point3> {
    let mut out = Vec::new();
    for (i, m) in t.moves.iter().enumerate() {
        let axial = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-9 && m.arc.is_none();
        if m.kind == MoveKind::Rapid || !axial || m.from.z - m.to.z <= 1e-9 || m.to.z >= -1e-6 {
            continue;
        }
        let z = m.to.z;
        let flat = |c: &camcraft_motion::cl::Move| c.kind != MoveKind::Rapid && (c.from.z - z).abs() < 1e-9 && (c.to.z - z).abs() < 1e-9;
        // The level is cut on from the dive's foot (not a descent onward
        // to the next level), and was cut before it.
        let at_level = t.moves.get(i + 1).is_some_and(flat);
        let engaged = t.moves[..i].iter().any(flat);
        if at_level && engaged && !column_cleared(&t.moves[..i], Point2::new(m.to.x, m.to.y), z, R) {
            out.push(m.to);
        }
    }
    out
}

/// Each later dive into uncut stock is a named stand-in dive, counted by
/// one `StandInDive` warning; returns how many such dives the path has.
fn assert_named(case: &str, t: &Toolpath) -> usize {
    let dives = later_dives(t);
    for d in &dives {
        let at = format!("({:.3}, {:.3})", d.x, d.y);
        assert!(
            t.notes.iter().any(|n| is_stand_in_dive(n) && n.contains(&at)),
            "{case}: the axial dive at {d:?} into uncut stock names no stand-in: {:?}",
            t.notes
        );
    }
    if !dives.is_empty() {
        let w = entry_warnings(t, false);
        assert!(w.iter().any(|w| matches!(w, Warning::StandInDive { .. })), "{case}: one StandInDive warning: {w:?}");
    }
    assert!(t.is_chained() && t.all_finite(), "{case}: the motion is kept");
    dives.len()
}

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat()
}

/// Two protected blocks across the east and west walls: each level of the
/// outside ring is clipped into a north and a south piece.
fn two_blocks() -> AvoidSpec {
    let mut tris = box_facets([27.0, -6.0, -10.0], [38.0, 6.0, 12.0]);
    tris.extend(box_facets([-38.0, -6.0, -10.0], [-27.0, 6.0, 12.0]));
    let cutter = Cutter::flat(&ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 8.0,
        shank_radius: 5.5,
        shank_len: 10.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    });
    AvoidSpec { items: vec![AvoidItem { label: "blocks".into(), tris, edges: vec![] }], cutter, clearance: 1.0 }
}

/// Path A: the later clipped pieces of an avoid contour.
#[test]
fn a_later_clipped_piece_names_its_dive_into_uncut_stock() {
    let reg = Region::new(vec![rect(-30.0, -20.0, 30.0, 20.0)]).unwrap();
    let mut seen = 0;
    for entry in [Entry3D::Helix, Entry3D::Ramp] {
        let p = params(entry, Lead::Arc { radius: 4.0 }, Links::PLANAR);
        let t = contour_avoid(&reg, &p, &two_blocks()).unwrap_or_else(|e| panic!("{entry:?}: {e:?}"));
        seen += assert_named(&format!("{entry:?} pieces"), &t);
    }
    assert!(seen > 0, "the later pieces dive into uncut stock somewhere");
}

/// Path A with a Plunge level transition: the transition applies only from
/// one level down to the next. A later clipped piece on the first level is
/// still entered by the asked Helix, so its dive into uncut stock is a
/// named stand-in, as `ring_entry` and the ring link of path B read it.
#[test]
fn a_later_first_level_piece_reads_the_asked_entry_not_the_transition() {
    let reg = Region::new(vec![rect(-30.0, -20.0, 30.0, 20.0)]).unwrap();
    let links = Links { transition: Some(Entry3D::Plunge), ..Links::PLANAR };
    let p = params(Entry3D::Helix, Lead::Arc { radius: 4.0 }, links);
    let t = contour_avoid(&reg, &p, &two_blocks()).expect("a legal avoid contour");
    let first = p.top_z - p.stepdown;
    let dives: Vec<Point3> = later_dives(&t).into_iter().filter(|d| (d.z - first).abs() < 1e-9).collect();
    assert!(!dives.is_empty(), "a later first-level piece dives into uncut stock: {:?}", later_dives(&t));
    for d in &dives {
        let at = format!("({:.3}, {:.3})", d.x, d.y);
        assert!(
            t.notes.iter().any(|n| is_stand_in_dive(n) && n.contains(&at)),
            "the first-level dive at {d:?} names no stand-in for the asked Helix: {:?}",
            t.notes
        );
    }
    let w = entry_warnings(&t, false);
    assert!(w.iter().any(|w| matches!(w, Warning::StandInDive { .. })), "one StandInDive warning: {w:?}");
    assert!(t.is_chained() && t.all_finite());
}

/// Three separate islands 30 mm apart.
fn three_islands() -> Region {
    Region::new(vec![rect(-38.0, -8.0, -22.0, 8.0), rect(-8.0, -8.0, 8.0, 8.0), rect(22.0, -8.0, 38.0, 8.0)]).unwrap()
}

/// Path B: an outside Arc contour whose keep-down ring link fails (the
/// rings stand further apart than the stay-down limit). Each later ring is
/// entered by the asked arc, as the retract links enter it; a later ring
/// with no room for the arc dives under a note that names that dive (the
/// arc's own "grazing dive there instead", or a stand-in) - never a silent
/// plunge into uncut stock.
#[test]
fn a_ring_after_a_failed_keep_down_link_names_its_dive_into_uncut_stock() {
    let links = Links { pass: Link::KeepDown, max_stay_down: 1.0, ..Links::PLANAR };
    let p = params(Entry3D::Arc, Lead::Arc { radius: 3.0 }, links);
    let none = AvoidSpec { items: vec![], cutter: two_blocks().cutter, clearance: 0.0 };
    let plain = contour(&three_islands(), &p).expect("a legal contour");
    let avoid = contour_avoid(&three_islands(), &p, &none).expect("a legal avoid contour");
    for (case, t) in [("arc keep-down", &plain), ("arc keep-down avoid", &avoid)] {
        assert!(t.notes.iter().any(|n| n.starts_with("link: the tool lifted")), "{case}: the keep-down link fails: {:?}", t.notes);
        for d in later_dives(t) {
            let at = format!("({:.3}, {:.3})", d.x, d.y);
            let arc_named = |n: &String| n.starts_with("entry: no arc fits beside the wall at the lead-in") && n.contains(&at);
            assert!(
                t.notes.iter().any(|n| (is_stand_in_dive(n) && n.contains(&at)) || arc_named(n)),
                "{case}: the axial dive at {d:?} into uncut stock is named by no note: {:?}",
                t.notes
            );
        }
        // The later rings take the asked arc: one descent along a path (the
        // arc, as chords where its plane is oblique) per ring and level.
        let sloped = |m: &camcraft_motion::cl::Move| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9 && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
        let arcs = (0..t.moves.len()).filter(|&i| sloped(&t.moves[i]) && (i == 0 || !sloped(&t.moves[i - 1]))).count();
        assert!(arcs >= 3 * 2, "{case}: each ring of each level enters by the arc ({arcs}): {:?}", t.notes);
        assert!(t.is_chained() && t.all_finite(), "{case}: the motion is kept");
    }
}

/// Control: the asked Plunge is not a stand-in - its dives post no
/// stand-in note and no warning.
#[test]
fn an_asked_plunge_names_no_stand_in_dive() {
    let links = Links { pass: Link::KeepDown, max_stay_down: 1.0, ..Links::PLANAR };
    let t = contour(&three_islands(), &params(Entry3D::Plunge, Lead::Arc { radius: 3.0 }, links)).expect("a legal contour");
    assert!(!later_dives(&t).is_empty(), "the plunge dives at each later ring");
    assert!(!t.notes.iter().any(|n| is_stand_in_dive(n)), "{:?}", t.notes);
    assert!(!entry_warnings(&t, false).iter().any(|w| matches!(w, Warning::StandInDive { .. })));
}

/// #6262: the wall arc's own drop at the next level plunges from the stock
/// top to the floor just cut, at the new arc's start. That column is not
/// the foot of the level above, so the plunge is into uncut stock and is
/// a named stand-in dive, not a silent one.
#[test]
fn wall_arc_next_level_drop_names_its_dive_into_uncut_stock() {
    let links = Links { pass: Link::KeepDown, max_stay_down: 1.0, ..Links::PLANAR };
    let t = contour(&three_islands(), &params(Entry3D::Arc, Lead::Arc { radius: 3.0 }, links)).expect("a legal contour");
    let mut drops = Vec::new();
    for (i, m) in t.moves.iter().enumerate() {
        let axial = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-9 && m.arc.is_none();
        if m.kind != MoveKind::Plunge || !axial || m.to.z >= -1e-6 {
            continue;
        }
        let xy = Point2::new(m.to.x, m.to.y);
        if !column_cleared(&t.moves[..i], xy, m.to.z, R) {
            drops.push(m.to);
        }
    }
    assert!(!drops.is_empty(), "the next level's wall arc drops into uncut stock");
    for d in &drops {
        let at = format!("({:.3}, {:.3})", d.x, d.y);
        assert!(
            t.notes.iter().any(|n| is_stand_in_dive(n) && n.contains(&at)),
            "the wall-arc drop at {d:?} names no stand-in: {:?}",
            t.notes
        );
    }
    let w = entry_warnings(&t, false);
    assert!(w.iter().any(|w| matches!(w, Warning::StandInDive { .. })), "one StandInDive warning: {w:?}");
    assert!(t.is_chained() && t.all_finite(), "the motion is kept");
}

/// #8286: in 2D Contour with Keep down and a "Do not touch" block whose top
/// lies between two levels, the lower level can reseat to a different start
/// point. Staying down from the upper level's seam would plunge or feed
/// across the part to the new start point; the generator must lift instead.
#[test]
fn keep_down_avoid_lifts_when_level_start_moves() {
    let reg = Region::new(vec![rect(0.0, 0.0, 60.0, 100.0)]).unwrap();
    // Protected block X 60.5..63.5, Y -9.5..-6.5, top Z 27.5, clearance 0.5:
    // above Z 27.5 level 1 (Z 28.5) starts at the corner seam near (60.346, -2.980);
    // at level 2 (Z 26.0) the ring stays unclipped, while ko_entry blocks the
    // 5 mm linear lead-in so reseat moves level 2's start to (-3.000, 50.000).
    let tris = box_facets([60.5, -9.5, 0.0], [63.5, -6.5, 27.5]);
    let avoid = AvoidSpec {
        items: vec![AvoidItem { label: "blocks".into(), tris, edges: vec![] }],
        cutter: two_blocks().cutter,
        clearance: 0.5,
    };
    let links = Links { level: Link::KeepDown, transition: Some(Entry3D::Plunge), ..Links::PLANAR };
    for transition in [Entry3D::Plunge, Entry3D::Arc, Entry3D::Ramp, Entry3D::Helix] {
        let mut p = params(Entry3D::Plunge, Lead::Linear { length: 5.0 }, Links { transition: Some(transition), ..links });
        p.top_z = 32.5;
        p.bottom_z = 26.0;
        p.stepdown = 4.0;
        p.clearance_z = 40.0;
        p.retract_z = 35.0;
        let t = contour_avoid(&reg, &p, &avoid).expect("a legal avoid contour");
        for m in &t.moves {
            if m.kind == MoveKind::Rapid || (m.from.z >= p.top_z - 1e-6 && m.to.z >= p.top_z - 1e-6) {
                continue;
            }
            let mid = Point2::new((m.from.x + m.to.x) * 0.5, (m.from.y + m.to.y) * 0.5);
            let inside_part = mid.x > 0.5 && mid.x < 59.5 && mid.y > 0.5 && mid.y < 99.5;
            assert!(
                !inside_part,
                "{transition:?}: cutting move {:?} -> {:?} crosses the part interior",
                m.from,
                m.to
            );
        }
        assert!(
            t.moves.iter().any(|m| m.kind == MoveKind::Rapid && m.from.z < 29.0 && m.to.z >= 35.0 - 1e-6),
            "{transition:?}: must lift above the stock when the level start moves"
        );
        assert!(
            t.notes.iter().any(|n| n.starts_with("level link: no stay-down onto Z 26.000")),
            "{transition:?}: missing keep-down stand-down note: {:?}",
            t.notes
        );
        assert!(t.is_chained() && t.all_finite(), "{transition:?}: the motion is kept");
    }

    // Lead::None with rotate_clear_start when ko_entry (26..35) covers the seam
    // while ko_cut (26..26) stays clear (block floats between Z 27.0 and 27.5).
    let float_tris = box_facets([58.0, -5.0, 27.0], [62.0, -1.0, 27.5]);
    let float_avoid = AvoidSpec {
        items: vec![AvoidItem { label: "upper-clamp".into(), tris: float_tris, edges: vec![] }],
        cutter: two_blocks().cutter,
        clearance: 0.5,
    };
    let mut p_none = params(Entry3D::Plunge, Lead::None, links);
    p_none.top_z = 32.5;
    p_none.bottom_z = 26.0;
    p_none.stepdown = 4.0;
    p_none.clearance_z = 40.0;
    p_none.retract_z = 35.0;
    let t_none = contour_avoid(&reg, &p_none, &float_avoid).expect("a legal Lead::None avoid contour");
    for m in &t_none.moves {
        if m.kind == MoveKind::Rapid || (m.from.z >= p_none.top_z - 1e-6 && m.to.z >= p_none.top_z - 1e-6) {
            continue;
        }
        let mid = Point2::new((m.from.x + m.to.x) * 0.5, (m.from.y + m.to.y) * 0.5);
        assert!(
            !(mid.x > 0.5 && mid.x < 59.5 && mid.y > 0.5 && mid.y < 99.5),
            "Lead::None: cutting move {:?} -> {:?} crosses the part interior",
            m.from,
            m.to
        );
    }
    assert!(t_none.is_chained() && t_none.all_finite(), "Lead::None: the motion is kept");
}

/// Control for #8286: when a "Do not touch" block does not move the next
/// level's start point, Keep down still descends directly at the shared seam.
#[test]
fn keep_down_avoid_stays_down_when_level_start_matches() {
    let reg = Region::new(vec![rect(0.0, 0.0, 60.0, 100.0)]).unwrap();
    let tris = box_facets([70.0, 20.0, 0.0], [75.0, 30.0, 27.5]);
    let avoid = AvoidSpec {
        items: vec![AvoidItem { label: "side-block".into(), tris, edges: vec![] }],
        cutter: two_blocks().cutter,
        clearance: 0.5,
    };
    let links = Links { level: Link::KeepDown, transition: Some(Entry3D::Plunge), ..Links::PLANAR };
    let mut p = params(Entry3D::Plunge, Lead::Linear { length: 5.0 }, links);
    p.top_z = 32.5;
    p.bottom_z = 26.0;
    p.stepdown = 4.0;
    p.clearance_z = 40.0;
    p.retract_z = 35.0;
    let t = contour_avoid(&reg, &p, &avoid).expect("a legal avoid contour");
    assert!(
        t.moves.iter().any(|m| m.kind == MoveKind::Plunge
            && (m.from.z - 28.5).abs() < 1e-6
            && (m.to.z - 26.0).abs() < 1e-6
            && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) < 1e-6),
        "expected an axial stay-down plunge when the seam is unchanged"
    );
    assert!(t.is_chained() && t.all_finite());
}
