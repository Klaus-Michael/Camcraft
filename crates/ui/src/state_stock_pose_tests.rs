//! #6884: `CommandKind::SetStock` - the Stock page's shape at a yaw -
//! reaches its quaternion through the app's finite-angle law. It used to
//! call `quat_from_yaw`, which returns the identity for a non-finite angle:
//! the probe that found this ended with status "stock set", an unrotated
//! stock and no diagnostic. This is the punch that proves the guard: the
//! law's own words, no stock landed, a clean history - and, for the finite
//! case beside it, that a real yaw still turns the stock.
//! Provenance: our own tests over our own stock command.
//! Gate map: covers ui::state::state_stock_pose.

use super::*;
use crate::state::CommandKind;

/// The three non-finite angles a stale or pasted field can carry.
const NOT_FINITE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

/// The verb the arm prefixes, and the law's own words.
const VERB: &str = "stock not set:";
const LAW: &str = "rotation angles must be finite";

fn box_shape() -> StockShape {
    StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }
}

fn set_stock(state: &mut State, yaw_deg: f64) {
    state.pending.push_back(CommandKind::SetStock { shape: box_shape(), pos: [0.0, 0.0, 0.0], yaw_deg });
    state.drain_actions();
}

/// The active setup's stock rotation, when a stock landed at all.
fn stock_rot(state: &State) -> Option<[f64; 4]> {
    let e = camcraft_app::setup::stock_entity(&state.world, None)?;
    camcraft_app::model::transform_of(&state.world, &e).map(|l| l.rot)
}

/// SHOULD-FIX 2: a NaN yaw is refused by name, not answered with an
/// unrotated stock that still says "stock set".
#[test]
fn a_non_finite_yaw_refuses_the_stock_and_sets_nothing() {
    for bad in NOT_FINITE {
        let mut state = State::new();
        set_stock(&mut state, bad);
        assert!(state.status.contains(VERB) && state.status.contains(LAW), "{bad}: {}", state.status);
        assert!(stock_rot(&state).is_none(), "{bad}: no stock landed");
        assert!(!state.history.is_dirty() && !state.history.can_undo(), "{bad}: nothing reached the history");
    }
}

/// The control beside it: a finite yaw still lands and really turns the
/// stock - so the test above fails for the guard and not because the
/// command is broken.
#[test]
fn a_finite_yaw_still_sets_the_stock_turned() {
    let mut state = State::new();
    set_stock(&mut state, 90.0);
    assert_eq!(*state.status, "stock set", "{}", state.status);
    assert!(state.history.is_dirty(), "one undoable step");
    let rot = stock_rot(&state).expect("the stock landed");
    // The stock's local +X comes out along world +Y: the yaw was applied.
    let x = camcraft_app::geometry::quat_rotate_point(rot, Point3::new(1.0, 0.0, 0.0));
    assert!(
        [x.x, x.y - 1.0, x.z].iter().all(|v| v.abs() < 1e-12),
        "turned 90 about Z, not left upright: {x:?}"
    );
}
