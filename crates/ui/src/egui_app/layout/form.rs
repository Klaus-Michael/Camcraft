//! The property-page form law (user review 2026-11-06: "crammed, hard to
//! understand, hard to read"): every page lays its fields out through
//! these helpers, so the whole operation dialog reads one way -
//!
//! - a property grid: label LEFT in a responsive column, control RIGHT
//!   on the same row, right-aligned and compact ([`prop_row`],
//!   [`check_row`], [`prop_grid`]); since #5962 each row is SolidCraft's
//!   kit row (sibling module `kit_row`), which draws the label and sets the
//!   row's height;
//! - units as a suffix on the value, never in the label
//!   ([`value_with_unit`]);
//! - help as a hover tooltip on the label ([`hint`] attaches it to the
//!   row just drawn), never an inline paragraph;
//! - a field whose 0 means "derived" as an explicit Auto toggle
//!   ([`auto_value`]) - Auto on writes the model's 0, so the params and
//!   the commands stay exactly what they were;
//! - concept groups, collapsible, an optional feature's group enabled by
//!   a checkbox in its header ([`group`]);
//! - a one-line coloured status banner that expands on click
//!   (`status_banner`) and a bottom action bar (`action_bar`), in
//!   the sibling module `status`.
//!
//! Every helper is immediate-mode layout only: it edits the `&mut` it is
//! handed (the page's draft), never the world - the pages' commands stay
//! the one way a change lands (AGENTS.md, "Everything Is a Command").
//!
//! Provenance: our own layout code over egui's Grid / CollapsingState /
//! layouts (the vendored egui 0.36 docs) and SolidCraft's public kit row
//! (MIT OR Apache-2.0 at the pinned rev; decision 655); the label-left
//! property grid is the generic pattern of desktop property inspectors.
//! No vendor material, strings or layouts copied.

use egui::{Label, Response, RichText, Ui, Vec2};

use super::kit_row::{self, label_floor, label_gap, label_width};
use super::row_name::name_by_row;

/// A compact control's width (combos, numbers).
pub const CTRL_W: f32 = 96.0;
/// Space between two groups.
pub const GROUP_GAP: f32 = 6.0;

/// The label column of a row in `ui` whose controls take `ctrl_w`.
fn column(ui: &Ui, ctrl_w: f32) -> f32 {
    label_width(solidcraft_ui_kit::dimension(ui.available_width()), ctrl_w)
}

/// One property row on the kit's row: `label` in the label column,
/// `add`'s controls at the right. The label's full text rides its hover (a
/// truncated label never hides its name). The seam's controls drawn by
/// `add` take the label as their accessible name ([`name_by_row`]).
pub fn prop_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    searched_row(ui, label, None, add)
}

/// [`prop_row`] for a row of several controls `ctrl_w` wide in all (#5502:
/// a height row's reference and offset): the label takes the rest of the
/// row. Every control `add` draws is named by the label, as in `prop_row`.
pub fn prop_row_wide<R>(ui: &mut Ui, label: &str, ctrl_w: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let w = (solidcraft_ui_kit::dimension(ui.available_width()) - label_gap() - ctrl_w).max(0.0);
    kit_row::row(ui, label, w, None, add).0
}

/// A small result line under a [`prop_row_wide`] row, at the indent of its
/// control column (`ctrl_w` wide), in `ink` (#5502: a height's resolved Z).
/// It wraps; it is never cut.
pub fn row_result(ui: &mut Ui, text: &str, ink: egui::Color32, ctrl_w: f32) {
    ui.horizontal(|ui| {
        let indent = (ui.available_width() - ctrl_w).max(0.0);
        ui.add_space(indent);
        ui.add(Label::new(RichText::new(text).small().color(ink)).wrap());
    });
}

/// [`prop_row`] with its help as the label's hover tooltip.
pub fn prop_row_hint<R>(ui: &mut Ui, label: &str, help: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    searched_row(ui, label, Some(help), add)
}

/// One seam row on the kit row, with the command search's hooks (#6443):
/// a row that the search asked for scrolls into view, and its first
/// control takes the focus.
fn searched_row<R>(ui: &mut Ui, label: &str, tip: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    let w = column(ui, CTRL_W);
    let found = super::field_find::take(ui.ctx(), label);
    super::field_ring::want_focus(ui, found);
    let (out, control) = kit_row::row(ui, label, w, tip, add);
    super::field_ring::want_focus(ui, false);
    if found {
        ui.scroll_to_rect(control, Some(egui::Align::Center));
    }
    out
}

/// A property row whose control is the kit's single-line text field
/// (#5962 slice 2), named by the row's label (#1119). The field fills the
/// row's control column, as the kit's fields do; `width` is its width only
/// where no kit row gives a column. `id_salt` keeps its identity.
pub fn text_row(ui: &mut Ui, label: &str, text: &mut String, id_salt: &str, width: f32) -> Response {
    prop_row(ui, label, |ui| {
        let size = Vec2::new(super::field_width(ui, width), solidcraft_ui_kit::row_height());
        let r = ui.push_id(id_salt, |ui| ui.allocate_ui(size, |ui| solidcraft_ui_kit::text_field_reserving(ui, text, "", 0.0).1).inner).inner;
        name_by_row(ui, r)
    })
}

/// A checkbox as a property row: the caption is the row's label, the
/// box sits in the control column. Returns the box's response (callers
/// read `.changed()`).
pub fn check_row(ui: &mut Ui, label: &str, v: &mut bool) -> Response {
    super::solidcraft_check_row(ui, label, v)
}

pub(super) fn check_row_with(
    ui: &mut Ui,
    label: &str,
    v: &mut bool,
    draw_box: impl FnOnce(&mut Ui, &mut bool) -> Response,
) -> Response {
    let left = ui.cursor().left();
    let caption = ui.next_auto_id().with("camcraft.form.check_caption");
    let w = column(ui, CTRL_W);
    let (mut r, control) = kit_row::row(ui, label, w, None, |ui| draw_box(ui, v));
    // The caption toggles the box, as a check box's caption does. The kit
    // row names the box by the caption.
    let caption_rect = egui::Rect::from_min_max(egui::pos2(left.min(control.left()), control.top()), egui::pos2(control.left(), control.bottom()));
    let hit = ui.interact(caption_rect, caption, egui::Sense::click());
    if hit.enabled() && hit.clicked() {
        *v = !*v;
        r.mark_changed();
        ui.ctx().request_repaint();
    }
    r
}

/// Attach `help` as the hover tooltip of the label of the row drawn last
/// this frame (the kit row shows it from the next frame on); with no row
/// drawn yet this frame, it shows as a small dimmed line.
pub fn hint(ui: &mut Ui, help: &str) {
    if !kit_row::hint_last_row(ui, help) {
        ui.label(RichText::new(help).small().weak());
    }
}

/// A dimmed caption under a row - the ONE consequence line a safety rule
/// may keep visible (e.g. what stands in when an entry cannot fit).
pub fn consequence(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        let indent = column(ui, CTRL_W) + label_gap();
        ui.add_space(indent);
        ui.add(Label::new(RichText::new(text).small().weak()).wrap());
    });
}

/// As `consequence`, for a note of several sentences that stands under a
/// tab bar, not under one row: it wraps across the full form width. In the
/// value column alone, a long note at the SolidCraft type sizes takes
/// twice the lines and pushes the next section header out of the pane
/// (#659, PR 4 at 1366 px).
pub fn consequence_wide(ui: &mut Ui, text: &str) {
    ui.add(Label::new(RichText::new(text).small().weak()).wrap());
}

/// A two-column property grid (label | control) for pages that draw
/// their rows inside one `egui::Grid`: `add` calls `ui.end_row()` after
/// each row. The label column keeps the rows' floor ([`label_floor`]).
pub fn prop_grid<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(label_floor())
        .spacing(Vec2::new(ui.spacing().item_spacing.x, 4.0))
        .striped(false)
        .show(ui, add)
        .inner
}

/// What a [`group`] call drew: whether its header checkbox flipped this
/// frame, and the body's answer when the body was open (and enabled).
pub struct GroupOut<R> {
    pub toggled: bool,
    pub inner: Option<R>,
}

/// A titled, collapsible concept group (open by default). With
/// `enabled`, the header carries the checkbox that switches the whole
/// optional feature on or off; an off group draws no body (nothing it
/// would hold applies).
pub fn group<R>(
    ui: &mut Ui,
    title: &str,
    enabled: Option<&mut bool>,
    add: impl FnOnce(&mut Ui) -> R,
) -> GroupOut<R> {
    group_open(ui, title, enabled, true, add)
}

/// [`group`] with its first-frame open state (`default_open`).
pub fn group_open<R>(
    ui: &mut Ui,
    title: &str,
    enabled: Option<&mut bool>,
    default_open: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> GroupOut<R> {
    group_inner(ui, title, enabled, default_open, None, add)
}

/// [`group`] whose header switch carries a custom hover tooltip.
pub fn group_tip<R>(
    ui: &mut Ui,
    title: &str,
    enabled: Option<&mut bool>,
    switch_tip: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> GroupOut<R> {
    group_inner(ui, title, enabled, true, Some(switch_tip), add)
}

/// The egui id of the group `title` in this ui: the one place that names it,
/// so a page that reads or sets a group's fold state cannot drift from it.
#[must_use]
pub fn group_id(ui: &Ui, title: &str) -> egui::Id {
    ui.make_persistent_id(("camcraft.group", title))
}

/// Whether the group `title` of this ui shows its body now: its fold is
/// open (the state [`group`] keeps; `default_open` is the group's first-frame
/// state) and, with a header switch, `switch_on`. A page reads it to put a
/// one-line summary under a closed group (#6369).
#[must_use]
pub fn group_body_shown(ui: &Ui, title: &str, switch_on: bool, default_open: bool) -> bool {
    switch_on && fold_open(ui.ctx(), group_id(ui, title), default_open)
}

/// The fold of the group under `id`, the one reader of it: the kit
/// section's bool first (#5962), then the old heading's egui collapsing
/// state, then `default_open`.
#[must_use]
pub fn fold_open(ctx: &egui::Context, id: egui::Id, default_open: bool) -> bool {
    ctx.data_mut(|d| d.get_persisted::<bool>(id))
        .or_else(|| egui::collapsing_header::CollapsingState::load(ctx, id).map(|s| s.is_open()))
        .unwrap_or(default_open)
}

fn group_inner<R>(
    ui: &mut Ui,
    title: &str,
    enabled: Option<&mut bool>,
    default_open: bool,
    switch_tip: Option<&str>,
    add: impl FnOnce(&mut Ui) -> R,
) -> GroupOut<R> {
    let id = group_id(ui, title);
    // #5962: a group without a header switch is the kit's section. The kit
    // has no header checkbox yet, so a switched group keeps the drawing
    // below (a gap to propose to SolidCraft). Where the kit's semibold face
    // is not bound (a context without the theme's fonts), the heading below
    // draws instead: egui paints no glyphs for a family with no faces.
    let semibold = egui::FontFamily::Name(solidcraft_ui_kit::type_face::SEMIBOLD_FAMILY.into());
    let kit_faces = ui.ctx().fonts(|f| f.definitions().families.get(&semibold).is_some_and(|v| !v.is_empty()));
    if enabled.is_none() && kit_faces {
        // The kit keeps the fold as a bool under the same key; the fold the
        // old heading stored carries over once.
        let ctx = ui.ctx().clone();
        if ctx.data_mut(|d| d.get_persisted::<bool>(id)).is_none() {
            let open = fold_open(&ctx, id, default_open);
            ctx.data_mut(|d| d.insert_persisted(id, open));
        }
        let inner = solidcraft_ui_kit::section_with_key(ui, id, title, default_open, |ui| super::field_ring::in_group(ui, id, add));
        ui.add_space(GROUP_GAP);
        return GroupOut { toggled: false, inner };
    }
    let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
    let mut toggled = false;
    let mut on = true;
    let mut title_clicked = false;
    let mut header = state.show_header(ui, |ui| {
        if let Some(e) = enabled {
            let tip = switch_tip.map_or_else(|| format!("use {title}"), str::to_owned);
            let r = ui.checkbox(e, "").on_hover_text(tip);
            // #1122: the switch has no visible caption (the title beside
            // it is the group's), so it takes its name here: a screen
            // reader read only "check box".
            r.ctx.accesskit_node_builder(r.id, |node| node.set_label(format!("Use {title}")));
            toggled = r.changed();
            on = *e;
        }
        // The title folds the group as the arrow does: a header that names
        // a group reads as its handle.
        title_clicked = ui
            .add(Label::new(RichText::new(title).strong()).sense(egui::Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked();
    });
    if title_clicked {
        header.toggle();
    }
    let body = header.body(|ui| {
        if on {
            Some(egui::Frame::NONE.inner_margin(egui::Margin { left: 2, right: 0, top: 0, bottom: 2 }).show(ui, |ui| super::field_ring::in_group(ui, id, add)).inner)
        } else {
            None
        }
    });
    ui.add_space(GROUP_GAP);
    GroupOut { toggled, inner: body.2.and_then(|b| b.inner) }
}

/// A number with its unit as a suffix inside the field; returns the
/// response (`changed()` on an edit).
pub fn value_with_unit(ui: &mut Ui, v: &mut f64, unit: &str, speed: f64) -> Response {
    use super::super::fields::numeric;
    let suffix = if unit.is_empty() { String::new() } else { format!(" {unit}") };
    let size = Vec2::new(super::field_width(ui, CTRL_W), ui.spacing().interact_size.y);
    let field = numeric::Field { suffix: &suffix, size: Some(size), ..numeric::Field::new(speed) };
    let r = numeric::add(ui, v, numeric::UNBOUNDED, field);
    name_by_row(ui, r)
}

/// The toggle for a field whose 0 means "derived" (or "no limit"): the
/// box captioned `toggle` ("Auto", "No limit") on writes 0 - the model's
/// own sentinel - and shows `derived` dimmed in place of the number; off
/// seeds `seed` for the user to edit, drawn by `edit`. Returns whether
/// the value moved this frame.
pub fn auto_value(
    ui: &mut Ui,
    label: &str,
    toggle: &str,
    v: &mut f64,
    derived: &str,
    seed: f64,
    edit: impl FnOnce(&mut Ui, &mut f64),
) -> bool {
    let before = *v;
    prop_row(ui, label, |ui| {
        // The model's 0 is the Auto sentinel, and the keys "0", "0." and
        // "0.5" all read as 0 on the way to a value (#2178). While the
        // user types in the edit field, a 0 therefore stays manual: the
        // hold lasts until the field loses focus.
        let hold = ui.make_persistent_id(("camcraft.auto_value_hold", label));
        let held: bool = ui.data(|d| d.get_temp(hold)).unwrap_or(false);
        let mut auto = *v == 0.0 && !held;
        let toggle_resp = ui.checkbox(&mut auto, toggle);
        if toggle_resp.changed() {
            *v = if auto { 0.0 } else { seed };
            ui.data_mut(|d| d.remove_temp::<bool>(hold));
        }
        if auto {
            ui.add_enabled(false, Label::new(RichText::new(derived).weak()));
        } else {
            edit(ui, v);
            let editing = ui.memory(|m| m.focused()).is_some_and(|f| f != toggle_resp.id);
            if editing {
                ui.data_mut(|d| d.insert_temp(hold, true));
            } else {
                ui.data_mut(|d| d.remove_temp::<bool>(hold));
            }
        }
    });
    *v != before
}
