//! The WCS-origin-from-pivot rows of a setup's rotary section (#5465):
//! where the setup's WCS origin is from the point its work-turning rotary
//! pivots about (`SetupDef::wcs_from_pivot`, #5455). Not stated is its
//! own state on the page, named in the error colour where the post
//! refuses it; the check box states the figure (it starts at
//! [0, 0, 0], the origin on the pivot, and the page says so) or clears
//! it, and each committed X, Y or Z is one undoable `SetSetupWcsFromPivot`.
//! A figure the command would refuse (not finite, or past
//! `MAX_COORD_MM`) is refused at the field with its reason, in the
//! document unit, and never queued. One drag or one typed number is one
//! command (`xyz_rows.rs`). The rows read the stated figure and the machine's axes only:
//! no derived geometry, nothing to cache (the frame-cost rule, #2238).
//! Provenance: our own page law over `camcraft_app::posting::swing_pivot`;
//! no vendor material consulted.

use egui::{Id, Ui};
use solidcraft_ui_kit::{StatusTone, Text, section as kit_section, status_line, text};

use camcraft_app::machine::Machine;
use camcraft_app::posting::swing_pivot;
use camcraft_app::setup_trunnion::MAX_COORD_MM;
use camcraft_app::units;

use crate::state::{CommandKind, State};

use super::xyz_rows::xyz_rows;

/// The rows' caption.
pub(crate) const PIVOT: &str = "WCS origin from the rotary pivot";
/// The check box that states the figure (or clears it).
pub(crate) const STATE_PIVOT: &str = "This setup states its WCS origin from the rotary pivot";
/// The not-stated state.
pub(crate) const NOT_STATED: &str = "WCS origin from the rotary pivot: not stated";
/// Why the not-stated state matters, where the post refuses it.
pub(crate) const NEEDED: &str =
    "The post refuses this setup's rotary program until it is stated ([0, 0, 0] when the WCS origin is on the pivot).";
/// Where the swing checks do not judge the machine's rotary.
pub(crate) const NOT_NEEDED: &str = "The swing checks do not judge this machine's rotary, so the post does not ask for it.";
/// The zero figure, said in words.
pub(crate) const ON_PIVOT: &str = "X 0, Y 0, Z 0: the WCS origin sits on the pivot.";
/// The hover help of the caption, the check box and the fields.
pub(crate) const HELP: &str = "The WCS origin less a point on the rotary's line (for two rotaries that turn the work, \
     the point where their lines meet), in mm along the document axes (shown in the document unit). \
     [0, 0, 0] when the origin sits on the pivot. The index swing check, and the check of the swept \
     work against the mounting face and fixed fixtures, measure from this point.";
/// The page with no setup to state it on.
pub(crate) const NO_SETUP: &str = "Add a setup to state its WCS origin from the rotary pivot.";

/// The fields' name; one field is `"{FIELD} X"`.
const FIELD: &str = "WCS from pivot";

/// The accessible name of one field (`xyz_rows` builds it the same way).
#[cfg(test)]
pub(crate) fn field_name(axis: &str) -> String {
    format!("{FIELD} {axis}")
}

/// The rows, for setup `ctx` (`None` - the implicit context) on machine `m`.
pub(super) fn rows(ui: &mut Ui, state: &mut State, ctx: Option<&str>, m: &Machine) {
    kit_section(ui, ("rotary-pivot-section", ctx), PIVOT, true, |ui| rows_in(ui, state, ctx, m));
}

fn rows_in(ui: &mut Ui, state: &mut State, ctx: Option<&str>, m: &Machine) {
    let needed = swing_pivot::needed(m);
    let Some(name) = ctx else {
        text(ui, NO_SETUP, Text::Note("pivot-no-setup"));
        if needed {
            text(ui, NEEDED, Text::Note("pivot-needed"));
        }
        return;
    };
    let stated = swing_pivot::stated(&state.world, ctx);
    let refusal = Id::unique(("setup_wcs_from_pivot_refusal", name));
    let send = |state: &mut State, value| {
        state.pending.push_back(CommandKind::SetupWcsFromPivot { setup: name.to_owned(), value });
    };
    let mut on = stated.is_some();
    if super::layout::checkbox(ui, &mut on, STATE_PIVOT).on_hover_text(HELP).changed() {
        ui.data_mut(|d| d.remove::<String>(refusal));
        send(state, on.then_some([0.0; 3]));
    }
    let Some(v) = stated else {
        ui.data_mut(|d| d.remove::<String>(refusal));
        if needed {
            status_line(ui, NOT_STATED, StatusTone::Error);
            text(ui, NEEDED, Text::Note("pivot-needed"));
        } else {
            text(ui, NOT_STATED, Text::Note("pivot-not-stated"));
            text(ui, NOT_NEEDED, Text::Note("pivot-not-needed"));
        }
        return;
    };
    let u = state.units();
    if let Some(next) = xyz_rows(ui, u, FIELD, name, v, Some(HELP)) {
        match swing_pivot::invalid(Some(next)) {
            Some(_) => {
                // In the document unit: the command's own text is in mm.
                let limit = format!("{} {}", units::len(MAX_COORD_MM, u, 0), u.suffix());
                ui.data_mut(|d| d.insert_temp(refusal, format!("Refused: X, Y and Z must each be finite and within ±{limit}. The stated figure is kept.")));
            }
            None => {
                ui.data_mut(|d| d.remove::<String>(refusal));
                send(state, Some(next));
            }
        }
    }
    if let Some(why) = ui.data(|d| d.get_temp::<String>(refusal)) {
        status_line(ui, &why, StatusTone::Error);
    }
    if v == [0.0; 3] {
        text(ui, ON_PIVOT, Text::Note("pivot-on"));
    }
}
