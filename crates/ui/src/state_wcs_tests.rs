//! #6884: both WCS arms take their angles through the app's finite-angle
//! law, and these are the punches that prove it. `quat_from_euler` - what
//! the arms used to call - returns the identity for a non-finite angle, so
//! without the guard a NaN roll landed the frame unrotated and the status
//! line still said the origin was set: the silent wrong answer the
//! Prime Directive forbids. Each test asserts the law's own words, that no
//! frame landed, and that the history is still clean.
//! Provenance: our own tests over our own dispatch arms.
//! Gate map: covers ui::state::state_wcs.

use super::*;
use crate::state::CommandKind;
use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::cylinder;
use camcraft_app::operation::FeatureSel;
use camcraft_app::pick::graph_of;

/// The three non-finite degrees a stale or pasted field can carry.
const NOT_FINITE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

/// The verb the arm prefixes, and the law's own words.
const VERB: &str = "WCS not set:";
const LAW: &str = "rotation angles must be finite";

fn clean(state: &State) -> bool {
    !state.history.is_dirty() && !state.history.can_undo() && !state.history.can_redo()
}

/// The frame's origin, when a frame landed at all.
fn wcs_state_is_placed(state: &State) -> bool {
    camcraft_app::model::find_by_name(&state.world, "G54").is_some()
}

/// SHOULD-FIX 1a: `dispatch_set_wcs`, the pane's Apply and the anchor grid.
#[test]
fn a_non_finite_angle_refuses_the_wcs_and_lands_nothing() {
    for at in 0..3 {
        for bad in NOT_FINITE {
            let mut rpy = [0.0; 3];
            rpy[at] = bad;
            let mut state = State::new();
            state.pending.push_back(CommandKind::SetWcs {
                pos: [1.0, 2.0, 3.0],
                roll_deg: rpy[0],
                pitch_deg: rpy[1],
                yaw_deg: rpy[2],
            });
            state.drain_actions();
            assert!(state.status.contains(VERB) && state.status.contains(LAW), "axis {at} {bad}: {}", state.status);
            assert!(!wcs_state_is_placed(&state), "axis {at} {bad}: no frame landed");
            assert!(clean(&state), "axis {at} {bad}: nothing reached the history");
        }
    }
}

/// SHOULD-FIX 1b: `dispatch_set_wcs_circle`, the "Circle centre" anchor.
/// The pick is the boss's real closed rim, so with the guard removed this
/// test fails on a frame that really landed on the rim, not on a bad pick.
#[test]
fn a_non_finite_angle_refuses_the_circle_wcs_and_lands_nothing() {
    for bad in NOT_FINITE {
        let mut state = State::new();
        state.history.execute(&state.world, ImportModel::from_mesh("boss", cylinder(20.0, 10.0, 48)));
        let graph = graph_of(&state.world, "boss").expect("the boss's graph");
        let rim = graph.chains().iter().find(|c| c.closed).expect("the top rim is a closed chain");
        let pick = GeoSel { entity: "boss".into(), feature: FeatureSel::Chain(rim.id) };
        let steps_before = state.history.can_undo();
        state.pending.push_back(CommandKind::SetWcsCircle {
            pick,
            roll_deg: 0.0,
            pitch_deg: 0.0,
            yaw_deg: bad,
        });
        state.drain_actions();
        assert!(state.status.contains(VERB) && state.status.contains(LAW), "{bad}: {}", state.status);
        assert!(!wcs_state_is_placed(&state), "{bad}: no frame landed");
        // The import is the only step: the refusal added none.
        assert_eq!(state.history.can_undo(), steps_before, "{bad}: the refusal landed no step");
        assert!(!state.history.can_redo(), "{bad}: and nothing to redo");
    }
}
