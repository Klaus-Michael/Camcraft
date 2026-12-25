//! 2D Contour manual tab positions (#7882): each stated position is a
//! model-XY point; its tab is centred on the nearest closed ring, fitted by
//! the count law's bridge rules, and any position that law cannot hold is
//! refused by name - never moved, never dropped. Measured here from the
//! posted feed moves: the tabbed levels leave the stated places uncut and
//! cut everything else.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour, contour_params, contour_whole, contour_tab_at).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, GenError, Lead, Side, contour, contour_along_chain, contour_avoid, contour_whole_bodies};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};
use camcraft_motion::path_picks::{PathPick, PathPicks};

const D: f64 = 6.0;
const SIDE: f64 = 40.0;
const BOTTOM: f64 = -6.0;
const TAB_H: f64 = 2.0;
const TAB_W: f64 = 4.0;

fn square_at(x0: f64, y0: f64, side: f64) -> Loop {
    let pts = [(x0, y0), (x0 + side, y0), (x0 + side, y0 + side), (x0, y0 + side)];
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()
}

fn square() -> Region {
    Region::new(vec![square_at(0.0, 0.0, SIDE)]).unwrap()
}

fn params(count: u32, at: &[(f64, f64)]) -> ContourParams {
    ContourParams {
        tool_diameter: D,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: BOTTOM,
        stepdown: 3.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: count,
        tab_width: TAB_W,
        tab_height: TAB_H,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: Links::PLANAR,
        picks: PathPicks { start: Vec::new(), exit: Vec::new(), tabs: at.iter().map(|&(x, y)| PathPick::xy(Point2::new(x, y))).collect() },
        stock_footprint: None,
        stock_solid: None,
    }
}

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let ll = dx * dx + dy * dy;
    let t = if ll > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / ll).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

/// The chords of the feed moves that stay at height `z`.
fn chords_at(t: &Toolpath, z: f64) -> Vec<(Point2, Point2)> {
    t.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9)
        .flat_map(|m| m.chords(0.001))
        .collect()
}

/// The nearest the cut at height `z` comes to `q`.
fn reach_at(t: &Toolpath, z: f64, q: Point2) -> f64 {
    chords_at(t, z).iter().map(|&(a, b)| seg_dist(q, a, b)).fold(f64::INFINITY, f64::min)
}

fn refusal(r: Result<Toolpath, GenError>) -> String {
    match r {
        Err(GenError::Invalid(m) | GenError::At { msg: m, .. }) => m,
        other => panic!("expected a refusal by name, got {:?}", other.map(|t| t.moves.len())),
    }
}

/// The tool-centre point on the outside ring beside the wall point `q` of
/// an edge of the square.
fn beside(q: (f64, f64)) -> Point2 {
    let r = D / 2.0;
    let (x, y) = q;
    if y == SIDE {
        Point2::new(x, SIDE + r)
    } else if y == 0.0 {
        Point2::new(x, -r)
    } else if x == 0.0 {
        Point2::new(-r, y)
    } else {
        Point2::new(x + r, y)
    }
}

#[test]
fn each_stated_tab_stands_where_it_is_stated_and_nowhere_else() {
    let at = [(12.0, 0.0), (SIDE, 31.0)];
    let t = contour(&square(), &params(2, &at)).unwrap();
    // The bottom level is under the tab top: the tab windows stand there.
    let half = (TAB_W + D) / 2.0;
    for q in at {
        let gap = reach_at(&t, BOTTOM, beside(q));
        assert!(gap >= half - 1e-6, "the bottom level cuts {gap:.4} mm from the tab at {q:?}, under its half window {half}");
        // The level above the tab top cuts straight through the same place.
        assert!(reach_at(&t, -3.0, beside(q)) < 1e-6, "the untabbed level passes the tab at {q:?}");
    }
    // Where no tab is stated (the counted law would put one at the middle
    // of the top edge), the bottom level cuts.
    for q in [Point2::new(20.0, SIDE + D / 2.0), Point2::new(-D / 2.0, 20.0), Point2::new(28.0, -D / 2.0)] {
        assert!(reach_at(&t, BOTTOM, q) < 1e-6, "the bottom level leaves {q:?} uncut");
    }
}

/// The middles of the uncut stretches of the bottom level along the four
/// straight tool-centre lines, as wall points (the tab positions a user
/// would state there).
fn window_middles(t: &Toolpath) -> Vec<(f64, f64)> {
    let r = D / 2.0;
    let cut = |p: Point2| reach_at(t, BOTTOM, p) < 1e-6;
    let mut out = Vec::new();
    for edge in 0..4 {
        let at = |s: f64| match edge {
            0 => (Point2::new(s, -r), (s, 0.0)),
            1 => (Point2::new(SIDE + r, s), (SIDE, s)),
            2 => (Point2::new(s, SIDE + r), (s, SIDE)),
            _ => (Point2::new(-r, s), (0.0, s)),
        };
        let mut run: Vec<f64> = Vec::new();
        for k in 0..=4000 {
            let s = SIDE * f64::from(k) / 4000.0;
            if !cut(at(s).0) {
                run.push(s);
            } else if !run.is_empty() {
                out.push(at((run[0] + run[run.len() - 1]) / 2.0).1);
                run.clear();
            }
        }
        if !run.is_empty() {
            out.push(at((run[0] + run[run.len() - 1]) / 2.0).1);
        }
    }
    out
}

#[test]
fn stated_tabs_at_the_count_laws_own_places_cut_the_counted_path() {
    // State the four places the count law put its tabs: the windows are
    // the same, so the bottom level is the same to within the sampling.
    let counted = contour(&square(), &params(4, &[])).unwrap();
    let mids = window_middles(&counted);
    assert_eq!(mids.len(), 4, "four counted windows on the straight lines: {mids:?}");
    let stated = contour(&square(), &params(4, &mids)).unwrap();
    let again = window_middles(&stated);
    for (a, b) in mids.iter().zip(&again) {
        assert!((a.0 - b.0).abs() < 0.03 && (a.1 - b.1).abs() < 0.03, "counted {mids:?}, stated {again:?}");
    }
    for &q in &mids {
        let p = beside(q);
        let (a, b) = (reach_at(&counted, BOTTOM, p), reach_at(&stated, BOTTOM, p));
        assert!((a - b).abs() < 0.03, "the window at {q:?}: counted {a:.4}, stated {b:.4}");
    }
}

#[test]
fn a_position_off_every_ring_is_refused_by_name() {
    let m = refusal(contour(&square(), &params(2, &[(12.0, 0.0), (20.0, 20.0)])));
    assert!(m.contains("tab 2 is") && m.contains("farther than"), "{m}");
}

#[test]
fn two_overlapping_tabs_are_refused_by_name() {
    let m = refusal(contour(&square(), &params(2, &[(12.0, 0.0), (15.0, 0.0)])));
    assert!(m.contains("tab 1 and tab 2 overlap"), "{m}");
}

#[test]
fn a_count_that_is_not_the_number_of_positions_is_refused_by_name() {
    let m = refusal(contour(&square(), &params(3, &[(12.0, 0.0), (SIDE, 31.0)])));
    assert!(m.contains("the tab count is 3 but 2 tab position(s) are stated"), "{m}");
}

#[test]
fn a_tab_longer_than_its_loop_is_refused_by_name() {
    let small = Region::new(vec![square_at(0.0, 0.0, 4.0)]).unwrap();
    let p = ContourParams { tab_width: 40.0, ..params(1, &[(2.0, 0.0)]) };
    let m = refusal(contour(&small, &p));
    assert!(m.contains("tab 1: the loop is") && m.contains("no stated tab is moved or dropped"), "{m}");
}

#[test]
fn a_start_point_beside_stated_tabs_is_refused_by_name() {
    // A stated window can cover the seam, so the tabbed levels would not
    // start at the pick: refused until the cut splits there.
    let mut p = params(1, &[(20.0, 0.0)]);
    p.picks.start = vec![PathPick::xy(Point2::new(SIDE, 20.0))];
    let m = refusal(contour(&square(), &p));
    assert!(m.contains("a start point is not taken with stated tab positions yet"), "{m}");
}

#[test]
fn a_tab_where_no_level_is_under_the_tab_top_is_refused_by_name() {
    // A zero tab height puts no level under the tab top: no tab stands.
    let p = ContourParams { tab_height: 0.0, ..params(1, &[(12.0, 0.0)]) };
    let m = refusal(contour(&square(), &p));
    assert!(m.contains("tab 1: its loop is not cut under the tab top"), "{m}");
}

const BARE: &str = "has no stated tab position, and the tab count would tab it: a loop cut to the bottom would come free - state a tab position on the loop at this refusal's location";

#[test]
fn a_ring_the_count_law_would_tab_with_no_stated_tab_is_refused_by_name() {
    // A plate with a hole: one tab on the hole's ring, none on the outside.
    // The count law tabs both rings; the outside one would come free.
    let plate = Region::new(vec![square_at(0.0, 0.0, SIDE), square_at(10.0, 10.0, 20.0)]).unwrap();
    let m = refusal(contour(&plate, &params(1, &[(20.0, 10.0)])));
    assert!(m.contains("a loop cut under the tab top (Z -4.000)") && m.contains(BARE), "{m}");
    // A tab on each ring: both stand, the rest of each ring is cut.
    let t = contour(&plate, &params(2, &[(20.0, 10.0), (20.0, 0.0)])).unwrap();
    let half = (TAB_W + D) / 2.0;
    assert!(reach_at(&t, BOTTOM, Point2::new(20.0, 10.0 + D / 2.0)) >= half - 1e-6, "the hole keeps its tab");
    assert!(reach_at(&t, BOTTOM, Point2::new(20.0, -D / 2.0)) >= half - 1e-6, "the outside keeps its tab");
    assert!(reach_at(&t, BOTTOM, Point2::new(-D / 2.0, 20.0)) < 1e-6, "the outside is cut elsewhere");
}

#[test]
fn a_ring_too_short_for_any_tab_stands_whole_as_the_count_law_holds_it() {
    // A 5 mm hole cut by a 4 mm tool: its 1 mm tool-centre ring has no room
    // for a 4 mm tab and the tool, so the count law holds it whole under the
    // tab top; so does a stated contour that tabs only the outside.
    let plate = Region::new(vec![square_at(0.0, 0.0, SIDE), square_at(17.5, 17.5, 5.0)]).unwrap();
    let p = ContourParams { tool_diameter: 4.0, ..params(1, &[(20.0, 0.0)]) };
    let t = contour(&plate, &p).unwrap();
    assert!(t.notes.iter().any(|n| n.contains("no tab position is stated on a loop where no tab fits")), "{:?}", t.notes);
    assert!(reach_at(&t, BOTTOM, Point2::new(20.0, 20.0)) > 1.0, "the small hole is not cut under the tab top");
}

#[test]
fn an_exit_point_with_stated_tabs_keeps_its_refusal() {
    let mut p = params(1, &[(12.0, 0.0)]);
    p.picks.exit = vec![PathPick::xy(Point2::new(SIDE, 20.0))];
    let m = refusal(contour(&square(), &p));
    assert!(m.contains("a picked exit is not taken with tabs yet"), "{m}");
}

/// The square as a closed block from `bottom` up to Z 0.
fn block(bottom: f64) -> Vec<Triangle> {
    let c = [(0.0, 0.0), (SIDE, 0.0), (SIDE, SIDE), (0.0, SIDE)];
    let at = |k: usize, z: f64| Point3::new(c[k % 4].0, c[k % 4].1, z);
    let mut f = vec![
        Triangle::new(at(0, 0.0), at(1, 0.0), at(2, 0.0)),
        Triangle::new(at(0, 0.0), at(2, 0.0), at(3, 0.0)),
        Triangle::new(at(0, bottom), at(2, bottom), at(1, bottom)),
        Triangle::new(at(0, bottom), at(3, bottom), at(2, bottom)),
    ];
    for k in 0..4 {
        f.push(Triangle::new(at(k, bottom), at(k + 1, bottom), at(k + 1, 0.0)));
        f.push(Triangle::new(at(k, bottom), at(k + 1, 0.0), at(k, 0.0)));
    }
    f
}

#[test]
fn the_whole_model_contour_takes_stated_tabs_and_refuses_a_stray_one() {
    let part = block(BOTTOM - 1.0);
    let t = contour_whole_bodies(&square(), &part, &[], &params(1, &[(12.0, 0.0)])).unwrap();
    assert!(reach_at(&t, BOTTOM, beside((12.0, 0.0))) >= (TAB_W + D) / 2.0 - 1e-6, "the whole-model ring keeps the tab");
    assert!(reach_at(&t, BOTTOM, beside((28.0, 0.0))) < 1e-6);
    let m = refusal(contour_whole_bodies(&square(), &part, &[], &params(1, &[(80.0, 80.0)])));
    assert!(m.contains("tab 1 is"), "{m}");
}

/// An axis-aligned closed box from `z0` up to `z1`.
fn boxed(x0: f64, y0: f64, x1: f64, y1: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let c = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    let at = |k: usize, z: f64| Point3::new(c[k % 4].0, c[k % 4].1, z);
    let mut f = vec![
        Triangle::new(at(0, z1), at(1, z1), at(2, z1)),
        Triangle::new(at(0, z1), at(2, z1), at(3, z1)),
        Triangle::new(at(0, z0), at(2, z0), at(1, z0)),
        Triangle::new(at(0, z0), at(3, z0), at(2, z0)),
    ];
    for k in 0..4 {
        f.push(Triangle::new(at(k, z0), at(k + 1, z0), at(k + 1, z1)));
        f.push(Triangle::new(at(k, z0), at(k + 1, z1), at(k, z1)));
    }
    f
}

/// The review's probe of #7956: a 40 x 20 block on a plate 20 mm wider
/// each way (shoulder at Z -7, bottom at Z -8, tab 2.5 mm tall). The plate
/// ring holds the part.
fn shoulder() -> (Region, Vec<Triangle>, ContourParams) {
    let mut part = boxed(0.0, 0.0, 40.0, 20.0, -7.0, 0.0);
    part.extend(boxed(-20.0, -20.0, 60.0, 40.0, -8.0, -7.0));
    // The outline the user picks is the block's; the bands come from the model.
    let block = [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)];
    let outline = Region::new(vec![Loop::new(block.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap();
    let p = ContourParams { bottom_z: -8.0, tab_height: 2.5, ..params(1, &[(20.0, 0.0)]) };
    (outline, part, p)
}

#[test]
fn a_whole_model_tab_on_the_block_alone_leaves_the_plate_ring_refused_by_name() {
    let (outline, part, p) = shoulder();
    let e = contour_whole_bodies(&outline, &part, &[], &p).map(|t| t.moves.len()).expect_err("refused");
    // Located on the plate ring (the outer one, 3 mm off the plate's walls)
    // at the tab top; the words name no point of the generation frame.
    let at = e.location().expect("a located refusal");
    let off = (at.x.clamp(-20.0, 60.0) - at.x).hypot(at.y.clamp(-20.0, 40.0) - at.y);
    assert!((off - D / 2.0).abs() < 1e-3 && (at.z + 5.5).abs() < 1e-9, "{at:?} is {off} mm off the plate");
    let m = e.to_string();
    assert!(m.contains(BARE) && !m.contains("loop through ("), "{m}");
    // A tab on the plate alone is refused too: the block's band is cut
    // under the tab top above the shoulder, and the tab count tabs it.
    let plate_only = ContourParams { picks: PathPicks { tabs: vec![PathPick::xy(Point2::new(20.0, -20.0))], ..PathPicks::default() }, ..p.clone() };
    assert!(refusal(contour_whole_bodies(&outline, &part, &[], &plate_only)).contains(BARE));
    // The count law tabs the plate ring: it keeps the part.
    assert!(contour_whole_bodies(&outline, &part, &[], &ContourParams { picks: PathPicks::default(), tab_count: 2, ..p }).is_ok());
}

#[test]
fn a_whole_model_tab_on_each_ring_stands_at_full_height() {
    let (outline, part, p) = shoulder();
    let p = ContourParams { tab_count: 2, picks: PathPicks { tabs: vec![PathPick::xy(Point2::new(20.0, 0.0)), PathPick::xy(Point2::new(20.0, -20.0))], ..PathPicks::default() }, ..p };
    let t = contour_whole_bodies(&outline, &part, &[], &p).unwrap();
    let top = p.bottom_z + p.tab_height;
    let mut zs: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z && m.from.z < top).map(|m| m.from.z).collect();
    zs.sort_by(f64::total_cmp);
    zs.dedup();
    assert!(zs.first().is_some_and(|&z| (z + 8.0).abs() < 1e-9), "the plate is cut to its bottom: {zs:?}");
    let half = (TAB_W + D) / 2.0;
    for &z in &zs {
        let plate_tab = reach_at(&t, z, Point2::new(20.0, -20.0 - D / 2.0));
        assert!(plate_tab >= half - 1e-6, "Z {z}: the plate's tab is cut {plate_tab:.4} mm off, under {half}");
    }
    assert!(reach_at(&t, -8.0, Point2::new(-20.0 - D / 2.0, 10.0)) < 1e-6, "the plate ring is cut away from its tab");
}

#[test]
fn stated_tabs_on_an_open_run_or_beside_do_not_touch_are_refused_by_name() {
    // Slice 1 places stated tabs on closed rings only: an open run holds
    // nothing between passes, and the 'Do not touch' planner is slice 2.
    let run = [Point2::new(0.0, 0.0), Point2::new(SIDE, 0.0)];
    let m = refusal(contour_along_chain(&run, &params(1, &[(12.0, 0.0)])));
    assert!(m.contains("stated tab positions are not taken on an open run"), "{m}");
    let geom = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 8.0, shank_radius: 5.5, shank_len: 10.0, holder_radius: 14.0, holder_len: 20.0 };
    let pin = AvoidItem { label: "pin".into(), tris: block(-1.0), edges: vec![] };
    let spec = AvoidSpec { items: vec![pin], cutter: Cutter::flat(&geom), clearance: 1.0 };
    let m = refusal(contour_avoid(&square(), &params(1, &[(12.0, 0.0)]), &spec));
    assert!(m.contains("stated tab positions are not taken beside 'Do not touch' items"), "{m}");
    // The count law keeps its paths there.
    assert!(contour_along_chain(&run, &params(1, &[])).is_ok());
}

#[test]
fn two_tabs_that_grow_into_one_at_a_reflex_corner_are_refused_by_name() {
    // An L: 40 x 40 less its top-right 20 x 20 quarter, the reflex corner
    // at (20, 20). Two tabs 8 mm each side of it start apart, but the
    // bridge grows both windows round the corner until they meet.
    let pts = [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (20.0, 20.0), (20.0, 40.0), (0.0, 40.0)];
    let l = Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap();
    let m = refusal(contour(&l, &params(2, &[(28.0, 20.0), (20.0, 28.0)])));
    assert!(m.contains("tab 1 and tab 2 grow into one tab"), "{m}");
    // 10 mm each side they stay two tabs; one tab in the corner widens alone.
    assert!(contour(&l, &params(2, &[(30.0, 20.0), (20.0, 30.0)])).is_ok());
    assert!(contour(&l, &params(1, &[(24.0, 20.0)])).is_ok());
}
