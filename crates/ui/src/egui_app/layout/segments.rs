//! #6302: the seam's choice control. A choice of two to four short
//! options draws as the kit's `segmented`; a choice with long labels, or
//! one that does not fit the room it has, draws as the kit's dropdown
//! (owner decision, 16 Dec 2026). The page gives values, never indexes:
//! this module maps a value to its segment and back, so no page does index
//! maths. A value that matches no option shows none as chosen and is never
//! written; a click on the option already chosen changes nothing. The
//! chosen segment draws in the kit's `form_primary` blue (#7695) where
//! that pair reads at the body tier, set once here for every choice row:
//! no page styles a segment of its own.
//! Provenance: our own adapter over SolidCraft's public kit `segmented`
//! and dropdown (MIT OR Apache-2.0 at the pinned rev); no vendor material.

use egui::{Ui, WidgetText};
use solidcraft_ui_kit::{Segments, segmented, type_face};

use super::kit_menu;

/// The most options one choice draws as segments; a longer list is a menu.
const MAX_SEGMENTS: usize = 8;

/// #7695 (review): the chosen segment draws in the kit's `form_primary`
/// only where its words read at the app's floor. The kit's `segmented`
/// paints the chosen segment in `on_accent` on `form_primary` when its
/// `primary` flag is set, with no contrast check of its own - the kit's
/// own buttons pick a readable ink, the flag does not (upstream gap,
/// #6159). So the flag is set only where that pair reads at
/// `contrast::BODY`; where it does not, the row keeps the kit's pale
/// chosen pair (`selected_ink` on `selected_bg`) until the kit picks a
/// readable ink itself. Every choice row shares this one decision.
pub(super) fn primary_flag(t: &solidcraft_theme::Tokens) -> bool {
    camcraft_ui_kit::contrast::ratio(t.on_accent, t.form_primary) >= camcraft_ui_kit::contrast::BODY
}

/// The #7695 flag for the theme on screen: the choice rows' one call.
/// `chosen_on` is false where the chosen option is not available. The kit
/// draws a disabled segment's words in `form_dim`, which cannot be read on
/// the blue, so a disabled chosen option keeps the pale pair.
pub(crate) fn choice_primary(ui: &Ui, chosen_on: bool) -> bool {
    chosen_on && ui.is_enabled() && primary_flag(&solidcraft_theme::Tokens::get())
}

/// One option of a choice: the value it writes, its words and, when the
/// option is not available, the reason (shown on hover; the option stays
/// visible and writes nothing).
#[derive(Clone, Copy)]
pub(crate) struct Seg<'a, V> {
    pub value: V,
    pub label: &'a str,
    pub off: Option<&'a str>,
}

impl<'a, V> Seg<'a, V> {
    pub(crate) fn new(value: V, label: &'a str) -> Self {
        Self { value, label, off: None }
    }

    /// The same option, not available for `why`. No page of this slice
    /// has an unavailable option yet; the tests pin the behaviour.
    #[allow(dead_code)]
    pub(crate) fn off(self, why: Option<&'a str>) -> Self {
        Self { off: why, ..self }
    }
}

/// How a choice takes its room.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Look {
    /// Segments of equal width across the room left (a kit row's control
    /// column); a menu when they do not fit.
    Fill,
    /// Segments at their own width (a plain line); a menu when they do not
    /// fit the line.
    Inline,
    /// Always the dropdown (long labels).
    Menu,
}

/// A plain line for a label and a choice: the line is as tall as the
/// kit's segments from its first widget on, so the label is centred on the
/// segments and not on a shorter default row. `wrapped` lets the line
/// break when the room is short.
pub(crate) fn choice_line<R>(ui: &mut Ui, wrapped: bool, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let add = |ui: &mut Ui| {
        ui.set_min_height(solidcraft_ui_kit::row_height());
        add(ui)
    };
    if wrapped { ui.horizontal_wrapped(add) } else { ui.horizontal(add) }
}

/// Draw `opts` as one choice named `name` (the row's words; a dropdown takes
/// it as its accessible name; each segment is named by its own words) and write the value of a pick. True when the value
/// changed. `name` also keys the controls, so two choices in one `Ui`
/// need two names.
pub(crate) fn kit_segments<V: Copy + PartialEq>(ui: &mut Ui, name: &str, value: &mut V, opts: &[Seg<'_, V>], look: Look) -> bool {
    if opts.is_empty() {
        return false;
    }
    let before = *value;
    let menu = look == Look::Menu || opts.len() > MAX_SEGMENTS || !fits(ui, name, opts, look);
    let picked = ui.scope_builder(egui::UiBuilder::new().id_salt(("kit_segments", name)), |ui| {
        if menu { menu_pick(ui, name, before, opts, look) } else { segment_pick(ui, before, opts, look) }
    });
    match picked.inner {
        Some(v) if v != before => {
            *value = v;
            true
        }
        _ => false,
    }
}

/// The width the segments need, against the room the line has. The same
/// sums as the kit's own check; the kit's fallback is never taken, so the
/// menu always has a name.
fn fits(ui: &Ui, name: &str, opts: &[Seg<'_, impl Copy>], look: Look) -> bool {
    let t = solidcraft_theme::Tokens::get();
    // The width follows the words, the look and the font only: it is kept
    // between frames and measured again when one of them changes, so a
    // still frame allocates nothing here.
    let key = ui.scope_id().with(("kit_segments_need", name));
    let stamp = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (look as u8, t.font_label.to_bits(), ui.ctx().pixels_per_point().to_bits()).hash(&mut hasher);
        for o in opts {
            o.label.hash(&mut hasher);
        }
        hasher.finish()
    };
    let kept: Option<(u64, f32)> = ui.data(|d| d.get_temp(key));
    let need = match kept {
        Some((same, need)) if same == stamp => need,
        _ => {
            let font = type_face::semibold(t.font_label);
            let widths = opts.iter().map(|o| ui.painter().layout_no_wrap(o.label.to_owned(), font.clone(), t.form_ink).size().x);
            let need = if look == Look::Fill {
                (widths.fold(0.0_f32, f32::max) + 2.0 * t.space_8) * opts.len() as f32
            } else {
                widths.map(|w| w.ceil() + t.space_16).sum()
            };
            ui.data_mut(|d| d.insert_temp(key, (stamp, need)));
            need
        }
    };
    solidcraft_ui_kit::fits_steadily(ui, ("kit_segments_fit", name), need, solidcraft_ui_kit::dimension(ui.available_width()))
}

fn segment_pick<V: Copy + PartialEq>(ui: &mut Ui, before: V, opts: &[Seg<'_, V>], look: Look) -> Option<V> {
    let n = opts.len();
    let labels: [&str; MAX_SEGMENTS] = std::array::from_fn(|i| opts.get(i).map_or("", |o| o.label));
    // Every option stays in `enabled`: a non-empty list switches the kit's
    // own dropdown fallback off (this module decides that itself).
    let enabled: [bool; MAX_SEGMENTS] = std::array::from_fn(|i| opts.get(i).is_some_and(|o| o.off.is_none()));
    let states: [bool; MAX_SEGMENTS] = std::array::from_fn(|i| opts.get(i).is_some_and(|o| o.value == before));
    let why: [Option<&str>; MAX_SEGMENTS] = std::array::from_fn(|i| opts.get(i).and_then(|o| o.off));
    let mut at = states[..n].iter().position(|&on| on).unwrap_or(usize::MAX);
    let config = Segments {
        enabled: &enabled[..n],
        disabled_reasons: &why[..n],
        states: &states[..n],
        intrinsic: look == Look::Inline,
        // #7695: the chosen segment draws in the kit's `form_primary` -
        // the SolidCraft Parameters-window blue the tester named - where
        // its words read at the body tier; elsewhere the row keeps the
        // kit's pale pair until the kit picks a readable ink itself.
        primary: choice_primary(ui, enabled[..n].get(at).copied().unwrap_or(true)),
        ..Segments::default()
    };
    let clicked = segmented(ui, &mut at, &labels[..n], config);
    if clicked { opts.get(at).filter(|o| o.off.is_none()).map(|o| o.value) } else { None }
}

fn menu_pick<V: Copy + PartialEq>(ui: &mut Ui, name: &str, before: V, opts: &[Seg<'_, V>], look: Look) -> Option<V> {
    let shown = opts.iter().find(|o| o.value == before).map_or("", |o| o.label);
    let min = if look == Look::Fill { ui.available_width().max(80.0) } else { 120.0 };
    let mut picked = None;
    let mut restore_focus = false;
    let r = kit_menu(ui, ("kit_segments_menu", name), shown, min, |ui| {
        for o in opts {
            let on = o.off.is_none();
            let row = ui.add_enabled_ui(on, |ui| ui.selectable_label(o.value == before, WidgetText::from(o.label))).inner;
            let row = match o.off {
                Some(why) => row.on_disabled_hover_text(why),
                None => row,
            };
            if row.clicked() && on {
                picked = Some(o.value);
                restore_focus = !row.clicked_by(egui::PointerButton::Primary);
                ui.close();
            }
        }
    });
    if !name.is_empty() {
        r.ctx.accesskit_node_builder(r.id, |b| b.set_label(name));
    }
    if restore_focus {
        r.request_focus();
        ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    super::shelf_popup::watch(&r);
    picked
}
