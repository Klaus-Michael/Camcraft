//! The Setups page's work-offset picker (#196, #342, #931): which work
//! offset the post writes for the setup's one WCS. It lists offsets
//! `1..=max` of the setup's OWN post (`setup::work_offset_names`), each
//! worded "Work offset n (NAME)" - "Work offset n" when the post gives
//! it no name. It is only the label - the WCS origin, and every height
//! measured from it, stay put.
//! An unset setup IS offset 1 - one entry, stored unset, so the file
//! format is unchanged (#329). A pick queues the undoable
//! `SetSetupWorkOffset`; nothing here writes the world.
//!
//! Provenance: our own UI over RS-274 / ISO 6983 work-offset selection;
//! no vendor material consulted.

use egui::Ui;

use super::layout::kit_menu;

use camcraft_app::post::work_offset::WorkOffsets;
use camcraft_app::setup_offsets;

use crate::state::{CommandKind, State};

/// The least width of this page's dropdowns; one grows to fit its text (#6302).
const PICK_W: f32 = 190.0;

/// The 1-based offset of a stored pick (unset = offset 1).
fn offset_of(slot: Option<usize>) -> u32 {
    u32::try_from(slot.unwrap_or(0)).map_or(u32::MAX, |s| s.saturating_add(1))
}

/// The combo text for a stored pick within the post's table - unset
/// reads like an explicit offset 1. A pick beyond what the post can
/// express says so; the post gate refuses it by setup name.
fn entry_text(t: &WorkOffsets, slot: Option<usize>) -> String {
    let n = offset_of(slot);
    let label = setup_offsets::entry_label(t, n);
    if n > t.max {
        format!("{label} - not on this post")
    } else {
        label
    }
}

/// [`entry_text`] for one setup, read from its own post's table (the
/// tests' view of what the combo shows).
#[cfg(test)]
#[must_use]
pub(super) fn pick_text(world: &flecs_ecs::prelude::World, setup: &str, slot: Option<usize>) -> String {
    entry_text(&camcraft_app::setup::work_offset_names(world, Some(setup)), slot)
}

/// The stored picks the combo lists: the post's offsets `1..=max`,
/// plus a stored pick beyond them so it stays visible as itself (never
/// shown as offset 1, and the only entry past the post's range).
fn entries(t: &WorkOffsets, current: Option<usize>) -> Vec<usize> {
    let max = usize::try_from(t.max).unwrap_or(0).min(setup_offsets::MAX_SLOT.saturating_add(1));
    let mut out: Vec<usize> = (0..max).collect();
    if let Some(c) = current.filter(|c| *c >= max) {
        out.push(c);
    }
    out
}

/// A stored pick in the combo's terms: offset 1 (slot 0) and unset are
/// one entry, so both read `None` and choosing offset 1 on either queues
/// nothing.
fn normalized(slot: Option<usize>) -> Option<usize> {
    slot.filter(|i| *i != 0)
}

/// One setup (or setup-free document, #6132) work-offset picker: label,
/// combo, and the queued command when the user picks a different entry.
pub(super) fn picker(ui: &mut Ui, state: &mut State, setup: Option<&str>) {
    let current = normalized(match setup {
        Some(s) => camcraft_app::setup::work_offset(&state.world, s),
        None => camcraft_app::setup::document_work_offset(&state.world),
    });
    let table = camcraft_app::setup::work_offset_names(&state.world, setup);
    let mut chosen = current;
    ui.horizontal(|ui| {
        // #1648: no indent - the row now sits in its own titled group on the WCS page.
        let lab = ui.label("Work offset");
        // The rows are built only while the popup is open (#6302).
        // Fit the card width on small screens (#6132).
        let width = PICK_W.min(ui.available_width()).max(0.0);
        let r = kit_menu(ui, ("setup_wcs", setup.unwrap_or("")), &entry_text(&table, current), width, |ui| {
            for i in entries(&table, current) {
                let w = entry_text(&table, Some(i));
                if ui.selectable_label(chosen == normalized(Some(i)), w).clicked() {
                    chosen = normalized(Some(i));
                }
            }
        })
            .on_hover_text(
                "Which work offset the posted program uses for this setup, as this setup's post \
                 names it. It only names the controller's register - the origin stays where it is placed.",
            );
        // #1119: the row's label is the combo's accessible name.
        let _ = r.labelled_by(lab.id);
    });
    if chosen != current {
        match setup {
            Some(s) => state.pending.push_back(CommandKind::SetSetupWorkOffset {
                setup: s.to_owned(),
                slot: chosen,
            }),
            None => state.pending.push_back(CommandKind::SetDocumentWorkOffset {
                slot: chosen,
            }),
        }
    }
    let mut probe_wcs = camcraft_app::commands::SetSetupProbeWorkOffset::is_enabled(&state.world, setup);
    if ui
        .checkbox(&mut probe_wcs, "Probe work offset")
        .on_hover_text(
            "Add or remove a leading Probe operation for this setup's work offset (G54-G59).",
        )
        .changed()
    {
        state.pending.push_back(CommandKind::SetSetupProbeWorkOffset {
            setup: setup.map(str::to_owned),
            enabled: probe_wcs,
        });
    }
}
