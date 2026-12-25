//! The shared holding tabs' laws (#4585): automatic tabs by count and
//! by spacing, corner avoidance, manual tabs beside automatic ones,
//! per-contour overrides, and each refusal by name.

use super::*;
use crate::cl::ContourRole;
use crate::geo2d::{Loop, Region};
use crate::sheet::nest;
use crate::sheet::ring::kerf_ring;

const V: Voice = Voice::PLASMA;
/// The kerf radius of every test, mm.
const R: f64 = 0.5;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

/// A 100 x 60 plate with a 20 x 20 hole.
fn plate() -> Vec<Loop> {
    vec![rect(0.0, 0.0, 100.0, 60.0), rect(40.0, 20.0, 60.0, 40.0)]
}

fn auto(a: AutoTabs) -> SheetTabs {
    SheetTabs { width: 4.0, auto: Some(a), ..SheetTabs::default() }
}

/// Lay `t` on `loops`: the contours and the gaps of each.
fn laid(loops: &[Loop], t: &SheetTabs) -> Result<(Vec<Contour>, Vec<Vec<Gap>>), GenError> {
    t.door(V)?;
    let part = Region::new(loops.to_vec()).unwrap();
    let cs = nest::contours(loops, &[], &part, V)?;
    let rings: Vec<Option<Vec<Point2>>> = cs.iter().map(|c| kerf_ring(c, R, "contour", V).ok()).collect();
    let gaps = lay(t, &cs, &rings, R, &|k| format!("contour C{k}"), V)?;
    Ok((cs, gaps))
}

fn of(cs: &[Contour], gaps: &[Vec<Gap>], role: ContourRole) -> Vec<Gap> {
    let k = cs.iter().position(|c| c.role == role).unwrap();
    gaps[k].clone()
}

fn why(loops: &[Loop], t: &SheetTabs) -> String {
    laid(loops, t).unwrap_err().to_string()
}

fn near(a: Point2, x: f64, y: f64, tol: f64) -> bool {
    dist(a, Point2::new(x, y)) <= tol
}

const CORNERS: [(f64, f64); 4] = [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)];

#[test]
fn automatic_tabs_by_count_go_evenly_around_each_outer_contour_only() {
    let (cs, gaps) = laid(&plate(), &auto(AutoTabs::Count(4))).unwrap();
    let outer = of(&cs, &gaps, ContourRole::Outer);
    assert_eq!(outer.len(), 4, "{outer:?}");
    assert!(outer.iter().all(|g| g.auto), "{outer:?}");
    // From the middle of the longest edge, a quarter of the ring apart:
    // the four mid-edges of the plate, on the kerf ring.
    for (x, y) in [(50.0, -0.5), (100.5, 30.0), (50.0, 60.5), (-0.5, 30.0)] {
        assert!(outer.iter().any(|g| near(g.mid, x, y, 0.05)), "no tab at ({x}, {y}): {outer:?}");
    }
    assert!(of(&cs, &gaps, ContourRole::Inner).is_empty(), "a hole takes no automatic tab unless an override names it");
}

#[test]
fn automatic_tabs_by_spacing_lay_the_fewest_tabs_no_farther_apart() {
    // The ring is 320 mm of edges and a 0.5 mm round at each corner.
    for (spacing, want) in [(400.0, 1), (170.0, 2), (100.0, 4), (50.0, 7)] {
        let (cs, gaps) = laid(&plate(), &auto(AutoTabs::Spacing(spacing))).unwrap();
        assert_eq!(of(&cs, &gaps, ContourRole::Outer).len(), want, "a tab each {spacing} mm");
    }
}

/// #4585 review: on a 100 x 51 plate (1 mm kerf, 4 mm tabs) a tab each
/// 102 mm lays four tabs, and the slide off the corners left 104.211 mm
/// of cut between two gaps. The spacing is a bound: one more tab is laid.
#[test]
fn automatic_tabs_by_spacing_keep_each_stretch_within_the_spacing_after_the_slide() {
    let loops = vec![rect(0.0, 0.0, 100.0, 51.0)];
    let (cs, gaps) = laid(&loops, &auto(AutoTabs::Spacing(102.0))).unwrap();
    let k = cs.iter().position(|c| c.role == ContourRole::Outer).unwrap();
    let ring = kerf_ring(&cs[k], R, "contour", V).unwrap();
    let len = super::super::arclen::ArcRing::new(&ring).len;
    let longest = super::super::tabs_auto::longest_stretch(&gaps[k], &[], len);
    assert!(longest <= 102.0 + 1e-9, "the longest stretch is {longest:.3} mm: {:?}", gaps[k]);
    assert!(gaps[k].len() >= 4, "{:?}", gaps[k]);
}

#[test]
fn an_automatic_tab_slides_off_a_sharp_corner() {
    // Three tabs: a third of the ring from a long mid-edge is 3.1 mm
    // short of a corner. A 5 mm gap must keep its middle half a gap and
    // one kerf width (3.5 mm) from each corner, so that tab slides.
    let (cs, gaps) = laid(&plate(), &auto(AutoTabs::Count(3))).unwrap();
    let outer = of(&cs, &gaps, ContourRole::Outer);
    assert_eq!(outer.len(), 3);
    for g in &outer {
        for (x, y) in CORNERS {
            let d = dist(g.mid, Point2::new(x, y));
            assert!(d >= g.half + 2.0 * R - 1e-9, "{} lies {d:.3} mm from the corner ({x}, {y})", g.name());
        }
    }
    // Slid, not dropped: it stays the nearest clear place, within one
    // search step of the 3.5 mm line.
    let nearest_corner = |g: &Gap| CORNERS.iter().map(|(x, y)| dist(g.mid, Point2::new(*x, *y))).fold(f64::INFINITY, f64::min);
    assert!(outer.iter().any(|g| nearest_corner(g) < 3.5 + 0.7), "no tab stands by a corner: {outer:?}");
}

#[test]
fn automatic_tabs_keep_clear_of_a_manual_tab() {
    // The manual tab takes the first automatic tab's ideal place.
    let t = SheetTabs { count: 1, at: vec![Point2::new(50.0, 0.0)], ..auto(AutoTabs::Count(4)) };
    let (cs, gaps) = laid(&plate(), &t).unwrap();
    let outer = of(&cs, &gaps, ContourRole::Outer);
    assert_eq!(outer.len(), 5, "{outer:?}");
    assert_eq!(outer.iter().filter(|g| !g.auto).count(), 1);
    for w in outer.windows(2) {
        assert!(w[1].lo - w[0].hi >= MIN_RUN, "{} and {} overlap", w[0].name(), w[1].name());
    }
}

#[test]
fn a_tab_override_gives_one_contour_its_own_automatic_tabs() {
    // The hole takes two tabs; the outline keeps the operation's four.
    let hole = TabOverride { near: Point2::new(40.0, 30.0), auto: Some(AutoTabs::Count(2)) };
    let (cs, gaps) = laid(&plate(), &SheetTabs { overrides: vec![hole], ..auto(AutoTabs::Count(4)) }).unwrap();
    assert_eq!(of(&cs, &gaps, ContourRole::Inner).len(), 2);
    assert_eq!(of(&cs, &gaps, ContourRole::Outer).len(), 4);
    // The outline is turned off; with no other tab its ring is cut whole.
    let off = TabOverride { near: Point2::new(0.0, 30.0), auto: None };
    let (cs, gaps) = laid(&plate(), &SheetTabs { overrides: vec![off, hole], ..auto(AutoTabs::Count(4)) }).unwrap();
    assert!(of(&cs, &gaps, ContourRole::Outer).is_empty());
    assert_eq!(of(&cs, &gaps, ContourRole::Inner).len(), 2);
    // An override alone lays tabs with no operation-wide automatic tabs.
    let (cs, gaps) = laid(&plate(), &SheetTabs { width: 4.0, overrides: vec![hole], ..SheetTabs::default() }).unwrap();
    assert!(of(&cs, &gaps, ContourRole::Outer).is_empty());
    assert_eq!(of(&cs, &gaps, ContourRole::Inner).len(), 2);
}

#[test]
fn tabs_that_cannot_be_placed_are_refused_by_name() {
    let p = plate();
    let w = why(&p, &auto(AutoTabs::Count(100)));
    assert!(w.contains("100 automatic tab(s)") && w.contains("leave no cut"), "{w}");
    // A 6 x 6 part: no mid-edge is far enough from the two corners.
    let small = vec![rect(0.0, 0.0, 6.0, 6.0)];
    let w = why(&small, &auto(AutoTabs::Count(4)));
    assert!(w.contains("automatic tab 1 finds no place clear of the sharp corners"), "{w}");
    let w = why(&p, &auto(AutoTabs::Spacing(0.5)));
    assert!(w.contains("more than 256 tabs"), "{w}");
    let hole = |a| TabOverride { near: Point2::new(40.0, 30.0), auto: a };
    let w = why(&p, &SheetTabs { overrides: vec![hole(None), hole(Some(AutoTabs::Count(2)))], ..auto(AutoTabs::Count(4)) });
    assert!(w.contains("tab overrides 1 and 2 name the same contour"), "{w}");
    let far = TabOverride { near: Point2::new(500.0, 500.0), auto: None };
    let w = why(&p, &SheetTabs { overrides: vec![far], ..auto(AutoTabs::Count(4)) });
    assert!(w.contains("tab override 1 at X500.000 Y500.000 stands"), "{w}");
}

#[test]
fn the_door_refuses_the_automatic_numbers_by_name() {
    let p = plate();
    for (t, word) in [
        (auto(AutoTabs::Count(0)), "the automatic tab count must be 1 to 256"),
        (auto(AutoTabs::Count(257)), "the automatic tab count must be 1 to 256"),
        (auto(AutoTabs::Spacing(0.0)), "the automatic tab spacing must be a positive number"),
        (auto(AutoTabs::Spacing(f64::NAN)), "the automatic tab spacing must be a positive number"),
        (SheetTabs { width: 4.0, ..SheetTabs::default() }, "the tab count must be 1 to 256 (it states 0)"),
        (SheetTabs { width: 0.0, ..auto(AutoTabs::Count(2)) }, "the tab width must be a positive number"),
        (
            SheetTabs { overrides: vec![TabOverride { near: Point2::new(f64::NAN, 0.0), auto: None }], ..auto(AutoTabs::Count(2)) },
            "a tab override's position is not a finite point",
        ),
    ] {
        let w = why(&p, &t);
        assert!(w.contains("plasma profile: ") && w.contains(word), "wanted '{word}': {w}");
    }
}

#[test]
fn the_part_contour_under_a_stretch_follows_its_direction_of_travel() {
    let edge = [Point2::new(0.0, 0.0), Point2::new(10.0, 0.0), Point2::new(10.0, 10.0), Point2::new(0.0, 10.0)];
    // Along the ring from the bottom edge, round one corner, up the right.
    let run = [Point2::new(4.0, -0.5), Point2::new(10.5, 5.0)];
    let fwd = under(&edge, &run, true);
    assert_eq!(fwd.len(), 3, "{fwd:?}");
    assert!(near(fwd[0], 4.0, 0.0, 1e-9) && near(fwd[1], 10.0, 0.0, 1e-9) && near(fwd[2], 10.0, 5.0, 1e-9), "{fwd:?}");
    // Against the ring between the same two points: the other three corners.
    let back = under(&edge, &run, false);
    assert_eq!(back.len(), 5, "{back:?}");
    assert!(near(back[1], 0.0, 0.0, 1e-9) && near(back[3], 10.0, 10.0, 1e-9), "{back:?}");
}

/// #5169: a suppressed automatic tab is left out, and the other automatic
/// tabs keep the places they were laid at.
#[test]
fn a_suppressed_automatic_tab_is_left_out_and_the_others_stay_in_place() {
    let (cs, all) = laid(&plate(), &auto(AutoTabs::Count(4))).unwrap();
    let all = of(&cs, &all, ContourRole::Outer);
    let t = SheetTabs { suppress: vec![Point2::new(50.0, 0.0)], ..auto(AutoTabs::Count(4)) };
    let (cs, gaps) = laid(&plate(), &t).unwrap();
    let outer = of(&cs, &gaps, ContourRole::Outer);
    assert_eq!(outer.len(), 3, "{outer:?}");
    assert!(!outer.iter().any(|g| near(g.mid, 50.0, -0.5, 1.0)), "the suppressed tab stays: {outer:?}");
    for g in &outer {
        assert!(all.iter().any(|a| a.no == g.no && dist(a.mid, g.mid) < 1e-9), "{} moved: {outer:?}", g.name());
    }
    // A hole's override tab is suppressed the same way; the outline keeps its four.
    let hole = TabOverride { near: Point2::new(40.0, 30.0), auto: Some(AutoTabs::Count(2)) };
    let (cs, gaps) = laid(&plate(), &SheetTabs { overrides: vec![hole], ..auto(AutoTabs::Count(4)) }).unwrap();
    let first = of(&cs, &gaps, ContourRole::Inner)[0].mid;
    let t = SheetTabs { overrides: vec![hole], suppress: vec![first], ..auto(AutoTabs::Count(4)) };
    let (cs, gaps) = laid(&plate(), &t).unwrap();
    assert_eq!(of(&cs, &gaps, ContourRole::Inner).len(), 1);
    assert_eq!(of(&cs, &gaps, ContourRole::Outer).len(), 4);
    // All tabs of a contour suppressed: its ring is cut whole.
    let every: Vec<Point2> = all.iter().map(|g| g.mid).collect();
    let (cs, gaps) = laid(&plate(), &SheetTabs { suppress: every, ..auto(AutoTabs::Count(4)) }).unwrap();
    assert!(of(&cs, &gaps, ContourRole::Outer).is_empty());
}

#[test]
fn a_suppression_that_names_no_automatic_tab_is_refused_by_name() {
    let p = plate();
    let w = why(&p, &SheetTabs { suppress: vec![Point2::new(500.0, 500.0)], ..auto(AutoTabs::Count(4)) });
    assert!(w.contains("suppressed tab 1 at X500.000 Y500.000 names no automatic tab within"), "{w}");
    // A manual tab is not an automatic tab: remove its position instead.
    let manual = Point2::new(30.0, 60.0);
    let t = SheetTabs { count: 1, at: vec![manual], suppress: vec![manual], ..auto(AutoTabs::Count(2)) };
    let w = why(&p, &t);
    assert!(w.contains("suppressed tab 1 at X30.000 Y60.000 names no automatic tab"), "{w}");
    let two = vec![Point2::new(50.0, 0.0), Point2::new(50.5, 0.0)];
    let w = why(&p, &SheetTabs { suppress: two, ..auto(AutoTabs::Count(4)) });
    assert!(w.contains("suppressed tabs 1 and 2 name the same automatic tab"), "{w}");
    let mid = Point2::new(50.0, 0.0);
    for (t, word) in [
        (
            SheetTabs { count: 1, width: 4.0, at: vec![mid], suppress: vec![mid], ..SheetTabs::default() },
            "a tab is suppressed but no contour asks for automatic tabs",
        ),
        (
            SheetTabs { suppress: vec![Point2::new(f64::INFINITY, 0.0)], ..auto(AutoTabs::Count(4)) },
            "a suppressed tab's position is not a finite point",
        ),
        (SheetTabs { suppress: vec![mid; 257], ..auto(AutoTabs::Count(4)) }, "257 tabs are suppressed, more than 256"),
    ] {
        let w = why(&p, &t);
        assert!(w.contains("plasma profile: ") && w.contains(word), "wanted '{word}': {w}");
    }
}

// #5319: the tab marks and their parity with each sheet kind's cut.
#[path = "tabs_marks_tests.rs"]
mod marks;
