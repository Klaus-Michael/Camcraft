//! The Auto row over the app's one seed law (#6888): `auto_opt` draws a
//! field whose `None` is the derived figure, seeds it from the app law
//! (`operation::auto_seed`) when Auto turns off, and holds the toggle off
//! where that law refuses. Split from `form` - the row and the law it
//! asks, not the property grid - because `form` is at the 400-line law.
//! `mod.rs` re-exports it, so every page keeps calling `layout::auto_opt`.
//! Provenance: our own layout code over egui's checkbox and label (the
//! vendored egui 0.36 docs); no vendor material or text.

use egui::{Checkbox, Label, RichText, Ui};

use camcraft_app::operation::Seed;

use super::form::prop_row;

/// [`auto_value`](super::form::auto_value) for a field the model keeps as an `Option`: `None` is
/// the derived figure. Auto on writes `None`; off seeds `Some(seed)` for
/// `edit` to draw. Returns whether the value moved this frame.
///
/// `seed` is the app's own law (`operation::auto_seed`, #6888): the page
/// never holds a number of its own. Where the law refuses - a kind without
/// the field, or a seed whose datum this operation does not state - a row
/// on Auto keeps its toggle disabled and says why, so no row ever starts
/// from a stand-in figure. A stated row can always go back to Auto.
pub fn auto_opt(
    ui: &mut Ui,
    label: &str,
    toggle: &str,
    v: &mut Option<f64>,
    derived: &str,
    seed: Seed,
    edit: impl FnOnce(&mut Ui, &mut f64),
) -> bool {
    let before = *v;
    #[cfg(test)]
    super::auto_probe::record(label, &seed);
    prop_row(ui, label, |ui| {
        let mut auto = v.is_none();
        // A refusal stops only Auto -> stated (no number to seed), and the
        // note below says why. Back to Auto writes `None`: no seed needed.
        let locked = auto && seed.refusal().is_some();
        let toggle_box = ui.add_enabled(!locked, Checkbox::new(&mut auto, toggle));
        if auto && !locked {
            // #6443: on Auto the toggle is the row's only control.
            super::field_ring::claim_focus(ui, toggle_box.id);
        }
        if toggle_box.changed() {
            *v = if auto { None } else { seed.number().ok() };
        }
        match v {
            Some(x) => edit(ui, x),
            None => {
                let note = match seed.refusal() {
                    Some(why) => why.to_string(),
                    None => derived.to_owned(),
                };
                ui.add_enabled(false, Label::new(RichText::new(note).weak()));
            }
        }
    });
    *v != before
}
