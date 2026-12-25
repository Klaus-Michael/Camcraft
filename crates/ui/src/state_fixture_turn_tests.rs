//! #6884: the place draft's Apply takes its three angles through the app's
//! finite-angle law. `quat_from_euler`, which the arm used to call, returns
//! the identity for a non-finite angle, so a NaN in the draft's roll would
//! have moved the fixture unrotated and said "moved fixture". This is the
//! punch that proves the guard: the law's own words, the fixture where it
//! was, and no new document step.
//! Provenance: our own tests over our own dispatch arm.
//! Gate map: covers ui::state::state_fixture_turn.

use super::*;
use crate::state::CommandKind;
use camcraft_app::commands::InsertFixture;
use camcraft_app::fixture_library::FixtureEntry;
use camcraft_app::geometry::{IDENTITY_Q, cube};

/// The three non-finite degrees a stale or pasted field can carry.
const NOT_FINITE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

/// The verb the arm prefixes, and the law's own words.
const VERB: &str = "fixture not moved:";
const LAW: &str = "rotation angles must be finite";

/// A document holding one 40 x 40 x 25 block fixture, named `BLK` and
/// placed at the origin unturned.
fn with_fixture() -> State {
    let mut state = State::new();
    let entry = FixtureEntry {
        name: "BLK".into(),
        note: None,
        datum: Location { pos: Point3::ZERO, rot: IDENTITY_Q },
        facets: cube(Point3::ZERO, Point3::new(40.0, 40.0, 25.0)).facets.to_vec(),
        step_source: None,
        profile: None,
    };
    let pick = Location { pos: Point3::ZERO, rot: IDENTITY_Q };
    let command = InsertFixture::new(&state.world, &entry, None, pick).expect("a block fixture");
    state.history.execute(&state.world, command);
    state
}

/// The fixture's placed pose, as the document holds it.
fn pose_of(state: &State, name: &str) -> (Vec<f64>, Vec<f64>) {
    let loc = model::find_by_name(&state.world, name)
        .and_then(|e| model::transform_of(&state.world, &e))
        .unwrap_or_default();
    (vec![loc.pos.x, loc.pos.y, loc.pos.z], loc.rot.to_vec())
}

/// SHOULD-FIX 1c: `dispatch_move_fixture`, the Fixtures page's place draft.
#[test]
fn a_non_finite_draft_angle_refuses_the_move_and_lands_nothing() {
    for at in 0..3 {
        for bad in NOT_FINITE {
            let mut state = with_fixture();
            let before = pose_of(&state, "BLK");
            let steps = state.doc_version;
            let mut deg = [0.0; 3];
            deg[at] = bad;
            state.pending.push_back(CommandKind::MoveFixture {
                name: "BLK".into(),
                pos: [5.0, 6.0, 7.0],
                roll_deg: deg[0],
                pitch_deg: deg[1],
                yaw_deg: deg[2],
            });
            state.drain_actions();
            assert!(state.status.contains(VERB) && state.status.contains(LAW), "axis {at} {bad}: {}", state.status);
            assert_eq!(pose_of(&state, "BLK"), before, "axis {at} {bad}: the fixture stayed put");
            assert_eq!(state.doc_version, steps, "axis {at} {bad}: no new document step");
        }
    }
}
