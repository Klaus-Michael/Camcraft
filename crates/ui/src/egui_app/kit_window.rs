//! Closable windows on SolidCraft's kit `Window` frame (#5958): Help's
//! Tips and Keyboard shortcuts, the Panel setups window and the AI key
//! entry. The kit draws the title row, its close button, the bounded body
//! and the footer; the bodies stay CamCraft's.
//! Provenance: our own glue over the SolidCraft ui-kit `panel::Window`
//! (public crate); no HSMWorks material involved.

use egui::{Context, Id, Key, LayerId, Modifiers, Order, Ui};
use solidcraft_ui_kit::Action;

/// The kit window's width in kit card units for a body about `px` points
/// wide: the kit card is a fixed width, set in card units.
pub(crate) fn cards(px: f32) -> f32 {
    let card = solidcraft_theme::Tokens::get().form_card_width.max(1.0);
    (px / card).max(1.0)
}

/// A closable window with no footer (the kit's `show_body`). It returns
/// true when the user closed it this frame: the title row's close button,
/// or Escape while it is the top window. The kit's `show_body` handles no
/// key, so Escape is ours (a kit gap, noted for the SolidCraft proposal).
pub(crate) fn closable(
    ctx: &Context,
    id: Id,
    (icon, title): (&str, &str),
    width: f32,
    body: impl FnOnce(&mut Ui),
) -> bool {
    super::icons::ensure_kit_icons();
    #[cfg(test)]
    test_theme(ctx);
    let closed = solidcraft_ui_kit::Window::new(id, icon, title)
        .cards(cards(width))
        .show_body(ctx, |ui| {
            wrap_text(ui);
            body(ui);
        });
    closed || escape_closes(ctx, id)
}

/// Test harnesses that draw one window directly have no shell to install the
/// kit's faces: install them once per context.
#[cfg(test)]
fn test_theme(ctx: &Context) {
    let done = Id::unique("kit-window-test-theme");
    if ctx.data(|d| d.get_temp::<bool>(done)).is_none() {
        super::theme::apply(ctx);
        ctx.data_mut(|d| d.insert_temp(done, true));
    }
}

/// A closable editor window over a draft the user is typing (#5958).
/// Only the title row's close closes it: no key does, so a press cannot
/// throw the draft away. It consumes no key either: Escape stays for the
/// window or prompt on top of it (the shell draws the editors before
/// them), and Enter is consumed only when a footer exists, where it must
/// not pick the primary action (the kit's `fields` form). `footer` is the
/// primary action and an optional second one (an empty primary draws no
/// footer). A footer's Escape answer (`Action::Cancel`) is ignored by the
/// callers. Returns whether the title row's close was clicked, and which
/// footer action was clicked this frame.
pub(crate) fn editor(
    ctx: &Context,
    id: Id,
    (icon, title): (&str, &str),
    width: f32,
    footer: (&str, Option<&str>),
    body: impl FnOnce(&mut Ui),
) -> (bool, Action) {
    super::icons::ensure_kit_icons();
    let window = solidcraft_ui_kit::Window::new(id, icon, title).cards(cards(width)).actions(footer.0, "", footer.1);
    let window = if footer.0.is_empty() { window } else { window.fields() };
    window.show(ctx, true, body)
}

/// The sizes of a resizable editor window (#7413): the size it opens at
/// and the smallest size the user can drag it to.
#[derive(Clone, Copy)]
pub(crate) struct Sizes {
    pub(crate) default: egui::Vec2,
    pub(crate) min: egui::Vec2,
}

/// A closable editor window that the user can resize (#7413): the kit's
/// card frame and title row over a body that scrolls inside the size the
/// user gave it. The kit has no resizable window (#6159, kit gap 2); the
/// window itself is built in `window_chrome::kit_resizable`. Like
/// [`editor`], only the title row's close closes it, and it takes no key.
/// It opens above `clear` (the Issues card or its pill, which stays in
/// sight). egui keeps the size in its memory under `id`, so a
/// window closed and opened again in the same session opens at the size
/// the user left it. Returns whether the title row's close was clicked.
pub(crate) fn resizable_editor(ctx: &Context, id: Id, (icon, title): (&str, &str), sizes: Sizes, clear: Option<egui::Rect>, body: impl FnOnce(&mut Ui)) -> bool {
    super::icons::ensure_kit_icons();
    let t = solidcraft_theme::Tokens::get();
    let (window, frame) = super::window_chrome::kit_resizable(ctx, id, title, (sizes.default, sizes.min), clear);
    let mut close = false;
    window.show(ctx, |ui| {
        solidcraft_ui_kit::scope(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            solidcraft_ui_kit::panel::header(ui, icon, title, || close = true);
            egui::Frame::NONE.inner_margin(t.space_12).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = t.form_gap_y;
                wrap_text(ui);
                egui::ScrollArea::vertical().id_salt("window_body").auto_shrink([false, false]).show(ui, body);
            });
        });
        solidcraft_ui_kit::Container::finish_content(ui, frame);
    });
    close
}

/// A form dialog with a fixed footer (#5958, #6191): the primary action, the
/// closing one and an optional third stay in the kit's footer, so a long
/// body scrolls and its buttons never do. Enter picks nothing (the kit's
/// `fields` form); Escape closes only while the window is the top one.
/// The footer is `(primary, closing, third)`, and the kit sets its order
/// (#6301, the kit order OK / Cancel / Apply as in `kit_prompt`): a caller
/// passes labels, never an order, and draws no buttons of its own.
/// Returns whether the title row's close was clicked, and the footer answer.
pub(crate) fn dialog(
    ctx: &Context,
    id: Id,
    (icon, title): (&str, &str),
    width: f32,
    footer: (&str, &str, Option<&str>),
    valid: bool,
    body: impl FnOnce(&mut Ui),
) -> (bool, Action) {
    super::icons::ensure_kit_icons();
    #[cfg(test)]
    test_theme(ctx);
    let window = solidcraft_ui_kit::Window::new(id, icon, title).cards(cards(width)).actions(footer.0, footer.1, footer.2).fields();
    under_escape_rule(ctx, id, || window.show(ctx, valid, |ui| {
        wrap_text(ui);
        body(ui);
    }))
}

/// A library window (#6570): pages of a fixed size at `card`, the footer's
/// primary and closing action (an empty primary is left out), and `left` in
/// the footer's left slot. Enter picks nothing (the search box has it);
/// Escape closes only while the window is the top one. The kit fixes the
/// primary action before the body draws: the caller reads its subject again
/// when the action comes. Returns whether the title row's close was clicked,
/// and the footer answer.
#[allow(clippy::too_many_arguments)]
pub(crate) fn library(
    ctx: &Context,
    id: Id,
    (icon, title): (&str, &str),
    card: egui::Rect,
    footer: (&str, &str),
    valid: bool,
    body: impl FnOnce(&mut Ui),
    left: impl FnOnce(&mut Ui),
) -> (bool, Action) {
    super::icons::ensure_kit_icons();
    #[cfg(test)]
    test_theme(ctx);
    let window = solidcraft_ui_kit::Window::new(id, icon, title)
        .cards(cards(card.width()))
        .placed(egui::Align2::LEFT_TOP, card.min)
        .actions(footer.0, footer.1, None)
        .fields();
    under_escape_rule(ctx, id, || window.show_with_left(ctx, valid, body, left))
}

/// Hover words for a kit window's primary action, whether it can run or not.
/// The kit's footer gives no response for that button: this hovers over the
/// place that the footer published for it. Call it from the footer's left
/// slot, which the kit draws after its buttons.
pub(crate) fn primary_hint(ui: &mut Ui, words: impl FnOnce() -> String) {
    let Some(rect) = solidcraft_ui_registry::rect_of("dialog:ok") else { return };
    let mut over = ui.new_child(egui::UiBuilder::new().id_salt("primary-hint").max_rect(rect));
    // The slot is clipped to its own room, left of the buttons.
    over.set_clip_rect(rect);
    let id = over.scope_id().with("hover");
    over.interact(rect, id, egui::Sense::hover()).on_hover_ui(|ui| hover_words(ui, &words()));
}

/// The words of a hover, built only while it shows.
pub(crate) fn hover_words(ui: &mut Ui, words: &str) {
    ui.label(words);
}

/// Help and notes in a kit window wrap to its width: the kit's scope cuts
/// a long line with an ellipsis, made for its compact rows.
pub(crate) fn wrap_text(ui: &mut Ui) {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
}

/// Escape closes the window `id` only while it is the top one of the kit
/// windows and no modal is open: one press closes one window, never the
/// one under it.
pub(crate) fn escape_closes(ctx: &Context, id: Id) -> bool {
    note_window(ctx, id);
    is_top(ctx, id) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

/// Show `show`, a kit window with a footer, under the same Escape rule. The
/// kit's footer reads Escape as Cancel without taking it, so a window that
/// is not on top must not see the key, and the top one takes it.
pub(crate) fn under_escape_rule<R>(ctx: &Context, id: Id, show: impl FnOnce() -> R) -> R {
    note_window(ctx, id);
    let top = is_top(ctx, id);
    let held: Vec<egui::Event> = if top {
        Vec::new()
    } else {
        ctx.input_mut(|i| {
            let (escape, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut i.events)
                .into_iter()
                .partition(|e| matches!(e, egui::Event::Key { key: Key::Escape, .. }));
            i.events = kept;
            escape
        })
    };
    let shown = show();
    if top {
        ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    } else if !held.is_empty() {
        ctx.input_mut(|i| i.events.extend(held));
    }
    shown
}

/// The ids of the kit windows the shell has shown: a short list, since
/// each window has one fixed id.
#[derive(Clone, Default)]
struct KitWindows(Vec<Id>);

fn note_window(ctx: &Context, id: Id) {
    ctx.data_mut(|d| {
        let known = d.get_temp_mut_or_default::<KitWindows>(Id::unique("camcraft-kit-windows"));
        if !known.0.contains(&id) {
            known.0.push(id);
        }
    });
}

/// Whether `id` was the topmost of the kit windows shown last frame. Only
/// kit windows count: the viewport's own areas come to the top when they
/// are clicked, and they are no window that Escape closes.
fn is_top(ctx: &Context, id: Id) -> bool {
    let known = ctx.data(|d| d.get_temp::<KitWindows>(Id::unique("camcraft-kit-windows"))).unwrap_or_default();
    let me = LayerId::new(Order::Middle, id);
    ctx.memory(|m| {
        if m.top_modal_layer().is_some() {
            return false;
        }
        let areas = m.areas();
        m.layer_ids()
            .filter(|l| l.order == Order::Middle && known.0.contains(&l.id) && areas.visible_last_frame(l))
            .last()
            == Some(me)
    })
}
