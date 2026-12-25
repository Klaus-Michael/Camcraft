//! The form seam's number field: SolidCraft's kit number field (#4603)
//! under CamCraft's numeric commit policy (#4658).
//! Provenance: our own commit policy over SolidCraft's public kit API and
//! egui's documented DragValue, Style and output-event APIs.

use std::ops::RangeInclusive;

use egui::emath::Numeric;
use egui::output::OutputEvent;
use egui::style::NumberFormatter;
use egui::{Id, Key, Layout, Response, Role, Ui, Vec2};

/// How a seam number field draws.
#[derive(Clone, Copy)]
pub(in crate::egui_app) struct Field<'s> {
    /// Drag speed, value units per point.
    pub speed: f64,
    /// Unit suffix inside the field (" mm"), or "".
    pub suffix: &'s str,
    /// Fixed decimals of the shown text (the inch lens); `None` shows
    /// egui's number text.
    pub decimals: Option<usize>,
    /// The field's size; `None` keeps the layout's size.
    pub size: Option<Vec2>,
    /// At most this many decimals in the shown text (egui's
    /// `max_decimals`); `None` keeps egui's count from the speed.
    pub max_decimals: Option<usize>,
}

impl Field<'_> {
    /// A field with egui's number text at the layout's size.
    pub(in crate::egui_app) fn new(speed: f64) -> Self {
        Field { speed, suffix: "", decimals: None, size: None, max_decimals: None }
    }
}

/// No range: the model and its commands own the domain (decision 4603).
pub(in crate::egui_app) const UNBOUNDED: RangeInclusive<f64> = f64::NEG_INFINITY..=f64::INFINITY;

/// A field that is not drawn keeps its typed number for this many passes.
pub(super) const KEPT_PASSES: u64 = 2;

/// The text a focused field holds that is not in the draft yet: the kit
/// field's value since focus, and the draft value that it started from.
#[derive(Clone, Copy)]
struct Pending {
    value: f64,
    base: u64,
    pass: u64,
}

/// A focused numeric buffer can contain a change that is not in the draft yet.
pub(in crate::egui_app) fn editing(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<Id>(Id::unique("active_numeric_edit")))
        .is_some_and(|id| ui.memory(|m| m.has_focus(id)))
}

/// A rejected text edit still needs a correction before the form can submit.
pub(super) fn refused(ui: &Ui, id: Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(id.with("numeric_refusal"))).unwrap_or(false)
}

/// Draw the kit number field for `value`. Typed text stays in the field
/// until Enter, Tab or focus loss; Escape drops it. Invalid text never
/// enters the draft and names its refusal. A drag, an arrow step or an
/// AccessKit value writes at once. Text the field showed and that was not
/// edited keeps the exact value (the kit's rule, SolidCraft #24233). A
/// draw never writes: a stored value outside `range` stays until the user
/// edits it, and the edit is clamped to `range`. The response is
/// `changed()` only when `value` was written.
pub(in crate::egui_app) fn add<T: Numeric>(ui: &mut Ui, value: &mut T, range: RangeInclusive<T>, field: Field<'_>) -> Response {
    // The field's id takes the thing that the number belongs to (#8935):
    // the field of the next thing in this place is another field.
    let shift = super::owner::shift(ui);
    ui.skip_ahead_auto_ids(shift);
    let response = add_owned(ui, value, range, field);
    ui.skip_ahead_auto_ids(shift.wrapping_neg());
    response
}

fn add_owned<T: Numeric>(ui: &mut Ui, value: &mut T, range: RangeInclusive<T>, field: Field<'_>) -> Response {
    // Commit on the outside press before later controls read the draft.
    // Earlier toolbar actions defer their draft read until action dispatch.
    let edit_key = ui.next_auto_id().with("numeric_edit");
    if let Some(id) = ui.data(|d| d.get_temp::<Id>(edit_key))
        && ui.memory(|m| m.has_focus(id))
        && let Some(previous) = ui.ctx().read_response(id)
        && ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !previous.rect.contains(p)))
    {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    let (pending_key, typed_key) = (edit_key.with("pending"), edit_key.with("typed"));
    let pass = ui.ctx().cumulative_pass_nr();
    let base = value.to_f64().to_bits();
    // A pending edit ends when the field is gone or the draft changed under it.
    let pending = ui.data(|d| d.get_temp::<Pending>(pending_key)).filter(|p| p.base == base && pass <= p.pass + KEPT_PASSES);
    let mut draft = pending.map_or(*value, |p| T::from_f64(p.value));
    let escape = ui.input(|i| i.key_pressed(Key::Escape));
    let step = ui.input(|i| i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowDown));
    let events = ui.ctx().output(|o| o.events.len());
    let mut response = draw(ui, &mut draft, range.clone(), field);
    if draft.to_f64().to_bits() != base {
        // An edit of a stored out-of-range value: the edit keeps the range.
        draft = clamped(draft, &range);
    }
    if let Some(text) = typed_text(ui, events) {
        ui.data_mut(|d| d.insert_temp(typed_key, text));
    }
    let id = response.id;
    ui.data_mut(|d| d.insert_temp(edit_key, id));
    let focus = ui.memory(|m| m.has_focus(id));
    let moved = draft.to_f64().to_bits() != base;
    let mut commit = moved && (!focus || step);
    if focus {
        ui.data_mut(|d| d.insert_temp(Id::unique("active_numeric_edit"), id));
        let held = if commit { draft.to_f64().to_bits() } else { base };
        ui.data_mut(|d| d.insert_temp(pending_key, Pending { value: draft.to_f64(), base: held, pass }));
    } else {
        let typed = ui.data_mut(|d| {
            d.remove::<Pending>(pending_key);
            d.remove_temp::<String>(typed_key)
        });
        let refusal = id.with("numeric_refusal");
        if pending.is_some() && escape {
            commit = false;
        } else if pending.is_some() || typed.is_some() {
            // The end of a text edit: its last text decides.
            let invalid = typed.is_some_and(|t| solidcraft_ui_kit::parse_number(&t).is_none());
            commit &= !invalid;
            ui.data_mut(|d| d.insert_temp(refusal, invalid));
        } else if commit {
            // A drag or an AccessKit value also supplies a new number.
            ui.data_mut(|d| d.remove::<bool>(refusal));
        }
    }
    let typed = focus && !commit && (moved || ui.data(|d| d.get_temp::<String>(typed_key)).is_some());
    super::owner::drew(ui, id, typed);
    response.flags.remove(egui::response::Flags::CHANGED);
    if commit {
        *value = draft;
        response.mark_changed();
    }
    if refused(ui, id) {
        ui.colored_label(ui.visuals().error_fg_color, "Enter a finite number; previous value kept.");
    }
    response
}

/// The kit field at `field`'s size, with the fixed-decimal text of the
/// inch lens or a decimal cap. The kit reads its text format from the style.
fn draw<T: Numeric>(ui: &mut Ui, draft: &mut T, range: RangeInclusive<T>, field: Field<'_>) -> Response {
    let styled = field.decimals.is_some() || field.max_decimals.is_some();
    let place = |ui: &mut Ui| {
        if let Some(prec) = field.decimals {
            ui.style_mut().number_formatter = NumberFormatter::new(move |n, _| format!("{n:.prec$}"));
        } else if let Some(max) = field.max_decimals {
            ui.style_mut().number_formatter =
                NumberFormatter::new(move |n, d| egui::emath::format_with_decimals_in_range(n, (*d.start()).min(max)..=max));
        }
        // The kit's preserving field: its draw does not clamp a stored value.
        crate::egui_app::layout::kit_number_field_preserving(ui, draft, range, field.speed, field.suffix)
    };
    match (field.size, styled) {
        (Some(size), _) => ui.allocate_ui_with_layout(size, Layout::centered_and_justified(ui.layout().main_dir()), place).inner,
        (None, true) => ui.scope(place).inner,
        (None, false) => place(ui),
    }
}

/// `value` inside `range`, for either order of the range's ends. A NaN
/// gives the low end; no call panics.
fn clamped<T: Numeric>(value: T, range: &RangeInclusive<T>) -> T {
    let (a, b) = (range.start().to_f64(), range.end().to_f64());
    T::from_f64(value.to_f64().max(a.min(b)).min(a.max(b)))
}

/// The last text typed into the field drawn since output event `from`:
/// the field's text input reports each edit with its text.
fn typed_text(ui: &Ui, from: usize) -> Option<String> {
    ui.ctx().output(|o| {
        o.events.iter().skip(from).rev().find_map(|e| match e {
            OutputEvent::ValueChanged(info) if info.role == Role::TextInput => info.current_text_value.clone(),
            _ => None,
        })
    })
}
