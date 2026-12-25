//! #6762 part 1b: Rotary Flow's tangential lead under a lean (#7362's
//! lead angle) and under a lateral shift. The lead-in holds the pose the
//! pass states at its join, so the rotary does not turn between the lead
//! and the pass: on the ring band each lead's chords keep one tool axis,
//! and that axis is the first cut move's, up to the station turn between
//! the two (the pose turns with the part, nothing more). A lead that
//! posted the bare radial under a 15 degree lean would turn the tool 15
//! degrees at the join.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_flow,
//! rotary_flow_emit's lead plan) on this crate's own fixtures.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::Point3;
use camcraft_motion::multiaxis::{rotary_flow, AxisControl, RotaryLead};

use crate::fixture::*;

const BALL_R: f64 = 1.0;

fn ring_band(c: AxisControl, shift: f64) -> Toolpath {
    let facets = prism(12, R_ROOT, 0.0, 4.0);
    let chains = vec![ring(12, R_ROOT, 0.0), ring(12, R_ROOT, 4.0)];
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    (q.pass_lead, q.lateral_shift) = (RotaryLead::Tangential { radius: 2.0 }, shift);
    let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &c).unwrap_or_else(|e| panic!("the band generates: {e}"));
    no_gouge(&path, &facets, BALL_R);
    no_swept_gouge(&path, &facets, BALL_R);
    path
}

fn angle(a: Point3, b: Point3) -> f64 {
    (a.dot(b) / (a.dot(a) * b.dot(b)).sqrt()).clamp(-1.0, 1.0).acos()
}

fn radial(c: Point3) -> Point3 {
    p3(c.x, c.y, 0.0)
}

fn axis(m: &camcraft_motion::cl::Move) -> Point3 {
    let a = m.axis.expect("every move states its pose");
    p3(a[0], a[1], a[2])
}

/// Every lead-in holds one axis from its plunge to the join, and that
/// axis is the pass's own there. Returns the leads read and the pass's
/// largest lean off the radial at the join, radians.
fn lead_ins_hold_the_join_pose(path: &Toolpath) -> (usize, f64) {
    let ms = &path.moves;
    let (mut n, mut lean) = (0, 0.0f64);
    for j in (0..ms.len()).filter(|&j| ms[j].kind == MoveKind::Plunge) {
        let mut i = j;
        while i + 1 < ms.len() && ms[i + 1].kind == MoveKind::Feed && ms[i + 1].axis == ms[j].axis {
            i += 1;
        }
        assert!(i - j >= 3 && i + 1 < ms.len(), "move {j}: a chorded lead-in follows the plunge");
        let (ci, cn) = (center_of(&ms[i], BALL_R).unwrap(), center_of(&ms[i + 1], BALL_R).unwrap());
        let turn = angle(axis(&ms[i]), axis(&ms[i + 1]));
        let station = angle(radial(ci), radial(cn));
        assert!(turn <= station + 1e-4, "move {i}: the tool turns {turn:.5} rad at the join, the part only {station:.5}");
        lean = lean.max(angle(axis(&ms[i + 1]), radial(cn)));
        n += 1;
    }
    (n, lean)
}

#[test]
fn a_leaned_pass_takes_leads_that_hold_its_lean() {
    let path = ring_band(AxisControl { lead_deg: 15.0, lag_deg: 0.0, max_tilt_deg: None }, 0.0);
    let (n, lean) = lead_ins_hold_the_join_pose(&path);
    assert_eq!(n, 6, "every pass takes its lead-in: {:?}", path.notes);
    assert!(lean > 10f64.to_radians(), "the passes lean: {lean:.4} rad");
    assert!(path.notes.iter().any(|t| t.contains("6 lead-ins and 6 lead-outs written")), "{:?}", path.notes);
}

#[test]
fn a_shifted_pass_takes_leads_that_hold_its_pose() {
    let path = ring_band(AxisControl::default(), 1.0);
    let (n, _) = lead_ins_hold_the_join_pose(&path);
    assert_eq!(n, 6, "every pass takes its lead-in: {:?}", path.notes);
    assert!(path.notes.iter().any(|t| t.contains("6 lead-ins and 6 lead-outs written")), "{:?}", path.notes);
}
