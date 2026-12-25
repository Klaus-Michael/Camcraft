//! #5653 review: a 2D Contour's tab note is read from what its closed rings cut, not from the loops picked. A ring
//! skipped as blocked by "Do not touch", or a picked ring that stops on its own floor above the tab top, cuts no
//! tab: the path names none, and says that none is cut. Bottom Z stands 1 mm under the stock's bottom (Z 0), where
//! a path with tabs puts each tab's top at Z1 (`tab_stock::note`). A ring whose tabs fill it is held whole under the
//! tab top: that is a hold, and no note says that none is cut.
//!
//! Provenance: the review's probe on `contour_finish`'s block (a 20 x 20 blind hole, floor Z10) and a made-up
//! protected box; no vendor material consulted.
//!
//! Gate map: covers app::operation (generate, tab_stock), motion::machining2d (the held loop's note).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube, feature};
use camcraft_app::machining2d::{Side, TAB_LEAD_OUT, TABS_HELD_NOTE};
use camcraft_app::model;
use camcraft_app::operation::{self, DoNotTouch, FeatureSel, GeoSel, Height, OpParams, SrcRef};
use flecs_ecs::prelude::World;

use super::contour_finish::{contour, hole, op, world};

/// A path with tabs under the stock's bottom says where their tops are; a path with none says so.
const TAB_TOP: &str = "each tab's top is at";
const NONE_CUT: &str = "tabs: none are cut";

/// The block's north top edge (Y 20, Z 20): an open run, cut on its air side, clear of the box.
fn north_edge(world: &World) -> GeoSel {
    let e = model::find_by_name(world, "part").expect("model");
    let f = model::features_of(world, &e).expect("features");
    let on = |q: &[f64; 3]| (q[1] - 20.0).abs() < 1e-9 && (q[2] - 20.0).abs() < 1e-9;
    let c = feature::chains(&f)
        .into_iter()
        .find(|c| !c.closed && feature::chain_points(&f, c).iter().all(on))
        .expect("the north top edge is its own open chain");
    GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) }
}

/// The D10 contour of the hole's ring and/or the north edge, four tabs 5 wide and 1 high, down to `bottom`. With
/// `guard`, a box from (-12, -12, -2) to (12, 12, 20) is "Do not touch" at 0.5: it blocks the ring at every level.
fn cut(ring: bool, edge: bool, bottom: f64, guard: bool) -> Toolpath {
    let (world, mut h) = world();
    let mut picks = Vec::new();
    if ring {
        let SrcRef::Selection(floor) = hole(&world) else { unreachable!("the hole's floor face is a selection") };
        picks.extend(floor);
    }
    if edge {
        picks.push(north_edge(&world));
    }
    let mut params = contour(None, None, 4);
    if let OpParams::Contour { bottom_z, .. } = &mut params {
        *bottom_z = Height::fixed(bottom);
    }
    let mut o = op(SrcRef::Selection(picks), params);
    if guard {
        let guard = cube(Point3::new(-12.0, -12.0, -2.0), Point3::new(12.0, 12.0, 20.0));
        h.execute(&world, ImportModel::from_mesh("guard", guard));
        let g = model::find_by_name(&world, "guard").expect("guard");
        let face = |id| GeoSel { entity: "guard".into(), feature: FeatureSel::Face(id) };
        let picks = model::features_of(&world, &g).expect("guard faces").faces.iter().map(|f| face(f.id)).collect();
        o.area.do_not_touch = DoNotTouch { clearance: 0.5, picks };
    }
    let (t, warns) = operation::generate(&world, &o, "").expect("the contour generates");
    assert!(warns.is_empty(), "{warns:?}\n{:?}", t.notes);
    t
}

fn feeds(t: &Toolpath) -> Vec<(Point3, Point3)> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| (m.from, m.to)).collect()
}

fn says(t: &Toolpath, what: &str) -> bool {
    t.notes.iter().any(|n| n.contains(what))
}

/// The review's probe: the ring is skipped as blocked on every level and the open run is cut. The path is the run's
/// alone, it says the ring was skipped, and it names no tab.
#[test]
fn a_ring_skipped_as_blocked_cuts_no_tab_and_the_path_says_so() {
    let t = cut(true, true, -1.0, true);
    assert!(says(&t, "skipped closed selection ring(s) blocked on every level"), "{:?}", t.notes);
    assert_eq!(feeds(&t), feeds(&cut(false, true, -1.0, true)), "the open run's cut alone");
    assert!(!says(&t, TAB_TOP), "{:?}", t.notes);
    assert!(t.notes.iter().any(|n| n.starts_with(NONE_CUT) && n.contains("Tab count 4")), "{:?}", t.notes);
}

/// A pick of an open run alone cuts no tab: no tab note, and the path says so.
#[test]
fn a_pick_of_an_open_run_alone_cuts_no_tab() {
    let t = cut(false, true, -1.0, false);
    assert!(!feeds(&t).is_empty(), "the run is cut");
    assert!(!says(&t, TAB_TOP), "{:?}", t.notes);
    assert!(says(&t, NONE_CUT), "{:?}", t.notes);
}

/// The hole's ring is cut only down to its own floor, Z10: no level of it is under the tab top, Z1, so it carries
/// no tab and the path names none.
#[test]
fn a_picked_ring_that_stops_on_its_floor_above_the_tab_top_cuts_no_tab() {
    let t = cut(true, false, -1.0, false);
    let low = feeds(&t).iter().map(|(a, b)| a.z.min(b.z)).fold(f64::INFINITY, f64::min);
    assert!(low.is_finite() && low >= 10.0 - 1e-6, "the ring is cut down to its floor and no further: Z{low}");
    assert!(!says(&t, TAB_TOP), "{:?}", t.notes);
    assert!(says(&t, NONE_CUT), "{:?}", t.notes);
}

/// The hole's ring down to Bottom Z 12: four windows of 5 + D10 fill its 40 mm loop, so the kernel holds the ring
/// whole under the tab top, Z13, and says so. That is a hold, not a missing tab: no note says that none is cut.
#[test]
fn a_ring_its_tabs_fill_is_held_whole_and_no_note_says_none_are_cut() {
    let t = cut(true, false, 12.0, false);
    assert!(t.notes.iter().any(|n| n.starts_with("tabs:") && n.ends_with(TABS_HELD_NOTE)), "{:?}", t.notes);
    assert!(feeds(&t).iter().all(|(a, b)| a.z.max(b.z) >= 13.0 - 1e-6), "nothing is cut under the tab top");
    assert!(!says(&t, NONE_CUT), "{:?}", t.notes);
}

/// The control: the block's outline, picked by its bottom face and cut from the outside down to Bottom Z 12. Its four
/// tabs fit, and its last level, under the tab top Z13, is cut between them. No note says that a tab is raised or that
/// none is cut: Bottom Z is over the stock's bottom, and the tabs are cut. The one tab note is that of #8369: the
/// tabbed level has no lead-out.
#[test]
fn a_picked_outline_cut_under_the_tab_top_carries_its_tabs() {
    let (world, _h) = world();
    let e = model::find_by_name(&world, "part").expect("model");
    let f = model::features_of(&world, &e).expect("features");
    // A face's normal does not follow its winding (`feature::Face`): the bottom is the level face at Z0.
    let bottom = f
        .faces
        .iter()
        .find(|face| face.normal[2].abs() > 0.99 && face.offset.abs() < 1e-6)
        .expect("the block's bottom face");
    let pick = GeoSel { entity: "part".into(), feature: FeatureSel::Face(bottom.id) };
    let mut params = contour(None, None, 4);
    if let OpParams::Contour { bottom_z, side, .. } = &mut params {
        *bottom_z = Height::fixed(12.0);
        *side = Side::Outside;
    }
    let o = op(SrcRef::Selection(vec![pick]), params);
    let (t, warns) = operation::generate(&world, &o, "").expect("the contour generates");
    assert!(warns.is_empty(), "{warns:?}\n{:?}", t.notes);
    assert!(feeds(&t).iter().any(|(a, b)| a.z.max(b.z) < 13.0 - 1e-6), "a cut under the tab top");
    let tabs: Vec<&String> = t.notes.iter().filter(|n| n.starts_with("tabs:")).collect();
    assert_eq!(tabs, [TAB_LEAD_OUT], "{:?}", t.notes);
}
