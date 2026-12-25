//! The two Rotary Guided (#6461) checks no other law stands in for,
//! each pinned by a part that only it refuses: the final swept-ball
//! proof over the whole emitted program (`prove_path`, the only read
//! of the links, plunges and exit), and the jump law over the walked
//! stations (`refuse_window_jump`, the only jump read between grid
//! stations).
//!
//! Provenance: our own fixtures - a finely faceted cylinder and a
//! two-lobed cam, built here from plane geometry; the link sagitta
//! and the interpolated-axis drift are elementary circle geometry.
//! No vendor material consulted.

use super::parts::*;

/// A radius-10 cylinder from station 0 to 40, faceted every half
/// degree: a vertex ridge stands under every link chord's midpoint
/// within a quarter degree.
fn fine_cylinder() -> Vec<camcraft_motion::geometry::Triangle> {
    body(|_, _| 10.0, 0.0, 40.0, 4, 720)
}

#[test]
fn a_link_the_retract_cylinder_barely_clears_is_refused_by_the_final_proof() {
    // The retract cylinder stands 1e-6 mm past the reach check (the
    // work's radius 10, the 2 mm ball, the 0.01 mm chord budget). The
    // index between passes chords on it at that budget, so each chord
    // dips to 12.000001 - one ball radius off the ridges - while the
    // tool axis turns 4.6 degrees across the chord: the interpolated
    // pose drifts the ball centre a further 0.0016 mm toward the part.
    // The walk never reads a link; only the final proof does.
    let tool = ball(4.0);
    let g = vec![gp(12.0, 0.3, 2.0), gp(12.0, 0.3, 38.0)];
    let mut p = params(&tool, Some(3.0));
    p.retract = Some(12.0 + 0.01 + 1e-6);
    let e = refusal(std::slice::from_ref(&g), &fine_cylinder(), &p);
    assert!(e.contains("Rotary Guided: move"), "{e}");
    assert!(e.contains("(a rapid) sweeps the ball"), "{e}");
    // The sweep stands about one ball radius off; the drift lifts the
    // demand past it, and the refusal states both (#7169).
    assert!(e.contains("the proof demands 2.00"), "{e}");
    assert!(e.contains("(ball 2.000, axis turn +0.00"), "{e}");
    assert!(!e.contains("inside its"), "{e}");
    // A retract cylinder past the drift as well: the program plans.
    p.retract = Some(12.03);
    let path = plan(&[g], &fine_cylinder(), &p).expect("a retract past the drift plans");
    no_swept_gouge(&path, &fine_cylinder(), 2.0);
}

#[test]
fn a_radius_jump_between_grid_stations_is_refused_by_the_walk() {
    // A two-lobed cam (radius 10 to 14 twice a turn, each lobe's flank
    // a plane ramp over 3.8 degrees, about 79 degrees steep) under a
    // 2 mm lead: the grid stations, 1 mm apart, stand half a turn
    // apart, so every pass meets the cam at one height on all of them
    // and the grid rows hold. Between them the pass climbs a flank:
    // the walked centres differ by more than the 2 mm ball radius over
    // less than a millimetre of travel along the cylinder, more than
    // twice that travel (#7340: a lobe the pass climbs gently over its
    // quarter turn is no flight, and stays planned).
    let a = 2.0 * 3.8f64.to_radians();
    let lobe = move |_: f64, th: f64| {
        let u = (2.0 * th).rem_euclid(TAU);
        10.0 + 4.0 * (u / a).min((TAU / 2.0 + a - u) / a).clamp(0.0, 1.0)
    };
    let cam = body(lobe, 0.0, 10.0, 4, 720);
    let tool = ball(4.0);
    let g = curve(14.0, |v| TAU * v / 2.0, 0.0, 10.0, 1000);
    let mut p = params(&tool, Some(0.5));
    p.min_lead = Some(1.0);
    p.clearance = 20.0;
    let e = match plan(&[g], &cam, &p) {
        Ok(path) => panic!("the program was planned, not refused: {} moves", path.moves.len()),
        Err(e) => e,
    };
    let msg = e.to_string();
    assert!(msg.contains("Rotary Guided: pass 1 jumps"), "{msg}");
    assert!(msg.contains("mm in radius between neighbouring stations"), "{msg}");
    // It stands at a walked station, between the grid's whole millimetres.
    let at = e.location().expect("the refusal names its station");
    assert!((at.z - at.z.round()).abs() > 0.05, "refused at the grid station {at:?}");
}
