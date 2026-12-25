//! #6548: a closed 2D Contour ring steps down in place between levels (no
//! retract to the clearance plane, no rapid back over it) where the op's
//! level link is the default `Clearance` and the application asks for it
//! (`Approach::stay_down_closed`); a stated Retract link, tabs and an
//! overlap keep their own links, and an op that does not ask keeps the
//! clearance retract (every stored contour before the change).
//!
//! Gate map (#6548): covers camcraft_motion::machining2d (contour,
//! contour_stay_default, contour_link), camcraft_motion::approach.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{DEFAULT_RAMP_ANGLE, Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};
use camcraft_motion::path_picks::PathPicks;

const CLEAR: f64 = 25.0;
const EPS: f64 = 1e-6;

fn rect() -> Region {
    rectangle_at(0.0, 0.0)
}

fn rectangle_at(x: f64, y: f64) -> Region {
    let points = [(x, y), (x + 40.0, y), (x + 40.0, y + 30.0), (x, y + 30.0)]
        .map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(points.to_vec()).unwrap()]).unwrap()
}

fn bore() -> Region {
    let points = (0..64).map(|i| {
        let angle = f64::from(i) * std::f64::consts::TAU / 64.0;
        Point2::new(8.0 * angle.cos(), 8.0 * angle.sin())
    }).collect();
    Region::new(vec![Loop::new(points).unwrap()]).unwrap()
}

/// Three levels (-2, -4, -6) under Top Z 0 around a 40 x 30 part.
fn params(asks: bool) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        retract_z: 10.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            approach: Approach { stay_down_closed: asks, tool_flute: 30.0, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// Moves over the stock top between the first and the last cut: every
/// lift between levels (the entry comes before, the closing retract after).
fn lifts_between_levels(t: &Toolpath) -> usize {
    let first = t.moves.iter().position(|m| m.kind == MoveKind::Feed).expect("the contour cuts");
    let last = t.moves.iter().rposition(|m| m.kind == MoveKind::Feed).expect("the contour cuts");
    t.moves[first..last].iter().filter(|m| m.to.z > EPS).count()
}

fn cut_levels(t: &Toolpath) -> Vec<f64> {
    let mut zs: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).collect();
    zs.dedup_by(|a, b| (*a - *b).abs() < EPS);
    zs
}

#[test]
fn a_closed_ring_steps_down_in_place_between_levels() {
    let t = contour(&rect(), &params(true)).expect("closed ring, default link, stay-down asked");
    assert_eq!(cut_levels(&t), vec![-2.0, -4.0, -6.0], "every level is cut once");
    assert_eq!(lifts_between_levels(&t), 0, "no rapid over the stock between levels: {:?}", t.moves);
    let top = t.moves.iter().take_while(|m| m.kind != MoveKind::Feed).map(|m| m.to.z).fold(f64::MIN, f64::max);
    assert!(top >= CLEAR - EPS, "the first entry still comes from clearance");
    let late = t.moves.iter().skip_while(|m| m.kind != MoveKind::Feed).filter(|m| m.to.z >= CLEAR - EPS).count();
    assert!(late <= 2, "only the closing retract reaches clearance after the first cut: {late}");
    assert_eq!(t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count(), 3, "one plunge a level, onto the seam");
}

#[test]
fn an_op_that_does_not_ask_keeps_the_clearance_retract() {
    let t = contour(&rect(), &params(false)).expect("closed ring, stored link");
    assert!(lifts_between_levels(&t) >= 4, "two retracts and two rapids back over the stock: {:?}", t.moves);
}

#[test]
fn a_stated_retract_link_tabs_and_an_overlap_keep_their_own_links() {
    let mut retract = params(true);
    retract.links.level = Link::Retract;
    let t = contour(&rect(), &retract).expect("retract link");
    assert!(lifts_between_levels(&t) > 0, "a stated Retract link lifts between levels");

    let mut tabbed = params(true);
    (tabbed.tab_count, tabbed.tab_width, tabbed.tab_height) = (2, 4.0, 1.0);
    let t = contour(&rect(), &tabbed).expect("tabbed");
    assert!(lifts_between_levels(&t) > 0, "a tabbed ring keeps the clearance link");

    let mut overlap = params(true);
    overlap.links.approach.overlap = 2.0;
    let t = contour(&rect(), &overlap).expect("overlap");
    assert!(lifts_between_levels(&t) > 0, "an overlap past the seam keeps the clearance link");
}

#[test]
fn two_rings_keep_the_level_by_level_clearance_order() {
    // One ring is cut to its floor before the next under a keep-down
    // schedule; the shank and holder must not stand deep beside uncut stock.
    let two = |a: &[(f64, f64)], b: &[(f64, f64)]| {
        let lp = |pts: &[(f64, f64)]| Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap();
        Region::new(vec![lp(a), lp(b)]).unwrap()
    };
    let region = two(&[(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)], &[(100.0, 0.0), (140.0, 0.0), (140.0, 30.0), (100.0, 30.0)]);
    let asked = contour(&region, &params(true)).expect("two separate rings, stay-down asked");
    let stated = contour(&region, &params(false)).expect("two separate rings, stored link");
    assert_eq!(asked.moves, stated.moves, "two rings are cut level by level, as the stored link cuts them");
}

fn assert_keeps_clearance(region: &Region, mut p: ContourParams) {
    let arm = p.links.arm(p.entry);
    let automatic = contour(region, &p).unwrap_or_else(|err| panic!("Auto {arm:?} must generate: {err:?}"));
    p.links.approach.stay_down_closed = false;
    let clearance = contour(region, &p).unwrap_or_else(|err| panic!("Clearance {arm:?} must generate: {err:?}"));
    assert!(automatic.moves == clearance.moves, "Auto {arm:?} must keep the stated clearance moves");
}

#[test]
fn auto_link_validation_refuses_invalid_ramp_angles() {
    for angle in [0.0, -5.0, 90.0, 95.0, 269.0, f64::NAN, f64::INFINITY] {
        let raw = Links { level: Link::Auto, ramp_angle: angle, ..Links::PLANAR };
        let error = raw.validate().expect_err("the Auto command must refuse an invalid angle");
        assert!(error.contains("ramp angle"), "{error}");
    }
}

#[test]
fn invalid_runtime_auto_ramp_angles_keep_clearance() {
    // A direct generator caller can supply the internal Auto flag with
    // Clearance, so the promotion must also validate the new link.
    for angle in [269.0, 0.0, f64::NAN] {
        let mut p = params(true);
        p.links.ramp_angle = angle;
        assert_keeps_clearance(&rect(), p);
    }
}

#[test]
fn unproved_helix_and_non_center_arc_keep_clearance() {
    let region = bore();
    let mut p = params(true);
    (p.tool_diameter, p.bottom_z, p.stepdown) = (10.0, -20.0, 10.0);
    p.side = Side::Inside;
    p.links.approach.center_cutting = false;
    p.links.approach.helix_angle = 2.0;
    p.entry = Entry3D::Helix;
    assert_eq!(p.links.helix_pitch, 0.0);
    assert_keeps_clearance(&region, p.clone());

    p.links.transition = Some(Entry3D::Helix);
    p.links.helix_pitch = 10.0;
    assert_keeps_clearance(&region, p);

    let mut p = params(true);
    p.links.approach.center_cutting = false;
    // The outside entry over a clear cutter footprint lets both paths
    // generate, including an optional axial part of the arc descent.
    p.stock_footprint = Some(rectangle_at(100.0, 100.0));
    p.links.transition = Some(Entry3D::Arc);
    p.links.approach.arc_radius = 1.0;
    assert_keeps_clearance(&rect(), p);
}

#[test]
fn non_center_auto_ramps_use_at_most_the_default_angle() {
    let region = rect();
    for arm in [Entry3D::Plunge, Entry3D::Ramp] {
        let mut p = params(true);
        (p.bottom_z, p.stepdown) = (-20.0, 10.0);
        p.links.approach.center_cutting = false;
        // The initial plunge is in air. The non-center Auto selector
        // still governs descent along the ring at the next level.
        p.stock_footprint = Some(rectangle_at(100.0, 100.0));
        p.links.transition = Some(arm);
        p.links.ramp_angle = DEFAULT_RAMP_ANGLE;
        let gentle = contour(&region, &p).expect("gentle Auto ramp");

        p.links.ramp_angle = 89.0;
        let steep = contour(&region, &p).expect("Auto clamps a steep angle for a non-centre-cutting tool");
        assert_eq!(steep.moves, gentle.moves, "{arm:?} must use the gentler Auto descent");
    }
}

#[test]
fn auto_requires_flutes_to_reach_from_every_material_ceiling() {
    let region = rect();
    let mut p = params(true);
    // Exactly enough flute for the configured top. Each competing top can
    // independently make the same previously eligible descent too deep.
    p.links.approach.tool_flute = p.top_z - p.bottom_z;
    let at_limit = contour(&region, &p).expect("flutes exactly reach the bottom from the configured top");
    assert_eq!(lifts_between_levels(&at_limit), 0);

    let exact = p.links.approach.tool_flute;
    for (stock_top, material_top, tool_flute) in [
        (None, None, exact - 0.5),
        (Some(2.0), None, exact),
        (Some(-1.0), Some(2.0), exact),
        (None, Some(f64::NAN), exact),
        (None, None, f64::INFINITY),
    ] {
        let mut case = p.clone();
        case.links.approach.stock_top = stock_top;
        case.links.approach.material_top = material_top;
        case.links.approach.tool_flute = tool_flute;
        assert_keeps_clearance(&region, case);
    }
}
