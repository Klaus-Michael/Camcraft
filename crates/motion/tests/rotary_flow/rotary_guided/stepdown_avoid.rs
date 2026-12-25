//! "Do not touch" on Rotary Guided's radial stepdown (#7471 with #7407):
//! every level keeps clear of the items exactly as the finishing plan
//! does. A level's held spans stop short of a protected patch and go on
//! after it, so no level re-enters the kept-clear stretch; and an item
//! up the radial, where the raised link cylinder runs, is never crossed
//! by a Lift or a join between levels: it is refused by name.
//!
//! Provenance: our own synthetic cylinder, bar and patch; no vendor
//! material.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{AxisControl, Ladder, rotary_guided_ladder_avoiding};
use camcraft_motion::verify::{AVOID_VERIFY_TOL, AvoidSpec};

use super::avoid::{centres, guide, nearest, patch, plate, spec_at};
use super::parts::{TAU, ball, cylinder, params, says, stated_axis};
use crate::fixture::prism;

/// The user's clearance and the stock to leave; the spec, as the app
/// states it, carries both (`avoid_leave`).
const CLEAR: f64 = 0.5;
const LEAVE: f64 = 0.3;
const KEEP: f64 = 3.0 + CLEAR + LEAVE;

/// The ladder over the plain cylinder in a round bar of radius 12, one
/// millimetre a level, kept clear of `avoid`.
fn ladder(avoid: Option<&AvoidSpec>) -> Result<Toolpath, GenError> {
    let tool = ball(6.0);
    let bar = prism(64, 12.0, -1.0, 41.0);
    let mut p = params(&tool, Some(2.0));
    p.stock = Some(&bar);
    let l = Ladder { stepdown: 1.0, max_passes: None };
    rotary_guided_ladder_avoiding(&[guide()], (&cylinder(), &stated_axis()), &p, (&AxisControl::default(), avoid), LEAVE, &l)
}

#[test]
fn every_level_keeps_clear_of_the_patch_and_no_link_crosses_an_item() {
    let tris = patch(TAU * 4.0 / 64.0);
    let plain = ladder(None).expect("the plain ladder");
    assert!(says(&plain, "level 2 of"), "the ladder cuts more than one level: {:?}", plain.notes);
    // The test means something: the plain levels ride over the patch.
    assert!(centres(&plain).iter().any(|c| nearest(*c, &tris) < KEEP), "the plain levels touch the patch");
    let sp = spec_at(vec![("patch", tris.clone())], CLEAR + LEAVE);
    let path = ladder(Some(&sp)).expect("the kept ladder");
    // Every ball centre of every level, its links and the joins between
    // levels included, keeps the real ball's radius plus the clearance
    // with the allowance.
    for c in centres(&path) {
        let d = nearest(c, &tris);
        assert!(d >= KEEP - 1e-9, "a ball centre at {c:?} stands {d:.4} mm from the patch, inside {KEEP}");
    }
    let hits = sp.hits_named(&path, AVOID_VERIFY_TOL).expect("the swept check runs");
    assert!(hits.is_empty(), "the full tool keeps the clearance on every level: {hits:?}");
    assert!(says(&path, "stop before 'Do not touch' patch (clearance 0.500 mm) and go on after it"), "{:?}", path.notes);
    // An item up the radial where the levels lift and join: the plain
    // ladder's links run through it; the kept one is refused by name,
    // with the remedy, never run through it.
    let up = spec_at(vec![("post", plate(14.0))], CLEAR + LEAVE);
    assert!(!up.hits_named(&plain, AVOID_VERIFY_TOL).expect("swept").is_empty(), "the plain links cross the post");
    let why = match ladder(Some(&up)) {
        Ok(kept) => panic!("planned {} moves past the post: {:?}", kept.moves.len(), up.hits_named(&kept, AVOID_VERIFY_TOL)),
        Err(e) => e.to_string(),
    };
    assert!(why.contains("a link between passes comes within the 0.500 mm clearance of 'Do not touch' post"), "{why}");
    assert!(why.contains("raise the retract"), "{why}");
}
