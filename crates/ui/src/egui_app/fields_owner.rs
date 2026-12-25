//! The owner of a number field: the operation, the tool, the holder, the
//! setup or the machine that its number belongs to. A number field keeps its
//! typed text, its pending number and its refusal in egui's data under an id
//! that comes from where it is drawn, and two things of one kind draw the
//! same fields in the same place. So a page that edits a named thing draws
//! inside [`owned`], its number fields take the thing into their ids, and a
//! number that was typed for one thing never gets to the next one (#8935).
//! Only the number fields do: the scroll, the groups and the tabs of a page
//! stay as the user left them. A typed number whose field went away
//! before it got to its draft is not applied, and [`left_behind`] says so.
//! Provenance: our own rule over egui's documented ids; no vendor material.

use egui::{Context, Id, Ui};

/// The page that draws now: its id and its name for the user.
type Owner = (String, String);

/// The field that holds a typed number, the name of its owner, and the pass
/// that drew it last.
type Typed = (Id, String, u64);

fn owner_key() -> Id {
    Id::unique("numeric-field-owner")
}

fn typed_key() -> Id {
    Id::unique("numeric-field-typed")
}

/// Draw `add` for the thing with this `id`. `id` must change when the page
/// goes to another thing, and must stay for a rename; `name` is for the
/// user. An owner inside an owner (a fixture on the page of a setup) counts
/// with both ids.
pub(in crate::egui_app) fn owned<R>(ui: &mut Ui, id: &str, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let outer = ui.data_mut(|d| {
        let outer = d.get_temp::<Owner>(owner_key());
        let id = outer.as_ref().map_or_else(|| id.to_owned(), |(o, _)| format!("{o}|{id}"));
        d.insert_temp::<Owner>(owner_key(), (id, name.to_owned()));
        outer
    });
    let out = add(ui);
    ui.data_mut(|d| match outer {
        Some(outer) => {
            d.insert_temp(owner_key(), outer);
        }
        None => {
            d.remove::<Owner>(owner_key());
        }
    });
    out
}

/// How far the id of a number field moves for the thing that owns it.
pub(super) fn shift(ui: &Ui) -> usize {
    let owner = ui.data(|d| d.get_temp::<Owner>(owner_key()));
    owner.map_or(0, |(id, _)| Id::unique("numeric-field-of").with(id).value() as usize)
}

/// The number field `field` drew: `typed` is whether it holds a typed number
/// that is not in its draft yet.
pub(super) fn drew(ui: &Ui, field: Id, typed: bool) {
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| {
        if typed {
            let name = d.get_temp::<Owner>(owner_key()).map(|(_, name)| name).unwrap_or_default();
            d.insert_temp::<Typed>(typed_key(), (field, name, pass));
        } else if d.get_temp::<Typed>(typed_key()).is_some_and(|(id, ..)| id == field) {
            d.remove::<Typed>(typed_key());
        }
    });
    #[cfg(test)]
    guard::note(ui, field);
}

/// Say in the status line that a typed number was not applied. The status
/// line drew before the windows, so the word needs one more pass.
pub(in crate::egui_app) fn say_left_behind(ctx: &Context, state: &mut crate::state::State) {
    if let Some(word) = left_behind(ctx) {
        *state.status = word;
        ctx.request_repaint();
    }
}

/// The words for a typed number that did not get to its draft because its
/// field is not drawn any more. Asked one time for each pass, after the
/// windows drew.
pub(in crate::egui_app) fn left_behind(ctx: &Context) -> Option<String> {
    let (_, name, pass) = ctx.data(|d| d.get_temp::<Typed>(typed_key()))?;
    let gone = ctx.cumulative_pass_nr().saturating_sub(pass);
    if gone == 0 {
        return None;
    }
    // The number itself is kept for as long: a field that draws again in
    // that time still has it (`numeric::Pending`).
    if gone <= super::numeric::KEPT_PASSES {
        ctx.request_repaint();
        return None;
    }
    ctx.data_mut(|d| d.remove::<Typed>(typed_key()));
    let name = if name.is_empty() { "The page" } else { name.as_str() };
    Some(format!("{name}: the number that was typed there was not applied"))
}

/// The number fields that no page owns, for the test that finds them.
#[cfg(test)]
pub(in crate::egui_app) mod guard {
    use super::{Id, Owner, Ui, owner_key};

    fn key() -> Id {
        Id::unique("numeric-field-without-owner")
    }

    pub(super) fn note(ui: &Ui, field: Id) {
        ui.data_mut(|d| {
            let mut seen = d.get_temp::<(usize, Vec<Id>)>(key()).unwrap_or_default();
            if d.get_temp::<Owner>(owner_key()).is_some() {
                seen.0 = seen.0.saturating_add(1);
            } else if !seen.1.contains(&field) {
                seen.1.push(field);
            }
            d.insert_temp(key(), seen);
        });
    }

    /// How often a field drew with an owner since the last call, and the
    /// fields that drew without one.
    pub(in crate::egui_app) fn take(ctx: &egui::Context) -> (usize, Vec<Id>) {
        ctx.data_mut(|d| d.remove_temp(key())).unwrap_or_default()
    }
}
