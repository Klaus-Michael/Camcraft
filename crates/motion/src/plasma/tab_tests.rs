//! The plasma profile's holding tabs (#4585): automatic and manual tabs
//! leave uncut gaps, each stretch between two tabs is its own torch
//! span of the same contour, the record round-trips the text dump, the
//! path rules read each stretch's own corners, and the tabs the cut
//! cannot hold are refused by name.

use super::*;
use crate::cl::{text, ContourRole, MoveKind, Toolpath};
use crate::path_picks::{PathPick, PathPicks};
use crate::sheet::laws::pt_seg;
use crate::sheet::tabs::{AutoTabs, SheetTabs, TabOverride};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn circle(cx: f64, cy: f64, r: f64) -> Loop {
    Loop::new(
        (0..96)
            .map(|k| {
                let t = std::f64::consts::TAU * f64::from(k) / 96.0;
                Point2::new(cx + r * t.cos(), cy + r * t.sin())
            })
            .collect(),
    )
    .unwrap()
}

fn params(tabs: SheetTabs) -> PlasmaParams {
    PlasmaParams {
        kerf: 1.5,
        control_comp: false,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: SMALL_HOLE_DIA,
        small_hole_feed: SMALL_HOLE_FEED,
        overburn: 2.0,
        thickness: 6.0,
        feed: Some(2500.0),
        clearance_z: 10.0,
        cut_z: 0.0,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        model_excess: 0.0,
        file_tolerance: false,
        rules: PathRules::default(),
        tabs: Some(tabs),
        leads: LeadPlan::default(),
        finish: Default::default(),
    }
}

fn auto(n: u32) -> SheetTabs {
    SheetTabs { width: 4.0, auto: Some(AutoTabs::Count(n)), ..SheetTabs::default() }
}

/// A 100 x 60 plate with a Ø40 hole and a Ø10 (small) hole: cut order
/// C0 and C1 the holes, C2 the outline.
fn cut_with(p: &PlasmaParams, picks: &PathPicks) -> Result<Toolpath, String> {
    let loops = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 20.0), circle(75.0, 30.0, 5.0)];
    let part = Region::new(loops.clone()).unwrap();
    plasma_profile_picked(&loops, &[], &part, p, picks).map_err(|e| e.to_string())
}

fn cut(p: &PlasmaParams) -> Result<Toolpath, String> {
    cut_with(p, &PathPicks::default())
}

/// How near (mm) any lit move comes to `q`.
fn lit_gap(path: &Toolpath, q: Point2) -> f64 {
    path.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .flat_map(|m| m.chords(0.005))
        .map(|(a, b)| pt_seg(q, a, b))
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn automatic_tabs_cut_the_outline_as_stretches_with_a_torch_span_each() {
    let p = params(auto(4));
    let path = cut(&p).unwrap();
    let rec = path.plasma.as_ref().unwrap();
    assert!(rec.is_sane(&path.moves));
    let ids: Vec<(u32, ContourRole)> = rec.torches.iter().map(|t| (t.contour, t.role)).collect();
    let outer = (2, ContourRole::Outer);
    assert_eq!(ids, [(0, ContourRole::Inner), (1, ContourRole::Inner), outer, outer, outer, outer], "the holes, then four stretches of C2");
    // The torch goes off between two stretches: each span is its own
    // pierce, and no span holds a rapid.
    for w in rec.torches.windows(2) {
        assert!(path.moves[w[0].off + 1..w[1].on].iter().any(|m| m.kind == MoveKind::Rapid), "the torch stays lit across a tab");
    }
    // Each mid-edge of the plate carries a 4 mm tab: no kerf reaches it.
    for (x, y) in [(50.0, 0.0), (100.0, 30.0), (50.0, 60.0), (0.0, 30.0)] {
        let d = lit_gap(&path, Point2::new(x, y));
        assert!(d > p.kerf * 0.5 + 1.9, "the torch cuts the tab at ({x}, {y}): {d:.3} mm");
    }
    // A corner of the plate is cut: the kerf's centre stands a radius off it.
    assert!(lit_gap(&path, Point2::new(100.0, 60.0)) < p.kerf * 0.5 + 0.01);
    assert!(path.notes.iter().any(|n| n.contains("3 contour(s) cut inner first (2 hole(s), 1 by the small-hole rule)")), "{:?}", path.notes);
    assert!(path.notes.iter().any(|n| n.contains("4 tab(s) hold 1 contour(s)")), "{:?}", path.notes);
    assert!(path.notes.iter().any(|n| n.contains("contour C2 is held by 4 tab(s) - cut as 4 stretch(es)")), "{:?}", path.notes);
}

#[test]
fn the_stretches_follow_the_cut_direction_so_each_hop_crosses_one_tab() {
    // Outer contours run clockwise by default and counter-clockwise when
    // reversed. In both, the torch goes off at one side of a tab and is
    // struck again at its other side: a 4 mm tab, a 1.5 mm kerf, a 3 mm
    // lead-out and a 4 mm lead-in put the two points under 10 mm apart.
    for reversed in [false, true] {
        let path = cut(&PlasmaParams { reversed, ..params(auto(4)) }).unwrap();
        let rec = path.plasma.as_ref().unwrap();
        let outline: Vec<_> = rec.torches.iter().filter(|t| t.contour == 2).collect();
        assert_eq!(outline.len(), 4);
        for w in outline.windows(2) {
            let (off, on) = (path.moves[w[0].off].to, path.moves[w[1].on].from);
            let hop = (off.x - on.x).hypot(off.y - on.y);
            assert!(hop < 10.0, "reversed {reversed}: the torch hops {hop:.3} mm between two stretches");
        }
    }
}

#[test]
fn a_tabbed_cut_round_trips_the_text_dump() {
    let path = cut(&params(auto(4))).unwrap();
    let s = text::to_text(&path).unwrap();
    assert_eq!(s.matches("; TORCH ON C2 OUTER TAB\n").count(), 4, "{s}");
    assert_eq!(s.matches("; TORCH OFF C2\n").count(), 4, "{s}");
    let back = text::from_text(&s).unwrap();
    assert_eq!(back.plasma, path.plasma);
}

#[test]
fn a_manual_tab_and_a_hole_override_hold_their_contours() {
    // One manual tab on the outline, two automatic tabs on the big hole.
    let hole = TabOverride { near: Point2::new(50.0, 30.0), auto: Some(AutoTabs::Count(2)) };
    let t = SheetTabs { count: 1, width: 4.0, at: vec![Point2::new(50.0, 0.0)], auto: None, overrides: vec![hole], suppress: vec![], start_offset: 0.0 };
    let path = cut(&params(t)).unwrap();
    let rec = path.plasma.as_ref().unwrap();
    let spans = |id: u32| rec.torches.iter().filter(|t| t.contour == id).count();
    // The big hole in two stretches (C0), the small hole (C1), the
    // outline in one stretch that starts and ends at its tab (C2).
    assert_eq!((spans(0), spans(1), spans(2)), (2, 1, 1), "{:?}", rec.torches);
    assert!(lit_gap(&path, Point2::new(50.0, 0.0)) > 0.75 + 1.9);
    assert!(path.notes.iter().any(|n| n.contains("3 tab(s) hold 2 contour(s)")), "{:?}", path.notes);
}

#[test]
fn the_path_rules_find_each_corner_once_on_a_tabbed_outline() {
    let corner = CornerRule { angle: 100.0, feed: 0.5, before: 1.0, after: 1.0, thc_lock: true, dwell: None };
    let rules = PathRules { corner: Some(corner), ..PathRules::default() };
    let plain = PlasmaParams { tabs: None, rules: rules.clone(), ..params(auto(4)) };
    let tabbed = PlasmaParams { rules, ..params(auto(4)) };
    let found = |p: &PlasmaParams| {
        let path = cut(p).unwrap();
        path.notes.iter().find(|n| n.contains("path rules - ")).cloned().unwrap_or_default()
    };
    assert!(found(&plain).contains("4 corner(s) found"), "{}", found(&plain));
    assert!(found(&tabbed).contains("4 corner(s) found"), "{}", found(&tabbed));
}

#[test]
fn tabs_under_control_compensation_ride_the_computers_offset() {
    let p = PlasmaParams { control_comp: true, lead_in: 2.0, lead_out: 2.0, ..params(auto(2)) };
    let path = cut(&p).unwrap();
    assert!(path.notes.iter().any(|n| n.contains("contour C2 (tabbed) rides the computer's kerf offset")), "{:?}", path.notes);
    // The big hole keeps its G41/G42 span; the tabbed outline has none.
    assert_eq!(path.comps.len(), 1, "{:?}", path.comps);
}

#[test]
fn tabs_the_cut_cannot_hold_are_refused_by_name() {
    // A tab on the Ø10 hole, which the small-hole rule cuts.
    let t = SheetTabs { count: 1, width: 2.0, at: vec![Point2::new(80.0, 30.0)], ..SheetTabs::default() };
    let w = cut(&params(t)).unwrap_err();
    assert!(w.contains("plasma profile: contour C1 is a small hole and carries tab 1"), "{w}");
    // A start pick on the tabbed outline.
    let picks = PathPicks { start: vec![PathPick::xy(Point2::new(20.0, 0.0))], exit: Vec::new(), tabs: Vec::new() };
    let w = cut_with(&params(auto(4)), &picks).unwrap_err();
    assert!(w.contains("start point (20.000, 0.000): contour C2 is held by tabs"), "{w}");
    // The door's words, in the plasma voice.
    let w = cut(&params(SheetTabs { width: 0.0, ..auto(4) })).unwrap_err();
    assert!(w.contains("plasma profile: the tab width must be a positive number"), "{w}");
    let w = cut(&params(auto(200))).unwrap_err();
    assert!(w.contains("contour C2: 200 automatic tab(s)") && w.contains("leave no cut"), "{w}");
    // A manual tab far from every contour.
    let t = SheetTabs { count: 1, width: 2.0, at: vec![Point2::new(500.0, 500.0)], ..SheetTabs::default() };
    let w = cut(&params(t)).unwrap_err();
    assert!(w.contains("tab 1 at X500.000 Y500.000 stands"), "{w}");
}

/// #4585 review: two 40 mm squares 3 mm apart. A tab on the left square
/// faces the right square, whose kerf runs through the tab's bridge to
/// the sheet: the tab holds nothing, and the cut is refused by name. The
/// same tab on the far side of the left square holds, and the cut passes.
#[test]
fn a_tab_whose_bridge_a_later_cut_crosses_is_refused_by_name() {
    let loops = vec![rect(0.0, 0.0, 40.0, 40.0), rect(43.0, 0.0, 83.0, 40.0)];
    let part = Region::new(loops.clone()).unwrap();
    let tab_at = |q: Point2| params(SheetTabs { count: 1, width: 4.0, at: vec![q], ..SheetTabs::default() });
    let w = plasma_profile_picked(&loops, &[], &part, &tab_at(Point2::new(40.0, 20.0)), &PathPicks::default())
        .map(|_| ())
        .unwrap_err()
        .to_string();
    assert!(w.contains("tab 1 holds nothing") && w.contains("cuts through its bridge"), "{w}");
    let held = plasma_profile_picked(&loops, &[], &part, &tab_at(Point2::new(0.0, 20.0)), &PathPicks::default());
    assert!(held.is_ok(), "{:?}", held.err().map(|e| e.to_string()));
}

/// #5169: the cut runs through a suppressed automatic tab, and the other
/// automatic tabs still hold the outline uncut.
#[test]
fn a_suppressed_automatic_tab_is_cut_through_and_the_others_hold() {
    let p = params(SheetTabs { suppress: vec![Point2::new(50.0, 0.0)], ..auto(4) });
    let path = cut(&p).unwrap();
    let rec = path.plasma.as_ref().unwrap();
    assert!(rec.is_sane(&path.moves));
    assert_eq!(rec.torches.iter().filter(|t| t.contour == 2).count(), 3, "three stretches of C2");
    let d = lit_gap(&path, Point2::new(50.0, 0.0));
    assert!(d < p.kerf * 0.5 + 0.01, "the suppressed tab at (50, 0) stays uncut: {d:.3} mm");
    for (x, y) in [(100.0, 30.0), (50.0, 60.0), (0.0, 30.0)] {
        let d = lit_gap(&path, Point2::new(x, y));
        assert!(d > p.kerf * 0.5 + 1.9, "the torch cuts the tab at ({x}, {y}): {d:.3} mm");
    }
    assert!(path.notes.iter().any(|n| n.contains("3 tab(s) hold 1 contour(s)")), "{:?}", path.notes);
    // A stale suppression is refused in the plasma voice, never skipped.
    let w = cut(&params(SheetTabs { suppress: vec![Point2::new(20.0, 30.0)], ..auto(4) })).unwrap_err();
    assert!(w.contains("plasma profile: suppressed tab 1 at X20.000 Y30.000 names no automatic tab"), "{w}");
}

/// #5318: a start offset of 10 mm moves each automatic tab of the
/// outline 10 mm on along the cut: the torch now cuts where the tabs
/// lay with no offset, and leaves the shifted places uncut. The count
/// of stretches stays, and an offset of 0 posts the same moves as none.
#[test]
fn a_start_offset_moves_the_uncut_tabs_of_the_posted_cut() {
    let p = params(SheetTabs { start_offset: 10.0, ..auto(4) });
    let path = cut(&p).unwrap();
    let rec = path.plasma.as_ref().unwrap();
    assert!(rec.is_sane(&path.moves));
    assert_eq!(rec.torches.iter().filter(|t| t.contour == 2).count(), 4, "four stretches of C2");
    for (x, y) in [(50.0, 0.0), (100.0, 30.0), (50.0, 60.0), (0.0, 30.0)] {
        let d = lit_gap(&path, Point2::new(x, y));
        assert!(d < p.kerf * 0.5 + 0.01, "the unshifted place ({x}, {y}) is cut now: {d:.3} mm");
    }
    for (x, y) in [(60.0, 0.0), (100.0, 40.0), (40.0, 60.0), (0.0, 20.0)] {
        let d = lit_gap(&path, Point2::new(x, y));
        assert!(d > p.kerf * 0.5 + 1.9, "the torch cuts the shifted tab at ({x}, {y}): {d:.3} mm");
    }
    let none = text::to_text(&cut(&params(auto(4))).unwrap()).unwrap();
    let zero = text::to_text(&cut(&params(SheetTabs { start_offset: 0.0, ..auto(4) })).unwrap()).unwrap();
    assert_eq!(none, zero, "an offset of 0 is the cut of before");
    assert_ne!(none, text::to_text(&path).unwrap(), "an offset of 10 moves the cut");
}
