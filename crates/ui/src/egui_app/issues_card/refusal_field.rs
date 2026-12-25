//! #6442: the row action of a refusal that names its field. It shows the
//! Properties pane, opens the operation and, when the refusal names a spot,
//! looks at it (the Deviate bar's `frame_at`). The field itself waits for
//! the operation's own page: when that page draws the draft of that
//! operation, it opens the group that holds the field and asks for the row
//! (the field-find of #6443: the page scrolls to the row; a number field
//! also takes the focus). It writes no value: the user corrects the field
//! and generates again. Selecting is the app's ephemeral `Select`, which is
//! not on the undo timeline.
//! Provenance: our own design over the field-find request; no vendor
//! material.

use camcraft_app::model;
use camcraft_app::operation::{self, OpType};
use camcraft_app::schema::Operation;
use camcraft_app::world::{Entity, EntityViewGet, World};
use egui::{Context, Id};

use crate::actions;
use crate::egui_app::layout::field_find;
use crate::egui_app::op_tabs::SEC_GEO;
use crate::state::{CommandKind, LayoutRequest, Panel, State, UiTarget};

/// One field that a refusal can name: the key the generator stores, the
/// kind whose page draws it, and the section that holds the row. The key
/// is the row's label on the page.
const FIELDS: &[(&str, OpType, usize)] = &[("Side", OpType::Chamfer2D, SEC_GEO), ("Side", OpType::Contour, SEC_GEO)];

/// Frames a click waits for its operation's page (the selection lands and
/// the page draws in the next frames). An older want is dropped.
const FRESH_FRAMES: u64 = 10;

/// The row to find and its section, for the stored `key` of an operation
/// of `kind`; `None` when this kind's page has no such row.
fn find(kind: OpType, key: &str) -> Option<(&'static str, usize)> {
    FIELDS.iter().find(|(k, t, _)| *k == key && *t == kind).map(|&(k, _, section)| (k, section))
}

/// The row and section that the stored `key` names on the page of the
/// operation `e`, or `None`. The row chooses its action and the click finds
/// the row with this one lookup. It borrows the operation: no clone.
pub(crate) fn target(w: &World, e: &Entity, key: &str) -> Option<(&'static str, usize)> {
    e.entity_view(w).try_get::<&Operation>(|o| o.params.kind()).and_then(|kind| find(kind, key))
}

/// #6442: the row action of a failed operation: `Correct` when the stored
/// refusal names a field that this operation's page has, else `Regenerate`.
pub(crate) fn fix_of(w: &World, e: &Entity, name: String, key: Option<&str>) -> super::rows::Fix {
    if key.is_some_and(|k| target(w, e, k).is_some()) { super::rows::Fix::Correct(name) } else { super::rows::Fix::Regenerate(name) }
}

/// A click that waits for the page of `op`.
#[derive(Clone)]
struct Want {
    op: String,
    label: &'static str,
    section: usize,
    frame: u64,
}

fn key() -> Id {
    Id::unique("camcraft.refusal_field")
}

/// Open the operation `name` at the field its stored failure names.
pub(crate) fn open(state: &mut State, ctx: &Context, name: &str) {
    actions::target(state, UiTarget::Operation(name.to_owned()));
    state.pending.push_back(CommandKind::Select(Some(name.to_owned())));
    // A folded, closed or hidden Properties pane opens: the field is there.
    state.layout_request = Some(LayoutRequest::Show(Panel::Properties));
    ctx.data_mut(|d| d.remove::<Want>(key()));
    let Some(entity) = model::find_by_name(&state.world, name) else { return };
    let Some(failure) = operation::failure_of(&state.world, &entity) else { return };
    if let Some(at) = failure.at {
        actions::frame_at(state, at);
    }
    let found = failure.field.as_deref().and_then(|k| target(&state.world, &entity, k));
    if let Some((label, section)) = found {
        let want = Want { op: name.to_owned(), label, section, frame: ctx.cumulative_frame_nr() };
        ctx.data_mut(|d| d.insert_temp(key(), want));
    }
}

/// Called by the operation page of `page_op` before it draws its groups:
/// a waiting click for that operation, with the draft of that operation
/// loaded, opens the group of the field and asks for its row. A click for
/// another operation waits; a stale one is dropped. No want: no work.
pub(crate) fn pump(ctx: &Context, state: &mut State, page_op: &str) {
    let Some(want) = ctx.data_mut(|d| d.get_temp::<Want>(key())) else { return };
    if ctx.cumulative_frame_nr().saturating_sub(want.frame) > FRESH_FRAMES {
        ctx.data_mut(|d| d.remove::<Want>(key()));
        return;
    }
    if want.op != page_op || state.op_ui.name != page_op {
        return;
    }
    ctx.data_mut(|d| d.remove::<Want>(key()));
    state.op_tab = want.section;
    // The group opens also when `op_tab` already names it but the user
    // folded it.
    let kind = state.op_ui.params.kind();
    state.op_groups.show_only(kind, want.section);
    field_find::request_row(ctx, want.label, page_op);
}

/// The number of waiting clicks (0 or 1); for the leak pin.
#[cfg(test)]
pub(crate) fn open_wants(ctx: &Context) -> usize {
    usize::from(ctx.data_mut(|d| d.get_temp::<Want>(key())).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_finds_its_row_only_on_the_kind_that_draws_it() {
        assert_eq!(find(OpType::Chamfer2D, "Side"), Some(("Side", SEC_GEO)));
        assert_eq!(find(OpType::Contour, "Side"), Some(("Side", SEC_GEO)));
        assert_eq!(find(OpType::Pocket, "Side"), None, "another kind");
        assert_eq!(find(OpType::Chamfer2D, "Stepdown"), None, "another key");
    }

    fn pass(ctx: &Context) {
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
    }

    fn wait_for(ctx: &Context, op: &str) {
        let want = Want { op: op.to_owned(), label: "Side", section: SEC_GEO, frame: ctx.cumulative_frame_nr() };
        ctx.data_mut(|d| d.insert_temp(key(), want));
    }

    /// The page of another operation, or a draft of another operation,
    /// leaves the click waiting; the page of its operation runs it once.
    #[test]
    fn a_click_runs_only_on_the_page_of_its_operation() {
        let ctx = Context::default();
        let mut state = State::new();
        state.op_tab = 3;
        wait_for(&ctx, "A");
        state.op_ui.name = "B".into();
        pump(&ctx, &mut state, "B");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx), state.op_tab), (1, 0, 3), "another page");
        pump(&ctx, &mut state, "A");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx)), (1, 0), "the draft is still B's");
        state.op_ui.name = "A".into();
        pump(&ctx, &mut state, "A");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx), state.op_tab), (0, 1, SEC_GEO), "its page");
        assert!(field_find::take(&ctx, "Side"));
        pump(&ctx, &mut state, "A");
        assert_eq!(field_find::open_requests(&ctx), 0, "it runs once");
    }

    /// A click whose page never comes is dropped: nothing grows.
    #[test]
    fn a_stale_click_is_dropped() {
        let ctx = Context::default();
        let mut state = State::new();
        wait_for(&ctx, "A");
        for _ in 0..=FRESH_FRAMES {
            pass(&ctx);
        }
        state.op_ui.name = "A".into();
        pump(&ctx, &mut state, "A");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx)), (0, 0));
    }
}
