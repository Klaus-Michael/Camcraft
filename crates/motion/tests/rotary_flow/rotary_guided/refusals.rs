//! Every refusal of Rotary Guided (#6461), each by its own words: the
//! guides, the lead and agreement limits, the tool and numbers the
//! shared Rotary Flow checks read in this kind's name, the station
//! grid's cap, the pass cap,
//! the equator contact, the station refusals (the ball across the
//! axis, a blocked push-out, a shift beside the part, air inside a
//! span, a wall across the passes), and the tilted pose.
//!
//! Provenance: our own fixtures (keyways, collars and parted bars
//! built from plane geometry); nothing of vendor binaries.

use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{AxisControl, rotary_guided};
use camcraft_motion::tools::ToolKind;

use super::parts::*;

/// The advice of both guide-shape refusals (#7308), word for word.
const ALONG: &str = "an edge that runs along the part in the pass direction, not an end loop or rim";

fn straight(v0: f64, v1: f64) -> Vec<Point3> {
    vec![gp(12.0, 0.3, v0), gp(12.0, 0.3, v1)]
}

#[test]
fn no_guide_is_refused() {
    let tool = ball(4.0);
    let e = refusal(&[], &cylinder(), &params(&tool, None));
    assert!(e.contains("Rotary Guided needs at least one picked guide chain; got 0"), "{e}");
}

#[test]
fn a_guide_on_the_axis_line_is_refused() {
    let tool = ball(4.0);
    let g = vec![gp(12.0, 0.0, 2.0), p3(0.0, 0.0, 20.0), gp(12.0, 0.0, 38.0)];
    let e = refusal(&[g], &cylinder(), &params(&tool, None));
    assert!(e.contains("Rotary Guided: guide chain 1 point 2 stands on the rotation axis line"), "{e}");
}

#[test]
fn a_guide_shorter_than_a_ball_diameter_along_the_axis_is_refused() {
    let tool = ball(4.0);
    let e = refusal(&[straight(10.0, 13.0)], &cylinder(), &params(&tool, None));
    assert!(e.contains("guide chain 1 spans 3.000 mm along the axis, less than one ball diameter (4.000 mm)"), "{e}");
    assert!(e.ends_with(&format!("; pick a longer guide: {ALONG}")), "{e}");
}

#[test]
fn a_guide_that_turns_back_along_the_axis_is_refused() {
    let tool = ball(4.0);
    let g = vec![gp(12.0, 0.0, 2.0), gp(12.0, 0.5, 20.0), gp(12.0, 1.0, 10.0)];
    let e = refusal(&[g], &cylinder(), &params(&tool, None));
    assert!(e.contains("guide chain 1 turns back along the axis at point 3"), "{e}");
    assert!(e.ends_with(&format!("; pick {ALONG}")), "the advice names the fix: {e}");
}

/// #7308: the end loop of a bar (a rim round the axis, as Rotary Flow
/// takes it) is no guide. A mitred rim turns back along the axis and a
/// square rim spans nothing along it; both are refused, and the advice
/// says to pick an edge along the part instead of the loop.
#[test]
fn an_end_loop_picked_as_a_guide_is_refused_with_the_advice() {
    let tool = ball(4.0);
    let rim = |tilt: f64| -> Vec<Point3> {
        (0..=64).map(|i| {
            let th = TAU * f64::from(i) / 64.0;
            gp(10.0, th, 38.0 + tilt * th.cos())
        })
        .collect()
    };
    let mitred = refusal(&[rim(1.5)], &cylinder(), &params(&tool, None));
    assert!(mitred.contains("Rotary Guided: guide chain 1 turns back along the axis at point"), "{mitred}");
    assert!(mitred.ends_with(&format!("; pick {ALONG}")), "{mitred}");
    let square = refusal(&[rim(0.0)], &cylinder(), &params(&tool, None));
    assert!(square.contains("guide chain 1 spans 0.000 mm along the axis, less than one ball diameter"), "{square}");
    assert!(square.ends_with(&format!("; pick a longer guide: {ALONG}")), "{square}");
}

#[test]
fn a_guide_steeper_than_the_lead_limit_is_refused_naming_rotary_contour() {
    let tool = ball(4.0);
    // A 10 mm lead at R 12: under 2 pi 12 / tan 80 = 13.295 mm.
    let e = refusal(&[helix(12.0, 10.0, 5.0, 35.0)], &cylinder(), &params(&tool, None));
    assert!(e.contains("guide chain 1 turns too steeply"), "{e}");
    assert!(e.contains("10.000 mm lead is shorter than the 13.295 mm limit"), "{e}");
    assert!(e.contains("R 12.000 mm"), "{e}");
    assert!(e.contains("use Rotary Contour"), "{e}");
    // A stated limit under the guide's lead lets it through.
    let mut p = params(&tool, Some(3.0));
    p.min_lead = Some(9.0);
    assert!(plan(&[helix(12.0, 10.0, 5.0, 35.0)], &cylinder(), &p).is_ok());
}

#[test]
fn two_guides_that_disagree_on_the_same_stations_are_refused() {
    let tool = ball(4.0);
    let a = helix(12.0, 40.0, 5.0, 25.0);
    let b = helix(12.0, -40.0, 15.0, 35.0);
    let e = refusal(&[a, b], &cylinder(), &params(&tool, None));
    assert!(e.contains("guide chains 1 and 2 disagree at axial station"), "{e}");
    assert!(e.contains("40.000 mm lead, right hand against a 40.000 mm lead, left hand"), "{e}");
}

#[test]
fn a_tool_that_is_not_a_ball_is_refused_in_this_kinds_name() {
    let mut tool = ball(4.0);
    tool.kind = ToolKind::EndMill;
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &params(&tool, None));
    assert!(e.contains("Rotary Guided cuts with a ball-nose tool"), "{e}");
}

#[test]
fn the_shared_number_and_reach_checks_speak_this_kinds_name() {
    let tool = ball(4.0);
    let mut p = params(&tool, None);
    p.tolerance = 0.0;
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &p);
    assert!(e.contains("Rotary Guided needs a positive finite tolerance"), "{e}");
    let mut p = params(&tool, None);
    p.clearance = 11.0;
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &p);
    assert!(e.contains("Rotary Guided reads its clearance height as a ball-center radius"), "{e}");
}

#[test]
fn a_station_grid_past_the_chord_cap_is_refused() {
    // A 0.004 mm ball over the 40 mm part: stations 0.001 mm apart,
    // 40000 of them, past the 16384 chord stations of one pass.
    let tool = ball(0.004);
    let mut p = params(&tool, Some(0.002));
    p.tolerance = 0.0001;
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &p);
    assert!(e.contains("Rotary Guided: the 40.000 mm area needs 40000 stations half the 0.002 mm ball radius apart, more than 16384"), "{e}");
}

#[test]
fn a_stepover_that_asks_for_too_many_passes_is_refused() {
    let tool = ball(4.0);
    let mut p = params(&tool, Some(1.0));
    p.max_passes = Some(20);
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &p);
    assert!(e.contains("the 1.000 mm stepover asks for more than 20 passes around the part"), "{e}");
}

/// A bar of radius 10 with an axial keyway: parallel walls `w` either
/// side of the +x radial, its floor at x = `floor`, from station 0 to 30.
fn keyway(w: f64, floor: f64) -> Vec<Triangle> {
    let xw = (100.0 - w * w).sqrt();
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let mut t = Vec::new();
    let f = floor;
    t.extend(quad(p3(f, -w, 0.0), p3(f, w, 0.0), p3(f, w, 30.0), p3(f, -w, 30.0)));
    for s in [-w, w] {
        t.extend(quad(p3(f, s, 0.0), p3(xw, s, 0.0), p3(xw, s, 30.0), p3(f, s, 30.0)));
    }
    let a0 = w.atan2(xw);
    let n = 60;
    for k in 0..n {
        let (a, b) = (a0 + (TAU - 2.0 * a0) * k as f64 / n as f64, a0 + (TAU - 2.0 * a0) * (k + 1) as f64 / n as f64);
        t.extend(quad(gp(10.0, a, 0.0), gp(10.0, b, 0.0), gp(10.0, b, 30.0), gp(10.0, a, 30.0)));
    }
    t
}

#[test]
fn a_contact_at_the_balls_equator_is_refused() {
    // The pass runs down the keyway's middle: each wall stands one
    // ball radius plus one and a half chord margins (0.01) beside the
    // ball - inside the touch band, on its equator.
    let tool = ball(4.0);
    let facets = keyway(2.0 + 0.015, 7.0);
    let g = vec![gp(12.0, 0.0, 2.0), gp(12.0, 0.0, 28.0)];
    let e = refusal(&[g], &facets, &params(&tool, Some(1.0)));
    assert!(e.contains("Rotary Guided: pass 1 touches the part at or above the ball's equator"), "{e}");
    assert!(e.contains("cut by the ball's side or the shank"), "{e}");
}

#[test]
fn a_tilted_tool_axis_is_refused() {
    let tool = ball(4.0);
    for (lead, lag) in [(5.0, 0.0), (0.0, 5.0)] {
        let c = AxisControl { lead_deg: lead, lag_deg: lag, ..AxisControl::default() };
        let e = rotary_guided(&[straight(2.0, 38.0)], &cylinder(), &stated_axis(), &params(&tool, None), &c)
            .expect_err("a lead or a lag is refused")
            .to_string();
        assert!(e.contains("Rotary Guided poses the tool on the radial only"), "{e}");
        assert!(e.contains(&format!("states {lead} degrees of lead and {lag} degrees of side tilt")), "{e}");
    }
}

#[test]
fn a_window_that_misses_the_model_is_refused() {
    let tool = ball(4.0);
    let mut p = params(&tool, None);
    p.window = Some((50.0, 60.0));
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &p);
    assert!(e.contains("the axial window misses the model"), "{e}");
}

/// The guide down the keyway's middle (azimuth 0).
fn middle() -> Vec<Point3> {
    vec![gp(12.0, 0.0, 2.0), gp(12.0, 0.0, 28.0)]
}

#[test]
fn a_ball_that_would_cross_the_axis_is_refused_at_the_station() {
    // The keyway's floor stands 0.5 mm past the axis: the 2 mm ball
    // resting on it has its centre 1.5 mm off the axis.
    let tool = ball(4.0);
    let e = plan(&[middle()], &keyway(3.0, -0.5), &params(&tool, Some(1.0))).expect_err("refused");
    let msg = e.to_string();
    assert!(msg.contains("Rotary Guided: the ball would cross the rotation axis at axial station 0.000 mm"), "{msg}");
    assert!(msg.contains("the part is thinner than the ball there; use a smaller ball"), "{msg}");
    assert!(e.location().is_some(), "the refusal names no station");
}

#[test]
fn a_push_out_the_walls_block_is_refused_at_the_station() {
    // Walls half a chord margin wider than the 1 mm ball either side
    // of the pass, 8 mm deep: the ball rests on the floor, and no
    // radius within five ball radii keeps the margin off both walls.
    let tool = ball(2.0);
    let e = plan(&[middle()], &keyway(1.005, 2.0), &params(&tool, Some(1.0))).expect_err("refused");
    let msg = e.to_string();
    assert!(msg.contains("Rotary Guided: the ball cannot clear the part within 5 radii of its touch at axial station 0.000 mm"), "{msg}");
    assert!(msg.contains("the ground is narrower than the tool there"), "{msg}");
    assert!(e.location().is_some(), "the refusal names no station");
}

#[test]
fn a_shift_beside_the_part_at_a_station_is_refused_there() {
    // A collar of radius 10 (stations 0 to 16) on a 3 mm shaft: the
    // 4.5 mm shift reaches the collar, but beside the shaft the ball's
    // radial component (2.179 mm) plus its 2 mm radius falls short.
    let facets = body(|v, _| if v < 20.0 { 10.0 } else { 3.0 }, 0.0, 40.0, 10, 64);
    let tool = ball(4.0);
    let mut p = params(&tool, Some(1.0));
    p.lateral_shift = 4.5;
    let e = plan(&[straight(2.0, 38.0)], &facets, &p).expect_err("refused");
    let msg = e.to_string();
    assert!(msg.contains("Rotary Guided: the 4.500 mm lateral shift puts the ball beside the part at axial station"), "{msg}");
    assert!(msg.contains("lower the lateral shift"), "{msg}");
    let at = e.location().expect("the refusal names its station");
    assert!(at.z > 20.0, "the refusal stands at {at:?}, not beside the shaft");
}

#[test]
fn air_inside_a_span_is_refused_at_the_station() {
    // Two bars 4.5 mm apart, the gap centred between grid stations 20
    // and 21 (one ball radius apart over the 40 mm part): the ball
    // reaches a rim from both stations, but not from the walk's
    // midpoint 2.25 mm from each.
    let mut facets = body(|_, _| 10.0, 0.0, 18.25, 5, 64);
    facets.extend(body(|_, _| 10.0, 22.75, 40.0, 5, 64));
    let tool = ball(4.0);
    let e = refusal(&[straight(2.0, 38.0)], &facets, &params(&tool, Some(1.0)));
    assert!(e.contains("Rotary Guided: pass 1 meets air inside a span at axial station 20.500 mm"), "{e}");
    assert!(e.contains("the model has a gap narrower than the station spacing there; repair the model"), "{e}");
}

#[test]
fn a_wall_across_the_passes_is_refused_by_name() {
    // A keyway 6 mm wide, its floor at x = 3: the passes advance from
    // the floor toward the +y wall. Past the radial that grazes the
    // wall's top corner the ball rests on that corner, 4.8 mm above
    // the floor - no offset step keeps the stepover across it.
    let tool = ball(4.0);
    let e = plan(&[middle()], &keyway(3.0, 3.0), &params(&tool, Some(1.5))).expect_err("refused");
    let msg = e.to_string();
    assert!(msg.contains("Rotary Guided: the passes cannot keep the 1.500 mm stepover after pass"), "{msg}");
    assert!(msg.contains("a wall the radial ball cannot finish"), "{msg}");
    assert!(e.location().is_some(), "the refusal names no station");
}

/// A bar of radius 10 up to station `s`, stepped there to a radius 14
/// collar up to station 40: the step's face is a radial wall at `s`.
fn stepped(s: f64) -> Vec<Triangle> {
    let mut t = body(|_, _| 10.0, 0.0, s, 10, 64);
    t.extend(body(|_, _| 14.0, s, 40.0, 4, 64));
    t
}

#[test]
fn a_contact_past_the_window_end_inside_the_touch_band_is_refused() {
    // The window ends at station 30; the step's wall stands one ball
    // radius plus one and a half chord margins (0.01) past it - inside
    // the touch band of the last station's ball, on its equator, and
    // outside the push-out's reach. The guard must read it there too.
    let tool = ball(4.0);
    let mut p = params(&tool, Some(3.0));
    p.window = Some((2.0, 30.0));
    p.clearance = 20.0;
    let e = refusal(&[straight(2.0, 38.0)], &stepped(32.015), &p);
    assert!(e.contains("Rotary Guided: pass 1 touches the part at or above the ball's equator at axial station 30.000 mm"), "{e}");
    // Two and a half margins past the window end the wall is out of
    // the band: the program plans.
    assert!(plan(&[straight(2.0, 38.0)], &stepped(32.025), &p).is_ok());
}
