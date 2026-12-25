//! The 2D Adaptive's start point (#3327): the helix goes down at the pick,
//! a pick that the plan cannot hold is refused by name, and no pick is the
//! automatic path byte for byte.
//! Provenance: independent `camcraft-motion` tests of `adaptive_pick`.
//! Gate map (#3327): covers motion::machining2d::adaptive_pick,
//! motion::machining2d::pocket_seat, motion::machining2d::adaptive_avoid.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{
    CornerRelief, PassStart, PocketParams, PocketStrategy, StartSide, pocket_started_on, pocket_started_picked_on,
};

fn poly(pts: &[(f64, f64)]) -> Loop {
    let Ok(l) = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()) else { panic!("fixture loop") };
    l
}

fn region(pts: &[(f64, f64)]) -> Region {
    let Ok(r) = Region::new(vec![poly(pts)]) else { panic!("fixture region") };
    r
}

/// The T of the #3327 finding: a bar X-50..50 Y20..50 over a stem X-15..15 Y-50..20.
fn t_pocket() -> Region {
    region(&[(-15.0, -50.0), (15.0, -50.0), (15.0, 20.0), (50.0, 20.0), (50.0, 50.0), (-50.0, 50.0), (-50.0, 20.0), (-15.0, 20.0)])
}

/// A small T for the debug lane (the full T plans in minutes in debug): a bar
/// X-25..25 Y12..30 over a stem X-9..9 Y-25..12. With D8 the tool centre
/// reaches Y16..26 on the bar. The planner's own seed there falls back to
/// the Offset rings (9 passes a level by retract hops); a pick at X12 Y21
/// is a plan that holds.
fn small_t() -> Region {
    region(&[(-9.0, -25.0), (9.0, -25.0), (9.0, 12.0), (25.0, 12.0), (25.0, 30.0), (-25.0, 30.0), (-25.0, 12.0), (-9.0, 12.0)])
}

/// D8, helix radius 3 (D6), depth 4, optimal load 0.2.
fn params(entry: Entry3D) -> PocketParams {
    PocketParams {
        tool_diameter: 8.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: Some(2.0),
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 4.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry,
        helix_radius: 3.0,
        optimal_load: 0.2,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn auto() -> StartSide {
    StartSide::default()
}

/// The first move that goes down into the cut: where the helix begins.
fn descent(t: &Toolpath) -> Point2 {
    let m = t.moves.iter().find(|m| m.to.z < m.from.z - 1e-9 && m.to.z < -1e-6).expect("a descent into the cut");
    Point2::new(m.from.x, m.from.y)
}

fn refusal(r: Result<Toolpath, camcraft_motion::machining2d::GenError>) -> String {
    r.err().map(|e| e.to_string()).expect("the pick must be refused")
}

fn helix_at_the_pick(region: &Region, pick: Point2) {
    let t = pocket_started_picked_on(region, &params(Entry3D::Helix), &[], &CornerRelief::default(), &auto(), Some(pick)).expect("the picked plan");
    // The helix begins one radius west of its centre: the pick.
    let at = descent(&t);
    assert!((at.x - (pick.x - 3.0)).abs() < 1e-3 && (at.y - pick.y).abs() < 1e-3, "the helix is centred on the pick {pick:?}: begins at {at:?}");
    // One plan from the pick: no Offset-rings fallback.
    assert!(!t.notes.iter().any(|n| n.contains("Offset rings cut")), "{:?}", t.notes);
}

#[test]
fn the_helix_goes_down_at_the_start_pick_on_a_small_t() {
    helix_at_the_pick(&small_t(), Point2::new(12.0, 21.0));
}

/// The T of the #3327 finding (#8290). With D8 and a load of 20% the HSM
/// plan of the whole T reaches 9 passes a level by retract hops, over the
/// budget of 8 (`pocket_hsm::HOP_BUDGET`, round 5): without a pick the
/// Offset rings cut it, and a pick never changes what the plan cuts. So the
/// pick at X0 Y28, the point that sees the whole T, is refused by name with
/// that reason, and gives no path - never the rings in its place, never a
/// helix somewhere else. Planning the T within the budget is #8298.
#[test]
#[ignore = "heavy lane: motion heavy: adaptive2d (minutes alone in debug, #3327)"]
fn the_pick_at_x0_y28_on_the_t_pocket_of_the_finding_is_refused_with_the_hop_budget_of_the_plan() {
    let (region, p, relief) = (t_pocket(), params(Entry3D::Helix), CornerRelief::default());
    let plain = pocket_started_on(&region, &p, &[], &relief, &auto()).expect("the automatic plan");
    let budget = "the HSM plan would reach 9 passes a level by retract hops (over 8)";
    assert!(plain.notes.iter().any(|n| n.contains(budget) && n.contains("Offset rings cut")), "{:?}", plain.notes);
    let why = refusal(pocket_started_picked_on(&region, &p, &[], &relief, &auto(), Some(Point2::new(0.0, 28.0))));
    assert!(why.contains("the start point (0.000, 28.000) cannot hold the HSM plan") && why.contains(budget), "{why}");
    assert!(why.contains("pick another place, or clear the start point"), "{why}");
}

#[test]
fn no_pick_is_the_automatic_path_byte_for_byte() {
    let region = small_t();
    let relief = CornerRelief::default();
    for entry in [Entry3D::Helix, Entry3D::Plunge, Entry3D::Ramp] {
        let p = params(entry);
        let plain = pocket_started_on(&region, &p, &[], &relief, &auto()).expect("plain");
        let none = pocket_started_picked_on(&region, &p, &[], &relief, &auto(), None).expect("no pick");
        assert_eq!(plain, none, "{entry:?}");
    }
}

#[test]
fn a_plunge_entry_dives_at_the_start_pick() {
    let mut p = params(Entry3D::Plunge);
    p.optimal_load = 0.4;
    let region = region(&[(-4.0, -12.0), (40.0, -12.0), (40.0, 28.0), (-4.0, 28.0)]);
    let mut held = 0;
    for (x, y) in [(10.0, 8.0), (18.0, 8.0), (26.0, 8.0), (18.0, 16.0)] {
        match pocket_started_picked_on(&region, &p, &[], &CornerRelief::default(), &auto(), Some(Point2::new(x, y))) {
            Ok(t) => {
                held += 1;
                let at = descent(&t);
                assert!((at.x - x).hypot(at.y - y) < 1e-3, "the dive stands at the pick ({x}, {y}): {at:?}");
            }
            Err(e) => assert!(e.to_string().contains(&format!("start point ({x:.3}, {y:.3})")), "{e}"),
        }
    }
    assert!(held > 0, "the plan holds some pick");
}

#[test]
fn a_pick_outside_the_reachable_area_is_refused_by_name() {
    let region = t_pocket();
    let relief = CornerRelief::default();
    let p = params(Entry3D::Helix);
    // Outside the part.
    let m = refusal(pocket_started_picked_on(&region, &p, &[], &relief, &auto(), Some(Point2::new(80.0, 80.0))));
    assert!(m.contains("start point (80.000, 80.000)") && m.contains("outside"), "{m}");
    // Inside the part but within a tool radius of the wall: the tool cannot stand there.
    let m = refusal(pocket_started_picked_on(&region, &p, &[], &relief, &auto(), Some(Point2::new(0.0, 49.0))));
    assert!(m.contains("start point (0.000, 49.000)") && m.contains("outside"), "{m}");
}

#[test]
fn a_helix_that_does_not_fit_at_the_pick_is_refused_never_narrowed() {
    let region = t_pocket();
    // 2 mm from the wall of the cutter-centre area (Y46): a radius 3 helix needs 3.01.
    let m = refusal(pocket_started_picked_on(&region, &params(Entry3D::Helix), &[], &CornerRelief::default(), &auto(), Some(Point2::new(0.0, 44.0))));
    assert!(m.contains("start point (0.000, 44.000)") && m.contains("room"), "{m}");
}

#[test]
fn the_ramp_entry_and_a_pass_start_side_are_refused_by_name() {
    let region = t_pocket();
    let relief = CornerRelief::default();
    let at = Some(Point2::new(0.0, 28.0));
    let m = refusal(pocket_started_picked_on(&region, &params(Entry3D::Ramp), &[], &relief, &auto(), at));
    assert!(m.contains("start point (0.000, 28.000)") && m.contains("Ramp"), "{m}");
    let side = StartSide { start: PassStart::Inside, stock: None, around_part: false };
    let m = refusal(pocket_started_picked_on(&region, &params(Entry3D::Helix), &[], &relief, &side, at));
    assert!(m.contains("Pass starts at"), "{m}");
}

