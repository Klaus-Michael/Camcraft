//! "Do not touch" with a stock to leave on Rotary Guided (#7407 with
//! #7409). The kernel plans the ball grown by the allowance `s`; the
//! spec's clearance already carries `s`. The real tool on the planned
//! centres keeps the spec's clearance from the patch - ball, flutes and
//! shank - and the pass stops no further out than that: `s` is counted
//! once. The part keeps its allowance. At 0 the entry is the keep-out
//! entry itself, and with nothing protected it is the leave entry, move
//! for move.
//!
//! Provenance: our own synthetic cylinder and patch; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{
    AxisControl, lay_down, leave_note, rotary_guided_avoiding, rotary_guided_leave_avoiding,
};
use camcraft_motion::verify::{AVOID_VERIFY_TOL, AvoidSpec, Cutter};

use super::avoid::{centres, guide, nearest, patch, plate, spec_at};
use super::parts::{TAU, ball, center_of, cylinder, params, plan, says, stated_axis};

/// The real ball radius, the allowance and the user's clearance.
const R: f64 = 3.0;
const S: f64 = 1.0;
const CLEAR: f64 = 0.5;

/// The program at `s` with its Lift cylinder at ball-centre radius `hop`.
fn plan_at(avoid: Option<&AvoidSpec>, s: f64, hop: f64) -> Result<Toolpath, GenError> {
    let tool = ball(2.0 * R);
    let mut p = params(&tool, Some(2.0));
    p.clearance = hop;
    rotary_guided_leave_avoiding(&[guide()], (&cylinder(), &stated_axis()), &p, (&AxisControl::default(), avoid), s)
}

/// The spec as the app states it: the clearance with the allowance.
fn spec(name: &str, tris: Vec<Triangle>) -> AvoidSpec {
    spec_at(vec![(name, tris)], CLEAR + S)
}

#[test]
fn the_real_tool_keeps_the_clearance_and_the_pass_stops_no_further_out() {
    let sector = TAU * 4.0 / 64.0;
    let tris = patch(sector);
    let sp = spec("patch", tris.clone());
    let plain = plan_at(None, S, 16.0).expect("the plain program");
    assert!(centres(&plain).iter().any(|c| nearest(*c, &tris) < R + CLEAR + S), "the plain passes come near the patch");
    let path = plan_at(Some(&sp), S, 16.0).expect("the kept program");
    // The tips are the real ball's: its centre stands R up the pose.
    for c in centres(&path) {
        let d = nearest(c, &tris);
        assert!(d >= R + CLEAR + S, "a ball centre at {c:?} stands {d:.4} mm from the patch, inside {R} + {CLEAR} + {S}");
    }
    let hits = sp.hits_named(&path, AVOID_VERIFY_TOL).expect("the swept check runs");
    assert!(hits.is_empty(), "the full real tool keeps the clearance with the allowance: {hits:?}");
    // The allowance is counted once: the nearest cut centre stands at the
    // reach (pad and one sample step over it), not `S` further out.
    let cut: Vec<Point3> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).filter_map(|m| center_of(m, R)).collect();
    let near = cut.iter().map(|c| nearest(*c, &tris)).fold(f64::INFINITY, f64::min);
    assert!(near < R + CLEAR + S + 0.3, "the nearest cut centre stands {near:.4} mm off, stopped short of the reach");
    // The pass over the patch's azimuths cuts on both sides of it.
    let over: Vec<&Point3> = cut.iter().filter(|c| (c.y.atan2(c.x).rem_euclid(TAU) / sector - 0.5).abs() < 0.3).collect();
    assert!(over.iter().any(|c| c.z < 13.0) && over.iter().any(|c| c.z > 27.0), "the pass cuts before the patch and after it");
    assert!(!over.iter().any(|c| c.z > 17.0 && c.z < 23.0), "nothing is cut over the patch");
    // The part keeps its allowance: every swept centre R + S off it.
    let low = crate::leave::centre_gaps(&path, &cylinder(), R).into_iter().fold(f64::INFINITY, f64::min);
    assert!(low >= R + S - 1e-6, "the swept ball comes {:.6} mm off the part, inside the allowance", low - R);
    // The notes state the user's clearance and the allowance.
    assert!(says(&path, "stop before 'Do not touch' patch (clearance 0.500 mm) and go on after it"), "{:?}", path.notes);
    assert!(says(&path, "1.000 mm stock to leave"), "{:?}", path.notes);
}

#[test]
fn zero_is_the_keep_out_entry_and_nothing_protected_is_the_leave_entry() {
    let sp = spec_at(vec![("patch", patch(TAU * 4.0 / 64.0))], CLEAR);
    let tool = ball(2.0 * R);
    let mut p = params(&tool, Some(2.0));
    p.clearance = 16.0;
    let ctl = AxisControl::default();
    let kept = rotary_guided_avoiding(&[guide()], (&cylinder(), &stated_axis()), &p, (&ctl, Some(&sp))).expect("the kept program");
    assert_eq!(plan_at(Some(&sp), 0.0, 16.0).expect("at 0"), kept, "0 is the keep-out entry, moves and notes");
    // Nothing protected: the grown-ball plan laid down, as #7409 writes it.
    let mut grown = tool.clone();
    grown.diameter += 2.0 * S;
    grown.corner_r += S;
    let q = camcraft_motion::multiaxis::RotaryGuidedParams { tool: &grown, ..p };
    let mut laid = plan(&[guide()], &cylinder(), &q).expect("the grown-ball plan");
    lay_down("Rotary Guided", &mut laid, S).expect("the tips lay down");
    laid.notes.push(leave_note("Rotary Guided", S));
    assert_eq!(plan_at(None, S, 16.0).expect("no list"), laid, "no list is the leave entry");
    let empty = spec_at(Vec::new(), CLEAR + S);
    assert_eq!(plan_at(Some(&empty), S, 16.0).expect("an empty list"), laid, "an empty list too");
}

/// An item only the flutes or only the shank reach (`avoid.rs`'s plates)
/// stops the pass with the allowance too, and the full real tool keeps
/// the clearance: the grown ball does not shorten the flutes or thin the
/// shank's gap.
#[test]
fn the_flutes_and_the_shank_keep_the_clearance_with_the_allowance() {
    for (name, rho, hop) in [("flute plate", 20.0, 33.0), ("shank plate", 51.0, 57.0)] {
        let tris = plate(rho);
        let sp = spec(name, tris.clone());
        let plain = plan_at(None, S, hop).expect("the plain program");
        assert!(centres(&plain).iter().all(|c| nearest(*c, &tris) >= R + CLEAR + S + 0.25), "{name}: the ball alone stays clear");
        assert!(!sp.hits_named(&plain, AVOID_VERIFY_TOL).expect("swept").is_empty(), "{name}: the plain tool runs through it");
        let path = plan_at(Some(&sp), S, hop).expect("the kept program");
        let hits = sp.hits_named(&path, AVOID_VERIFY_TOL).expect("the swept check runs");
        assert!(hits.is_empty(), "{name}: the full real tool keeps the clearance: {hits:?}");
        assert!(says(&path, &format!("stop before 'Do not touch' {name}")), "{name}: {:?}", path.notes);
    }
}

/// A Lift inside the clearance is still refused by name with the
/// allowance: the words state the user's clearance and the allowance.
#[test]
fn a_lift_inside_the_clearance_is_refused_with_the_allowance_named() {
    let sp = spec_at(vec![("patch", patch(TAU * 4.0 / 64.0))], 3.0 + S);
    let why = match plan_at(Some(&sp), S, 17.0) {
        Ok(path) => panic!("planned {} moves with the Lift inside the clearance", path.moves.len()),
        Err(e) => e.to_string(),
    };
    assert!(why.contains("a link between passes comes within the 3.000 mm clearance of 'Do not touch' patch"), "{why}");
    assert!(why.contains("raise the retract"), "{why}");
    assert!(why.contains("(Rotary Guided planned the ball grown by the 1.000 mm stock to leave)"), "{why}");
    let path = plan_at(Some(&sp), S, 21.0).expect("a higher hop clears the patch");
    assert!(sp.hits_named(&path, AVOID_VERIFY_TOL).expect("swept").is_empty());
}

/// #7407 pre-review S2: the grown copy's flutes are `s` longer, so its
/// flute top stands where the real one does. A necked cutter (shank
/// radius 1, under the ball's 3) at `s` = 3 shows it: a plate past the
/// pass end beside only the top 0.3 mm of the real flutes, where the
/// shank's gap is narrower than the flutes' reach. The kept program
/// stops the passes short of it and the full real tool keeps the
/// clearance; with the flute top read `s` low the plate falls in the
/// shank's gap and the kernel refuses its own link instead.
#[test]
fn a_necked_tool_keeps_the_flute_top_with_the_allowance() {
    let s = 3.0;
    let at = |rho: f64, th: f64| Point3::new(rho * th.cos(), rho * th.sin(), 45.0);
    let tris = vec![
        Triangle::new(at(42.7, -0.1), at(43.0, -0.1), at(43.0, 0.1)),
        Triangle::new(at(42.7, -0.1), at(43.0, 0.1), at(42.7, 0.1)),
    ];
    let mut sp = spec_at(vec![("side plate", tris)], CLEAR + s);
    sp.cutter = Cutter { shank_radius: 1.0, ..Cutter::of(&ball(2.0 * R)) };
    let plain = plan_at(None, s, 18.0).expect("the plain program");
    assert!(!sp.hits_named(&plain, AVOID_VERIFY_TOL).expect("swept").is_empty(), "the plain flutes run through the plate");
    let path = plan_at(Some(&sp), s, 18.0).expect("the kept program");
    let hits = sp.hits_named(&path, AVOID_VERIFY_TOL).expect("the swept check runs");
    assert!(hits.is_empty(), "the full real tool keeps the clearance: {hits:?}");
    assert!(says(&path, "stop before 'Do not touch' side plate"), "{:?}", path.notes);
}
