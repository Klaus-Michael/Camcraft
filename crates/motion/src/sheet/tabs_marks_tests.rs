//! #5319: the tab marks are the gaps the generator lays - the hit test
//! finds the nearest automatic tab within reach and nothing past it,
//! and for each sheet kind (plasma, waterjet, laser through its sheet
//! params) the marks match the generated cut: as many as its note says,
//! and each one in an uncut gap of the outline's kerf ring.

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::sheet::laws::pt_seg;
use crate::sheet::nest::{self, Contour};
use crate::sheet::ring::{dist, kerf_ring};
use crate::sheet::tabs::{self, AutoTabs, Gap, SheetTabs};
use crate::sheet::tabs_marks::{hit, marks, TabMark};
use crate::sheet::Voice;

const V: Voice = Voice::PLASMA;
const KERF: f64 = 1.0;
const WIDTH: f64 = 4.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

/// A 100 x 60 plate with a 20 x 20 hole: four automatic tabs at the
/// outline's mid-edges and one manual tab on its bottom edge, every one
/// on a straight edge clear of the corners.
fn plate() -> (Vec<Loop>, Region) {
    let loops = vec![rect(0.0, 0.0, 100.0, 60.0), rect(40.0, 20.0, 60.0, 40.0)];
    let part = Region::new(loops.clone()).unwrap();
    (loops, part)
}

fn tabs() -> SheetTabs {
    SheetTabs { count: 1, width: WIDTH, at: vec![Point2::new(22.0, 0.0)], auto: Some(AutoTabs::Count(4)), ..SheetTabs::default() }
}

/// The contours, the cut order and the gaps that `tabs::lay` lays.
fn laid(t: &SheetTabs) -> (Vec<Contour>, Vec<usize>, Vec<Vec<Gap>>) {
    let (loops, part) = plate();
    let cs = nest::contours(&loops, &[], &part, V).unwrap();
    let order = nest::cut_order(&cs);
    let rings: Vec<_> = cs.iter().map(|c| Some(kerf_ring(c, KERF * 0.5, "c", V).unwrap())).collect();
    let gaps = tabs::lay(t, &cs, &rings, KERF * 0.5, &|k| format!("contour C{k}"), V).unwrap();
    (cs, order, gaps)
}

#[test]
fn marks_are_the_laid_gaps_and_hit_finds_the_nearest_automatic_tab_within_reach() {
    let t = tabs();
    let (cs, order, gaps) = laid(&t);
    let m = marks(&t, &cs, &order, KERF, V).unwrap();
    let all: Vec<Gap> = gaps.iter().flatten().copied().collect();
    assert_eq!(m.len(), 5, "{m:?}");
    assert_eq!(m.iter().filter(|k| k.auto).count(), 4, "four automatic tabs on the outline only");
    for k in &m {
        assert!(all.iter().any(|g| g.auto == k.auto && g.no == k.no && dist(g.mid, k.at) < 1e-12), "{k:?} is a laid gap");
    }
    // A suppression at a mark takes out exactly that tab.
    let gone = m.iter().copied().find(|k| k.auto).unwrap();
    let less = marks(&SheetTabs { suppress: vec![gone.at], ..t.clone() }, &cs, &order, KERF, V).unwrap();
    assert_eq!(less.len(), 4);
    assert!(less.iter().all(|k| dist(k.at, gone.at) > 1.0), "{less:?}");
    // The hit test: the nearest automatic mark in reach, none past it.
    let half = WIDTH * 0.5 + KERF * 0.5;
    let near = Point2::new(gone.at.x + 0.9 * half, gone.at.y);
    let i = hit(&m, Point2::new(gone.at.x, gone.at.y + 0.9 * half), half, true).unwrap();
    assert_eq!(m[i], gone);
    assert!(hit(&m, near, half, true).is_some_and(|i| m[i] == gone));
    assert_eq!(hit(&m, Point2::new(gone.at.x + 1.1 * half, gone.at.y + 0.0), half, true).map(|i| m[i]).filter(|k| *k == gone), None);
    assert_eq!(hit(&m, Point2::new(gone.at.x, gone.at.y + 1.1 * half), half, true), None, "past the reach is no hit");
    let manual = m.iter().copied().find(|k| !k.auto).unwrap();
    assert_eq!(hit(&m, manual.at, half, true), None, "a manual tab is no automatic hit");
    assert!(hit(&m, manual.at, half, false).is_some_and(|i| m[i] == manual));
    assert_eq!(hit(&m, Point2::new(f64::NAN, 0.0), half, false), None);
    assert_eq!(hit(&m, gone.at, f64::NAN, false), None);
}

/// The number before " tab(s)" in the note that `starts`.
fn noted_tabs(path: &Toolpath, starts: &str) -> usize {
    let note = path.notes.iter().find(|n| n.starts_with(starts) && n.contains(" tab(s)")).unwrap_or_else(|| panic!("{:?}", path.notes));
    let head = &note[..note.find(" tab(s)").unwrap()];
    let digits: String = head.chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    digits.parse().unwrap()
}

/// Every mark stands in an uncut gap of the outline: no feed chord that
/// rides the outline's kerf ring (both ends on it - leads leave the
/// ring, other contours lie apart) comes within 0.9 of a half gap of
/// it. The tabs all sit on straight edges, so the chord distance is the
/// distance along the ring.
fn marks_sit_in_uncut_gaps(path: &Toolpath, m: &[TabMark], kerf: f64) {
    let (loops, part) = plate();
    let cs = nest::contours(&loops, &[], &part, V).unwrap();
    let outer = cs.iter().find(|c| c.role == crate::cl::ContourRole::Outer).unwrap();
    let ring = kerf_ring(outer, kerf * 0.5, "c", V).unwrap();
    let on_ring = |p: Point2| (0..ring.len()).any(|i| pt_seg(p, ring[i], ring[(i + 1) % ring.len()]) < 1e-6);
    let half = WIDTH * 0.5 + kerf * 0.5;
    let rides: Vec<_> = path
        .moves
        .iter()
        .filter(|mv| mv.kind == MoveKind::Feed)
        .flat_map(|mv| mv.chords(1e-3))
        .filter(|(a, b)| on_ring(*a) && on_ring(*b))
        .collect();
    assert!(rides.len() > 4, "the outline is cut along its kerf ring");
    for k in m.iter().filter(|k| k.contour == cs.len() - 1) {
        let d = rides.iter().map(|(a, b)| pt_seg(k.at, *a, *b)).fold(f64::INFINITY, f64::min);
        assert!(d >= 0.9 * half, "{k:?} is cut over ({d:.3} mm from a ring chord)");
    }
}

fn torch() -> crate::plasma::PlasmaParams {
    use crate::plasma::*;
    PlasmaParams {
        kerf: KERF,
        control_comp: false,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: SMALL_HOLE_DIA,
        small_hole_feed: SMALL_HOLE_FEED,
        overburn: 0.0,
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
        tabs: Some(tabs()),
        leads: LeadPlan::default(),
        finish: Default::default(),
    }
}

#[test]
fn plasma_marks_match_the_generated_cut() {
    use crate::plasma::*;
    let p = torch();
    let (loops, part) = plate();
    let m = plasma_tab_marks(&loops, &[], &[], &part, &p).unwrap();
    let path = plasma_profile(&loops, &[], &part, &p).unwrap();
    assert_eq!(m.len(), 5, "{m:?}");
    assert_eq!(noted_tabs(&path, "plasma: "), m.len(), "{:?}", path.notes);
    marks_sit_in_uncut_gaps(&path, &m, KERF);
}

fn jet() -> crate::waterjet::WaterjetParams {
    use crate::waterjet::*;
    WaterjetParams {
        kerf: KERF,
        control_comp: false,
        reversed: false,
        lead_shape: LeadShape::Arc,
        lead_in: 3.0,
        lead_out: 2.0,
        open_side: OpenSide::Center,
        tabs: Some(tabs()),
        pierce_time: 1.5,
        abrasive_delay: 0.5,
        linearize: None,
        feed: 300.0,
        clearance_z: 10.0,
        cut_z: 0.0,
        model_excess: 0.0,
        voice: Voice::WATERJET,
        finish: Default::default(),
        leads: Default::default(),
    }
}

#[test]
fn waterjet_marks_match_the_generated_cut() {
    let (loops, part) = plate();
    let p = jet();
    let m = crate::waterjet::waterjet_tab_marks(&loops, &[], &part, &p).unwrap();
    let path = crate::waterjet::waterjet_profile(&loops, &[], &part, &p).unwrap();
    assert_eq!(m.len(), 5, "{m:?}");
    assert_eq!(noted_tabs(&path, "waterjet: "), m.len(), "{:?}", path.notes);
    marks_sit_in_uncut_gaps(&path, &m, KERF);
}

#[test]
fn laser_marks_match_the_generated_cut() {
    use crate::laser::*;
    let j = jet();
    let p = LaserParams {
        kerf: KERF,
        control_comp: false,
        reversed: false,
        lead_shape: LeadShape::Arc,
        lead_in: 2.0,
        lead_out: 1.0,
        open_side: OpenSide::Center,
        tabs: j.tabs.clone(),
        power: 80.0,
        pierce_time: 0.3,
        linearize: None,
        feed: 1500.0,
        clearance_z: 5.0,
        cut_z: 0.0,
        model_excess: 0.0,
        finish: Default::default(),
        leads: Default::default(),
    };
    let (loops, part) = plate();
    let m = crate::waterjet::waterjet_tab_marks(&loops, &[], &part, &p.as_sheet()).unwrap();
    let path = laser_profile(&loops, &[], &part, &p).unwrap();
    assert_eq!(m.len(), 5, "{m:?}");
    assert_eq!(noted_tabs(&path, "laser: "), m.len(), "{:?}", path.notes);
    marks_sit_in_uncut_gaps(&path, &m, KERF);
}

/// The plate with two holes side by side and a manual tab on each hole:
/// the automatic order cuts the left hole first, the manual sequence
/// `[3, 2, 1]` the right one.
fn two_holes() -> (Vec<Loop>, Region, SheetTabs) {
    let loops = vec![rect(0.0, 0.0, 100.0, 60.0), rect(10.0, 20.0, 30.0, 40.0), rect(70.0, 20.0, 90.0, 40.0)];
    let part = Region::new(loops.clone()).unwrap();
    let t = SheetTabs { count: 2, at: vec![Point2::new(20.0, 20.0), Point2::new(80.0, 20.0)], ..tabs() };
    (loops, part, t)
}

/// The marks follow the cut sequence of `path`: it cuts the contours in
/// `manual` (contour numbers from 1, other than the automatic order),
/// and each mark's contour number is the place in that sequence of the
/// contour whose kerf ring it stands on.
fn marks_follow_the_cut(path: &Toolpath, m: &[TabMark], loops: &[Loop], part: &Region, manual: &[usize]) {
    let cs = nest::contours(loops, &[], part, V).unwrap();
    let manual: Vec<usize> = manual.iter().map(|n| n - 1).collect();
    assert_ne!(nest::cut_order(&cs), manual, "the manual sequence differs from the automatic order");
    // The contours in the order the cut visits them: each by the first
    // feed chord that rides its kerf ring.
    let rings: Vec<_> = cs.iter().map(|c| kerf_ring(c, KERF * 0.5, "c", V).unwrap()).collect();
    let on = |r: &[Point2], q: Point2| (0..r.len()).any(|i| pt_seg(q, r[i], r[(i + 1) % r.len()]) < 1e-6);
    let chords: Vec<_> = path.moves.iter().filter(|mv| mv.kind == MoveKind::Feed).flat_map(|mv| mv.chords(1e-3)).collect();
    let first = |k: usize| chords.iter().position(|(a, b)| on(&rings[k], *a) && on(&rings[k], *b)).unwrap();
    let mut visited: Vec<usize> = (0..cs.len()).collect();
    visited.sort_by_key(|&k| first(k));
    assert_eq!(visited, manual, "the cut follows the manual sequence");
    assert_eq!(m.len(), 6, "{m:?}");
    for k in m {
        let ring = (0..cs.len()).find(|&c| on(&rings[c], k.at)).unwrap();
        assert_eq!(visited[k.contour], ring, "{k:?}: its contour number is the cut's C{}", k.contour);
    }
}

#[test]
fn waterjet_marks_follow_the_manual_cut_sequence_of_the_generated_cut() {
    let (loops, part, t) = two_holes();
    let mut p = jet();
    p.tabs = Some(t);
    p.leads.order = vec![3, 2, 1];
    let m = crate::waterjet::waterjet_tab_marks(&loops, &[], &part, &p).unwrap();
    let path = crate::waterjet::waterjet_profile(&loops, &[], &part, &p).unwrap();
    assert_eq!(noted_tabs(&path, "waterjet: "), m.len(), "{:?}", path.notes);
    marks_follow_the_cut(&path, &m, &loops, &part, &p.leads.order);
}

#[test]
fn plasma_marks_follow_the_manual_cut_sequence_of_the_generated_cut() {
    use crate::plasma::*;
    let (loops, part, t) = two_holes();
    let mut p = torch();
    p.tabs = Some(t);
    p.small_hole_dia = 5.0;
    p.leads.order = vec![3, 2, 1];
    let m = plasma_tab_marks(&loops, &[], &[], &part, &p).unwrap();
    let path = plasma_profile(&loops, &[], &part, &p).unwrap();
    assert_eq!(noted_tabs(&path, "plasma: "), m.len(), "{:?}", path.notes);
    marks_follow_the_cut(&path, &m, &loops, &part, &p.leads.order);
}

#[test]
fn marks_refuse_a_kerf_that_is_not_a_positive_number_by_name() {
    let t = tabs();
    let (cs, order, _) = laid(&t);
    for kerf in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let e = marks(&t, &cs, &order, kerf, V).unwrap_err();
        assert!(format!("{e}").contains("the kerf must be a positive number"), "kerf {kerf}: {e}");
    }
}
