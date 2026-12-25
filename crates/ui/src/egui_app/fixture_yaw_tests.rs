//! #7916 (review of #6954): the yaw of the four fixture dialogs that build
//! a pose on the page - built-in vise, fixture plate, accessory, profile
//! fixture - goes through the app's finite-angle law. `quat_from_euler`
//! alone returns the identity for a non-finite angle, so without the guard
//! a NaN yaw places the fixture unrotated and the status says "placed".
//! Each site is held through its dialog's own Place command: the words the
//! user reads, no fixture, and a clean history; and, beside it, a finite
//! yaw that lands turned.
//! Provenance: our own tests over our own dialogs.
//! Gate map: covers ui::state::state_vise, ui::state::state_plate,
//! ui::state::state_accessory, ui::state::state_fixture_profile.

use camcraft_app::accessory::Accessory;
use camcraft_app::geometry::{Point3, quat_rotate_point};
use camcraft_app::{fixture, model};

use crate::state::{AccessoryDraft, CommandKind, FixtureProfileDraft, PlateDraft, State, ViseDraft};

/// The three non-finite degrees a draft could carry.
const NOT_FINITE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

/// The law's words as the pages show them, after each page's own verb.
const LAW: &str = "invalid parameters: rotation angles must be finite";

/// Press Place: the refusal the user reads, or the status after the
/// command ran.
fn press(state: &mut State, command: Result<CommandKind, String>) -> String {
    match command {
        Ok(command) => {
            state.pending.push_back(command);
            state.drain_actions();
            state.status.to_string()
        }
        Err(why) => why,
    }
}

fn fixtures(state: &State) -> usize {
    fixture::tagged(&state.world, None).len()
}

/// A non-finite yaw is refused in `verb`'s words and lands nothing; 90
/// degrees lands one fixture whose local +X points along world +Y.
fn holds_the_yaw_law(verb: &str, place: impl Fn(f64) -> Result<CommandKind, String>) {
    for bad in NOT_FINITE {
        let mut state = State::new();
        let before = fixtures(&state);
        let said = press(&mut state, place(bad));
        assert_eq!(said, format!("{verb}: {LAW}"), "{bad}");
        assert_eq!(fixtures(&state), before, "{bad}: no fixture landed");
        assert!(!state.history.is_dirty() && !state.history.can_undo(), "{bad}: nothing reached the history");
    }
    let mut state = State::new();
    let said = press(&mut state, place(90.0));
    let placed = fixture::tagged(&state.world, None);
    let [(_, entity)] = placed.as_slice() else { panic!("one fixture lands at a finite yaw: {said}") };
    let rot = model::transform_of(&state.world, entity).expect("a placed pose").rot;
    let x = quat_rotate_point(rot, Point3::new(1.0, 0.0, 0.0));
    assert!([x.x, x.y - 1.0, x.z].iter().all(|v| v.abs() < 1e-12), "turned 90 about Z: {x:?}");
}

#[test]
fn a_non_finite_vise_yaw_is_refused_and_lands_nothing() {
    holds_the_yaw_law("vise not placed", |yaw_deg| {
        let draft = ViseDraft { fit_stock: false, yaw_deg, ..ViseDraft::new(String::new(), 0) };
        Ok(super::fixture_vise_dialog::place_command(&draft))
    });
}

#[test]
fn a_non_finite_plate_yaw_is_refused_and_lands_nothing() {
    holds_the_yaw_law("plate not placed", |yaw_deg| {
        let draft = PlateDraft { yaw_deg, ..PlateDraft::new(String::new(), 0, false) };
        Ok(super::fixture_plate_dialog::place_command(&draft))
    });
}

#[test]
fn a_non_finite_accessory_yaw_is_refused_and_lands_nothing() {
    holds_the_yaw_law("accessory not placed", |yaw_deg| {
        super::fixture_accessory_dialog::place_command(&AccessoryDraft {
            setup: String::new(),
            params: Accessory::default_of("parallels").expect("parallels are built in"),
            vises: Vec::new(),
            in_vise: None,
            above: 0.0,
            on_stock: false,
            pos: [0.0; 3],
            yaw_deg,
            error: None,
        })
    });
}

#[test]
fn a_non_finite_profile_fixture_yaw_is_refused_and_lands_nothing() {
    holds_the_yaw_law("profile fixture not placed", |yaw_deg| {
        let draft = FixtureProfileDraft { yaw_deg, ..FixtureProfileDraft::new(String::new()) };
        Ok(super::fixture_profile_dialog::insert_command(&draft))
    });
}
