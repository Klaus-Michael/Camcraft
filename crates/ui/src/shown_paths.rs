//! Share visible paths in program order. Provenance: CamCraft viewport
//! selection, operation and setup visibility rules, #2238.

use super::{Arc, Entity, State, lock, path_shown};
use camcraft_app::selection::Selection;

pub(super) struct Shown {
    revision: (u64, u64),
    selection: Selection,
    all: bool,
    hidden: Vec<String>,
    setups: Vec<String>,
    paths: Arc<Vec<Entity>>,
}

pub(crate) fn shown_paths(state: &State) -> Arc<Vec<Entity>> {
    let revision = (state.history.revision().get(), camcraft_app::operation::display_revision(&state.world));
    let cache = &state.frame_cache.paths;
    if let Some(old) = &lock(cache).shown
        && old.revision == revision
        && old.selection == state.selection
        && old.all == state.show_all_paths
        && old.hidden == state.hidden_paths
        && old.setups == state.shown_setups
    {
        return Arc::clone(&old.paths);
    }
    let _span = crate::frame_cost::span("view/paths.build");
    let paths = Arc::new(camcraft_app::setup::operation_order(&state.world)
        .into_iter().filter(|(name, e)| path_shown(state, name, e)).map(|(_, e)| e).collect());
    lock(cache).shown = Some(Shown {
        revision,
        selection: state.selection.clone(),
        all: state.show_all_paths,
        hidden: state.hidden_paths.clone(),
        setups: state.shown_setups.clone(),
        paths: Arc::clone(&paths),
    });
    paths
}

/// Program availability includes hidden paths. Its inputs are independent
/// of the browser eyes and the selection.
pub(crate) fn has_paths(state: &State) -> bool {
    use camcraft_app::model;
    let revision = (state.history.revision().get(), camcraft_app::operation::display_revision(&state.world));
    let cache = &state.frame_cache.paths;
    if let Some((was, answer)) = lock(cache).has_paths && was == revision {
        return answer;
    }
    let _span = crate::frame_cost::span("view/has_paths.build");
    let any = model::named_entities(&state.world).into_iter()
        .filter(|(_, e)| model::is_operation(&state.world, e))
        .any(|(_, e)| model::has_toolpath(&state.world, &e));
    lock(cache).has_paths = Some((revision, any));
    any
}

#[cfg(test)]
#[path = "shown_paths_tests.rs"]
mod tests;
