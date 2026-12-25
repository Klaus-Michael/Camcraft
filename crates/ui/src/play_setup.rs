//! The setup that a playback shows. The moves of an operation are in the frame
//! of its own setup, so the view draws the part, the stock, the fixtures, the
//! work zero and the paths as that setup holds them: a part that is turned over
//! for Setup2 lies as in Setup1 while an operation of Setup1 plays. The view
//! follows the playhead, also after a jump or a step back, and goes back to the
//! active setup when the simulation closes.
//!
//! The scene and the viewport read the active setup in many places, and in the
//! app layer too. So for the time of one draw the cursor of the active setup
//! stands on the playing one, and it is put back as it was stored before the
//! draw returns. No command, no undo step, no change of the document or of its
//! revision; the panels, the ribbon and the browser draw outside of it and keep
//! the user's active setup.
//! Provenance: our own view-state design; no vendor material.

use camcraft_app::stock_sim::ProgramSim;
use camcraft_app::{model, program_entry, setup};

use crate::state::State;

/// The operation under the playhead and its setup, while a simulation is open
/// in a document with more than one setup.
#[must_use]
pub(crate) fn playing(state: &State) -> Option<(String, String)> {
    let sim = state.sim.as_ref()?;
    let (version, sc) = state.sim_script_cache.as_ref()?;
    if *version != state.doc_version || sc.is_empty() || setup::names(&state.world).len() < 2 {
        return None;
    }
    let op = sc.ops.get(sc.at(sim.t).op?)?.clone();
    let of = setup_of(state, &op)?;
    Some((op, of))
}

fn setup_of(state: &State, op: &str) -> Option<String> {
    model::find_by_name(&state.world, op).and_then(|e| program_entry::effective_setup(&state.world, &e))
}

/// Whether the operation `op` belongs to another setup than the one that plays:
/// its planes and its region have no place in the view then.
#[must_use]
pub(crate) fn elsewhere(state: &State, op: &str) -> bool {
    playing(state).is_some_and(|(_, of)| setup_of(state, op) != Some(of))
}

/// The program verdict, when its places stand in the shown frame: they are in
/// the frame of the setup that the program ends in. While another setup plays,
/// neither the sheet nor the rings and "Frame" buttons of the verdict have a
/// place in the view.
#[must_use]
pub(crate) fn verdict(state: &State) -> Option<&ProgramSim> {
    let ends = || {
        let (_, sc) = state.sim_script_cache.as_ref()?;
        setup_of(state, sc.ops.last()?)
    };
    state.program_sim.as_ref().filter(|_| playing(state).is_none_or(|(_, of)| ends() == Some(of)))
}

/// A click in the view. While the view shows another setup than the active one
/// it takes none: a work zero, a point or a face would be read in the frame of
/// the shown setup and land in the active one.
pub(crate) fn pick_at(state: &mut State, p: [f32; 2], mods: crate::interact::Mods) {
    if !state.play_elsewhere {
        crate::interact::pick_at(state, p, mods);
    } else if let Some((_, of)) = playing(state) {
        *state.status = format!("nothing picked: the simulation shows {of}, which is not the active setup - stop it, or make {of} active");
    }
}

/// Draw with the playing setup as the active one.
pub(crate) fn seen<R>(state: &State, draw: impl FnOnce() -> R) -> R {
    let Some((_, of)) = playing(state) else { return draw() };
    let user = setup::stored_active(&state.world);
    setup::set_active(&state.world, Some(of));
    let out = draw();
    setup::set_active(&state.world, user);
    out
}

/// [`seen`] for a draw that changes the view state. The timeline is brought up
/// to the document first, so that the first frame shows the right setup. It
/// also says whether the shown setup is another one than the active one
/// (`State::play_elsewhere`): then the view changes nothing in the document,
/// so a drag of the part and a pick box that are under way are dropped.
pub(crate) fn seen_mut<R>(state: &mut State, draw: impl FnOnce(&mut State) -> R) -> R {
    if state.sim.is_some() {
        crate::egui_app::shell::cached_script(state);
    }
    let shown = playing(state).map(|(_, of)| of);
    state.play_elsewhere = shown.is_some() && shown != setup::active(&state.world);
    if state.play_elsewhere {
        crate::move_drag::cancel(state);
        crate::turn_drag::cancel(state);
        state.pick_box = None;
        state.hover = None;
    }
    let Some(of) = shown else { return draw(state) };
    let user = setup::stored_active(&state.world);
    setup::set_active(&state.world, Some(of));
    let out = draw(state);
    setup::set_active(&state.world, user);
    out
}

#[cfg(test)]
#[path = "play_setup_tests.rs"]
pub(crate) mod tests;
