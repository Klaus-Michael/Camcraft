//! Three length fields for one stated point (X, Y, Z), one row for each
//! axis so that they fit a narrow pane: the setup's trunnion pivot and
//! work datum (#3592) and its WCS origin from the rotary pivot (#5465).
//! The rows hold the nose row's draft law (`setup_rotary_page.rs`): while
//! a field is dragged or focused its value is a draft in `ui.data`, and
//! the edited triple is returned once - when the drag stops, on a commit
//! without focus (Enter, Tab), or on an arrow step (the seam field writes
//! a step at once) - so one drag, one typed number or one step is one
//! command and one undo step (#5465 review: a drag sent one command a
//! frame). Focus without typing writes nothing (#5038).
//! Provenance: our own page law over the form seam's number field; no
//! vendor material consulted.

use egui::{Id, Ui};
use solidcraft_ui_kit::row;

use camcraft_app::units::{self, Unit};

use super::fields::numeric::{Field, UNBOUNDED, add};

/// The rows for `value` (mm); the edited triple when one field commits.
/// `what` names the triple for the fields' accessible names
/// (`"{what} X"`), `salt` keeps the drafts of two setups apart, and
/// `help` is each field's hover text.
pub(super) fn xyz_rows(ui: &mut Ui, u: Unit, what: &str, salt: &str, value: [f64; 3], help: Option<&str>) -> Option<[f64; 3]> {
    let mut out = None;
    for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
        let id = Id::unique(("xyz_rows_draft", what, salt, i));
        let mut d = ui.data(|m| m.get_temp::<f64>(id)).unwrap_or_else(|| units::to_display(value[i], u));
        let speed = if u == Unit::Millimeters { 0.1 } else { 0.1 / 25.4 };
        let suffix = format!(" {}", u.suffix());
        let field = Field { suffix: &suffix, ..Field::new(speed) };
        // The kit row draws the short label; the field keeps the full name.
        let short = what.rsplit(' ').next().unwrap_or(what);
        let label = format!("{}{} {axis}", short[..1].to_uppercase(), &short[1..]);
        let mut resp = row(ui, &label, |ui| add(ui, &mut d, UNBOUNDED, field));
        resp = super::fields::named(resp, &format!("{what} {axis}"));
        if let Some(help) = help {
            resp = resp.on_hover_text(help);
        }
        if resp.dragged() || resp.has_focus() {
            ui.data_mut(|m| m.insert_temp(id, d));
        }
        // An arrow step writes while the field has focus: it commits at
        // once, as main's rows did (#5465 delta review).
        if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
            ui.data_mut(|m| m.remove::<f64>(id));
            let mm = units::from_display(d, u);
            if (mm - value[i]).abs() > 1e-9 {
                let mut next = value;
                next[i] = mm;
                out = Some(next);
            }
        }
        // #5268: a field that is neither focused nor dragged holds no draft.
        if !resp.has_focus() && !resp.dragged() {
            ui.data_mut(|m| m.remove::<f64>(id));
        }
    }
    out
}
