//! #7523: Rotary Parallel with a flat end mill or a bull nose on a turned
//! bar (R 10, a taper to R 7, R 7): every cut point rests the real cutter
//! on the part, the passes leave a cusp within the tolerance on the round
//! section, a rapid into the part is refused, and every option this slice
//! does not prove is refused by name.
//!
//! Provenance: our own fixture; the cusp of a flat on a circle between
//! two tangents is elementary geometry.

use super::*;
use crate::finishing3d::{FinishPattern, GapLink};
use crate::multiaxis::rotary_shaped_drop::tests::turned_bar;

const R: f64 = 3.0;
const TOL: f64 = 0.1;

fn axis_x() -> Axis {
    Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) }
}

fn params(climb: bool) -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Parallel,
        stepover: None,
        tool_diameter: 2.0 * R,
        tolerance: TOL,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 10.2,
        bottom_z: -10.2,
        feed: 500.0,
        plunge_feed: 100.0,
        climb,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

fn level() -> AxisControl {
    AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) }
}

const OPEN: ShapedOptions = ShapedOptions { wrap: false, leave: 0.0, avoid: false, stepdown: false, pass_lead: false };

fn cutter(corner: f64) -> ShapedCutter {
    ShapedCutter { radius: R, corner, shank_radius: R, flute_len: 20.0 }
}

fn run(bar: &[Triangle], p: &Finish3DParams, c: &AxisControl, corner: f64, o: ShapedOptions) -> Result<Toolpath, GenError> {
    rotary_parallel_shaped(bar, None, None, axis_x(), p, c, RadialHeights::NONE, (&cutter(corner), o))
}

/// The bar's radius at station `x`.
fn profile(x: f64) -> f64 {
    if x <= 20.0 {
        10.0
    } else if x <= 30.0 {
        10.0 - 0.3 * (x - 20.0)
    } else {
        7.0
    }
}

/// The largest radius of the bar under a flat face of radius `R` at station `x`.
fn under(x: f64) -> f64 {
    [x - R, x + R, 20.0f64.clamp(x - R, x + R)].into_iter().filter(|s| (0.0..=50.0).contains(s)).map(profile).fold(f64::NEG_INFINITY, f64::max)
}

fn rho(p: Point3) -> f64 {
    p.y.hypot(p.z)
}

/// Every cut point whose face lies wholly over the bar stands on the bar
/// (no deeper than the facets' own sag under the true circle) and no
/// higher than the tolerance over it; the ball's own tips stand lower on
/// the taper.
#[test]
fn a_flat_end_mill_rests_every_cut_point_on_the_turned_bar() {
    const N: usize = 128;
    let bar = turned_bar(N);
    let sag = 10.0 * (1.0 - (std::f64::consts::PI / N as f64).cos());
    for climb in [true, false] {
        let path = run(&bar, &params(climb), &level(), 0.0, OPEN).expect("a flat end mill cuts the bar");
        let mut on = 0usize;
        for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (R + 0.1..=50.0 - R - 0.1).contains(&m.to.x)) {
            let (got, want) = (rho(m.to), under(m.to.x));
            assert!(got >= want - sag - 1e-4, "a cut point inside the bar at {:?}: {got} under {want}", m.to);
            // The relink's radial lifts are feeds too; every other feed rests
            // on the bar within the tolerance (where the ball's own point
            // stands in air, the seat keeps it).
            if got < 20.0 {
                assert!(got <= want + TOL, "a cut point off the bar at {:?}: {got} over {want}", m.to);
                on += 1;
            }
        }
        assert!(on > 500, "the passes cut the bar: {on} points");
        assert!(path.notes.iter().any(|n| n.contains("cut with a flat end mill")), "{:?}", path.notes);
    }
    // The ball's own program, read as a flat tool, puts the face into the taper.
    let ball = super::super::rotary_parallel_over_stated(&bar, None, None, axis_x(), &params(true), &level(), RadialHeights::NONE).expect("ball");
    let deepest = ball
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (23.5..=26.5).contains(&m.to.x))
        .map(|m| under(m.to.x) - rho(m.to))
        .fold(0.0, f64::max);
    assert!(deepest > 0.1, "the ball's tips on the taper: {deepest}");
}

/// A bull nose is seated on its corner: no cut point inside the bar.
#[test]
fn a_bull_nose_rests_every_cut_point_on_the_turned_bar() {
    let bar = turned_bar(128);
    let path = run(&bar, &params(true), &level(), 1.0, OPEN).expect("a bull nose cuts the bar");
    let d = ShapedDrop::new(&bar, &axis_x(), &cutter(1.0)).expect("drop");
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let a = m.axis.map(p3).expect("posed");
        let lift = d.lift(m.to, a).expect("radial").unwrap_or(f64::NEG_INFINITY);
        assert!(lift <= 1e-9, "the bull nose stands {lift} inside the bar at {:?}", m.to);
    }
    assert!(path.notes.iter().any(|n| n.contains("cut with a bull-nose tool")), "{:?}", path.notes);
}

/// On the R 10 section the passes stand at azimuths whose largest gap
/// `g` leaves a flat's cusp `R(1/cos(g/2) - 1)` within the tolerance,
/// and the face reaches the tangent crossing (`R tan(g/2) <= r`).
#[test]
fn the_passes_leave_a_cusp_within_the_tolerance_on_the_round_section() {
    let bar = turned_bar(128);
    let path = run(&bar, &params(true), &level(), 0.0, OPEN).expect("cuts");
    let mut az: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (6.0..=14.0).contains(&m.to.x) && (rho(m.to) - 10.0).abs() < 0.01)
        .map(|m| m.to.z.atan2(m.to.y))
        .collect();
    az.sort_by(f64::total_cmp);
    az.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    assert!(az.len() > 20, "{az:?}");
    let wrap = std::f64::consts::TAU - (az[az.len() - 1] - az[0]);
    let gap = az.windows(2).map(|w| w[1] - w[0]).fold(wrap, f64::max);
    let cusp = 10.0 * (1.0 / (gap * 0.5).cos() - 1.0);
    assert!(cusp <= TOL, "the largest gap {gap} rad leaves a cusp of {cusp} mm");
    assert!(10.0 * (gap * 0.5).tan() <= R, "the face reaches the tangent crossing: gap {gap}");
}

/// A point in the air stays where the ball program put it: the seat
/// only ever moves a tip out.
#[test]
fn a_point_in_the_air_is_not_moved() {
    let bar = turned_bar(64);
    let ax = axis_x();
    let d = ShapedDrop::new(&bar, &ax, &cutter(0.0)).expect("drop");
    let cut = cutter(0.0);
    let seat = Seat { drop: &d, ax: &ax, r: R, budget: 0.01, cut: &cut, rho: part_rho(&bar, &ax), depth: 0.002, kind: KIND, law: None };
    let c = Point3::new(10.0, 0.0, 16.0);
    let p = seat.at(0, c).expect("over the bar");
    assert!(dist(p.tip, Point3::new(10.0, 0.0, 13.0)) < 1e-12 && !p.contact, "{p:?}");
    let low = seat.at(0, Point3::new(10.0, 0.0, 11.0)).expect("over the bar");
    assert!((low.tip.z - 10.0).abs() < 1e-9 && low.contact, "{low:?}");
}

/// A rapid that would carry the real cutter into the part is refused.
#[test]
fn a_rapid_into_the_part_is_refused_by_name() {
    let bar = turned_bar(64);
    let ax = axis_x();
    let d = ShapedDrop::new(&bar, &ax, &cutter(0.0)).expect("drop");
    let cut = cutter(0.0);
    let seat = Seat { drop: &d, ax: &ax, r: R, budget: 0.01, cut: &cut, rho: part_rho(&bar, &ax), depth: 0.002, kind: KIND, law: None };
    let mut m = Move::new(MoveKind::Rapid, Point3::new(10.0, 0.0, 25.0), Point3::new(10.0, 0.0, 9.0), None);
    m.axis = Some([0.0, 0.0, 1.0]);
    let e = seat.path(&Toolpath::new(vec![m])).expect_err("into the bar");
    assert!(e.to_string().contains("would carry the cutter into the part"), "{e}");
    m.to = Point3::new(10.0, 0.0, 10.5);
    assert!(seat.path(&Toolpath::new(vec![m])).is_ok(), "a rapid that stops over the bar is clear");
}

fn refused(e: Result<Toolpath, GenError>, what: &str) {
    let e = e.expect_err(what);
    let s = e.to_string();
    assert!(s.contains("Rotary Parallel with a flat end mill:") && s.contains(what) && s.contains("is not proved for a flat or bull-nose tool"), "{s}");
}

#[test]
fn a_part_that_is_not_round_is_refused_by_name() {
    refused(run(&turned_bar(32), &params(true), &level(), 0.0, ShapedOptions { wrap: true, ..OPEN }), "a part that is not round");
}

#[test]
fn a_stock_to_leave_is_refused_by_name() {
    refused(run(&turned_bar(32), &params(true), &level(), 0.0, ShapedOptions { leave: 0.2, ..OPEN }), "a stock to leave");
}

#[test]
fn do_not_touch_items_are_refused_by_name() {
    refused(run(&turned_bar(32), &params(true), &level(), 0.0, ShapedOptions { avoid: true, ..OPEN }), "\"Do not touch\" items");
}

/// Neither has a setting on the kind yet; the refusals stand ready for the
/// change that brings one (`operation::tool_law::shaped_options`).
#[test]
fn a_stepdown_and_a_pass_lead_are_refused_by_name() {
    refused(run(&turned_bar(32), &params(true), &level(), 0.0, ShapedOptions { stepdown: true, ..OPEN }), "a stepdown");
    refused(run(&turned_bar(32), &params(true), &level(), 0.0, ShapedOptions { pass_lead: true, ..OPEN }), "a pass lead");
}

#[test]
fn a_lead_or_lag_angle_is_refused_by_name() {
    let lead = AxisControl { lead_deg: 5.0, ..level() };
    refused(run(&turned_bar(32), &params(true), &lead, 0.0, OPEN), "a lead or lag angle");
    let lag = AxisControl { lag_deg: -3.0, ..level() };
    refused(run(&turned_bar(32), &params(true), &lag, 0.0, OPEN), "a lead or lag angle");
}

#[test]
fn picked_faces_are_refused_by_name() {
    let bar = turned_bar(32);
    let e = rotary_parallel_shaped(&bar, None, Some(&bar[..4]), axis_x(), &params(true), &level(), RadialHeights::NONE, (&cutter(0.0), OPEN));
    refused(e, "picked faces");
}

#[test]
fn a_radial_band_is_refused_by_name() {
    let bar = turned_bar(32);
    let band = RadialHeights { clearance: Some(25.0), top: Some(9.0), ..RadialHeights::NONE };
    refused(rotary_parallel_shaped(&bar, None, None, axis_x(), &params(true), &level(), band, (&cutter(0.0), OPEN)), "a radial Top or Bottom band");
}

#[test]
fn ramped_entries_are_refused_by_name() {
    let p = Finish3DParams { ramp: true, entry_ramp: true, ..params(true) };
    refused(run(&turned_bar(32), &p, &level(), 0.0, OPEN), "ramped entries");
}

#[test]
fn stock_held_past_an_end_is_refused_by_name() {
    let bar = turned_bar(32);
    let mut stock = bar.clone();
    stock.push(Triangle::new(Point3::new(80.0, 0.0, 0.0), Point3::new(80.0, 1.0, 0.0), Point3::new(80.0, 0.0, 1.0)));
    let e = rotary_parallel_shaped(&bar, Some(&stock), None, axis_x(), &params(true), &level(), RadialHeights::NONE, (&cutter(0.0), OPEN));
    refused(e, "stock that goes on past an end of the model");
}

/// A cut whose pose leans off the radial is refused: the seat stands the
/// cutter on the radial only.
#[test]
fn a_cut_pose_off_the_radial_is_refused_by_name() {
    let bar = turned_bar(64);
    let ax = axis_x();
    let d = ShapedDrop::new(&bar, &ax, &cutter(0.0)).expect("drop");
    let cut = cutter(0.0);
    let seat = Seat { drop: &d, ax: &ax, r: R, budget: 0.01, cut: &cut, rho: part_rho(&bar, &ax), depth: 0.002, kind: KIND, law: None };
    let t = 0.1f64;
    let mut m = Move::new(MoveKind::Feed, Point3::new(10.0, 0.0, 12.0), Point3::new(12.0, 0.0, 12.0), Some(500.0));
    m.axis = Some([t.sin(), 0.0, t.cos()]);
    let e = seat.path(&Toolpath::new(vec![m])).expect_err("a leaning cut");
    assert!(e.to_string().contains("a cut pose off the radial"), "{e}");
    m.axis = Some([0.0, 0.0, 1.0]);
    assert!(seat.path(&Toolpath::new(vec![m])).is_ok(), "the radial pose is seated");
}

/// Off the end of the bar the ball rolls past the axis, so its tip stands
/// behind it. The step from the seat on the end's edge to such a tip goes
/// along the tip's own radial to the seat's height, never through the bar.
#[test]
fn a_step_to_a_tip_past_the_axis_crosses_at_the_seats_height() {
    let bar = turned_bar(64);
    let ax = axis_x();
    let cut = cutter(0.0);
    let d = ShapedDrop::new(&bar, &ax, &cut).expect("drop");
    let seat = Seat { drop: &d, ax: &ax, r: R, budget: 0.01, cut: &cut, rho: part_rho(&bar, &ax), depth: 0.002, kind: KIND, law: None };
    let up = Point3::new(0.0, 1.0, 0.0);
    let at = |x: f64, y: f64, contact: bool| Pt { c: Point3::new(x, 0.02, 0.0), tip: Point3::new(x, y, 0.0), pose: up, contact };
    let mut out = Vec::new();
    seat.step(0, at(52.9, 7.0, true), at(53.1, -2.98, false), &mut out).expect("a clear step");
    assert_eq!(out.len(), 2);
    assert!((out[0].tip.x - 53.1).abs() < 1e-9 && (out[0].tip.y - 7.0).abs() < 1e-9, "{:?}", out[0].tip);
}

/// A move that turns 0.6 rad over the R 10 section is proved by samples.
/// Its chord stands deepest halfway: 0.03 mm in is proved within a depth
/// of 0.1, and 0.08 mm is not - past half the depth, what the sample
/// leaves and the way to the next one no longer fit in it.
#[test]
fn a_sampled_turn_keeps_the_sample_and_the_step_within_the_depth() {
    let bar = turned_bar(720);
    let ax = axis_x();
    let cut = cutter(0.0);
    let d = ShapedDrop::new(&bar, &ax, &cut).expect("drop");
    let seat = Seat { drop: &d, ax: &ax, r: R, budget: 0.1, cut: &cut, rho: part_rho(&bar, &ax), depth: 0.1, kind: KIND, law: None };
    let proved = |inside: f64| {
        let h = (10.0 - inside) / 0.3f64.cos();
        let end = |a: f64| {
            let pose = Point3::new(0.0, a.sin(), a.cos());
            (Point3::new(10.0, h * a.sin(), h * a.cos()), pose)
        };
        seat.march(end(-0.3), end(0.3), 0.0).expect("radial poses")
    };
    assert!(proved(0.03) && !proved(0.08));
}

/// A bull nose is proved to less at a small tolerance: 0.0005 mm deep at
/// 0.01 mm is what the verifier's reading across the corner still passes.
#[test]
fn a_bull_nose_is_proved_to_a_depth_the_verifier_passes() {
    assert_eq!(depth_of(&cutter(0.0), 0.01), DEPTH);
    assert!((depth_of(&cutter(1.0), 0.01) - 5e-4).abs() < 1e-12);
    assert_eq!(depth_of(&cutter(1.0), 0.1), DEPTH);
    assert_eq!(depth_of(&cutter(1.0), 1e-4), LEAST);
}
