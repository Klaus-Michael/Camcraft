//! #7534: the editable rows of the Operation graph (the maintainer's order
//! "we need to make the inputs editable now so it affects the operation
//! generation correctly"). A row whose port names a [`Param`] draws the
//! Properties panel's own field for that value: the same number field
//! (commit on Enter, Tab or focus loss; Escape drops the text; text that
//! is no finite number is refused at the field), the same unit lens, the
//! same combos and names.
//!
//! A committed value never writes the world here. The copy of the
//! parameters goes to the `EditOperationParams` constructor first, the
//! check of the panel's Apply: a refusal shows at the field in the panel's
//! words and nothing is queued; an accepted copy is queued by the pane as
//! the panel's own `CommandKind::EditOperationParams`, so the undo step,
//! the stale mark and the refusal at the drain are the panel's.
//! Provenance: our own rows over our own panel fields; no vendor material.

use egui::{Id, RichText, Ui};

use camcraft_app::machining2d::PassStart;
use camcraft_app::operation::OpParams;
use camcraft_app::operation::stage_edit::{self, Param, Value};
use camcraft_app::operation::stage_ports::Port;
use camcraft_app::units::Unit;

use super::super::fields::{combo, num, num_feed, num_unit, numeric};
use super::super::lead_page::{ENTRY_KINDS, entry_idx, entry_of};
use super::super::pass_start_row::pass_start_names;

/// The words of a refusal, as the panel's Apply says them at the drain.
#[must_use]
pub(crate) fn refusal_text(err: &impl core::fmt::Display) -> String {
    format!("parameters not updated: {err}")
}

/// What the rows of one frame can edit: the operation as stored, and the
/// one edit that the user committed in this frame (already checked).
pub(crate) struct EditCx<'a> {
    /// The panel's Apply check of a copy (the caller runs the
    /// `EditOperationParams` constructor on the world): `Err` holds the
    /// refusal words of [`refusal_text`]. The pane never names the world.
    pub(crate) check: &'a dyn Fn(&OpParams) -> Result<(), String>,
    pub(crate) operation: &'a str,
    pub(crate) params: &'a OpParams,
    pub(crate) unit: Unit,
    pub(crate) commit: Option<OpParams>,
}

/// The egui id that keeps the refusal of one row.
pub(crate) fn refusal_id(operation: &str, p: Param) -> Id {
    Id::unique("op-graph-refusal").with(operation).with(p)
}

/// The refusal that the row of `p` shows, if any.
pub(crate) fn refusal(ui: &Ui, operation: &str, p: Param) -> Option<String> {
    ui.data(|d| d.get_temp::<String>(refusal_id(operation, p)))
}

/// Draw the field of `value`; `Some` is the value the user committed.
fn field(ui: &mut Ui, unit: Unit, p: Param, value: Value) -> Option<Value> {
    match value {
        Value::Length(v) => {
            let mut x = v;
            num(ui, unit, &mut x);
            (x.to_bits() != v.to_bits()).then_some(Value::Length(x))
        }
        Value::Feed(v) => {
            let mut x = v;
            num_feed(ui, unit, &mut x);
            (x.to_bits() != v.to_bits()).then_some(Value::Feed(x))
        }
        Value::Ratio(v) => {
            // The panel's Optimal load field: a percent of the diameter.
            let mut pct = v * 100.0;
            let f = numeric::Field { suffix: " %", max_decimals: Some(2), ..numeric::Field::new(0.1) };
            numeric::add(ui, &mut pct, numeric::UNBOUNDED, f).changed().then_some(Value::Ratio(pct / 100.0))
        }
        Value::Angle(v) => {
            let mut x = v;
            num_unit(ui, &mut x, "°");
            (x.to_bits() != v.to_bits()).then_some(Value::Angle(x))
        }
        Value::Flag(b) => {
            let mut x = b;
            let r = ui.checkbox(&mut x, "");
            let r = super::super::layout::name_by_row(ui, r);
            r.changed().then_some(Value::Flag(x))
        }
        Value::Height(h) => {
            if !h.is_fixed() {
                ui.label(RichText::new(format!("{} +", h.reference)).weak());
            }
            let mut x = h.offset;
            num(ui, unit, &mut x);
            (x.to_bits() != h.offset.to_bits()).then_some(Value::Height(camcraft_app::operation::Height { offset: x, ..h }))
        }
        Value::Start(s) => {
            let names = pass_start_names();
            let before = PassStart::ALL.iter().position(|x| *x == s).unwrap_or(0);
            let mut idx = before;
            combo(ui, &format!("op-graph.{p:?}"), &mut idx, &names);
            (idx != before).then(|| PassStart::ALL.get(idx).copied().map(Value::Start)).flatten()
        }
        Value::Entry(e) => {
            let before = entry_idx(e);
            let mut idx = before;
            combo(ui, &format!("op-graph.{p:?}"), &mut idx, &ENTRY_KINDS);
            (idx != before).then(|| Value::Entry(entry_of(idx)))
        }
    }
}

/// One editable row: the short label (its hover says where the value
/// comes from and what it means) and the panel's field. A refusal of the
/// last commit shows under it. Returns false when the stored operation has
/// no such value now (the caller draws the read-only row instead).
pub(crate) fn row(ui: &mut Ui, cx: &mut EditCx<'_>, port: &Port, p: Param) -> bool {
    let Some(value) = stage_edit::read(cx.params, p) else { return false };
    let (op, unit) = (cx.operation, cx.unit);
    let committed = ui
        .horizontal(|ui| {
            let label = ui.add(egui::Label::new(port.label()).selectable(false)).on_hover_text(port.tip());
            // The field takes the label as its accessible name (#1119).
            super::super::layout::named_by(ui, label.id, |ui| field(ui, unit, p, value))
        })
        .inner;
    if let Some(next) = committed.and_then(|v| stage_edit::write(cx.params, p, v)) {
        match (cx.check)(&next) {
            Ok(()) => {
                ui.data_mut(|d| {
                    d.remove::<String>(refusal_id(op, p));
                });
                cx.commit = Some(next);
            }
            Err(why) => {
                ui.data_mut(|d| d.insert_temp(refusal_id(op, p), why));
            }
        }
    }
    if let Some(why) = refusal(ui, op, p) {
        ui.set_max_width(260.0);
        ui.add(egui::Label::new(RichText::new(why).color(ui.visuals().error_fg_color)).wrap());
    }
    true
}
