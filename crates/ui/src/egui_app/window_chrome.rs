//! A floating window's own title row (#698): a collapse arrow, the title
//! and a close button whose hover reads like the OS window's caption
//! buttons - a theme-grey fill behind the arrow, a red fill and a white
//! cross behind close. egui's built-in title bar paints those glyphs bare
//! (no hover fill), so on the light theme a hovered glyph only changed
//! ink; a window that wants the caption look turns `title_bar(false)`
//! and draws this row as its first content.
//!
//! Provenance: our own; the caption-button hover convention (neutral fill,
//! red close) is the common desktop one. No vendor material consulted.

use egui::{Align, Id, Layout, Rect, Response, RichText, Sense, Stroke, Ui, WidgetInfo, Role, vec2};

use super::theme;

/// Whether the window `id` is collapsed (kept in egui memory, like the
/// built-in title bar's own collapse state).
#[must_use]
pub fn collapsed(ui: &Ui, id: Id) -> bool {
    ui.ctx().data(|d| d.get_temp::<bool>(id.with("collapsed"))).unwrap_or(false)
}

/// One caption button: the hover fill first, then the glyph on top.
fn caption(ui: &mut Ui, close: bool, label: &str, glyph: impl FnOnce(&Ui, Rect, Stroke)) -> Response {
    let h = ui.spacing().interact_size.y;
    let (rect, resp) = ui.allocate_exact_size(vec2(h * 1.3, h), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    let mut ink = ui.visuals().text_color();
    if resp.hovered() {
        // The desktop caption-close red and its white cross (#1120: tokens).
        let t = theme::current();
        let fill = if close { t.close_hover } else { t.field_hover };
        ui.painter().rect_filled(rect, 2.0, fill);
        if close {
            ink = t.close_ink;
        }
    }
    let side = h * 0.42;
    glyph(ui, Rect::from_center_size(rect.center(), vec2(side, side)), Stroke::new(1.3, ink));
    resp
}

/// The title row: arrow (toggles collapse), title, close (clears `open`).
/// Returns whether the window is collapsed after this frame's clicks.
pub fn title_row(ui: &mut Ui, id: Id, title: &str, open: &mut bool) -> bool {
    let mut folded = collapsed(ui, id);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let arrow = caption(ui, false, if folded { "Expand window" } else { "Collapse window" }, |ui, r, s| {
            let pts = if folded {
                vec![r.left_top(), r.right_center(), r.left_bottom()]
            } else {
                vec![r.left_top(), r.right_top(), r.center_bottom()]
            };
            ui.painter().add(egui::Shape::convex_polygon(pts, s.color, Stroke::NONE));
        });
        if arrow.clicked() {
            folded = !folded;
            ui.ctx().data_mut(|d| d.insert_temp(id.with("collapsed"), folded));
        }
        ui.label(RichText::new(title).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = caption(ui, true, "Close window", |ui, r, s| {
                ui.painter().line_segment([r.left_top(), r.right_bottom()], s);
                ui.painter().line_segment([r.right_top(), r.left_bottom()], s);
            });
            if close.clicked() {
                *open = false;
            }
        });
    });
    folded
}

/// The one frame of every floating window and dialog (#4797): the theme's
/// window fill, hairline stroke, corner radius and window shadow, as set in
/// the visuals. A window that needs other margins changes only those.
pub fn frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::window(&ctx.global_style())
}

/// The one way to start a floating window (#4797): `egui::Window` with the
/// shared [`frame`]. Every window in the UI is built here, so a change to
/// the frame, shadow or title look is made in one place. The caller adds
/// id, size, `open` and its title-bar choice (egui's own bar, or
/// [`title_row`]).
pub fn window<'a>(ctx: &egui::Context, title: impl Into<egui::WidgetText>) -> egui::Window<'a> {
    egui::Window::new(title).frame(frame(ctx))
}

/// The one way to start a resizable kit window (#7413): the SolidCraft
/// kit has no resizable window (#6159, kit gap 2), so this hosts the kit's
/// card frame in the kit's own window host, resizable from `min` up to the
/// screen less a margin. It opens at `default`, from the top of the screen
/// down to no lower than the top of `clear` less a margin (the Issues card
/// or its pill), so the surface the window's refusal word points to stays
/// in sight. Returns the window and its frame, which the caller's body
/// finishes (`Container::finish_content`).
pub fn kit_resizable<'a>(
    ctx: &egui::Context,
    id: Id,
    title: &str,
    (default, min): (egui::Vec2, egui::Vec2),
    clear: Option<Rect>,
) -> (solidcraft_ui_kit::container::FeatureWindow<'a>, egui::Frame) {
    use solidcraft_ui_kit::{Container, Surface, frame::Side};
    let t = solidcraft_theme::Tokens::get();
    let screen = ctx.content_rect();
    let margin = t.space_24;
    let most = (screen.size() - vec2(2.0 * margin, 2.0 * margin)).max(min);
    let top = screen.top() + margin;
    let bottom = clear.filter(|c| c.is_positive()).map_or(screen.bottom(), |c| c.top().min(screen.bottom())) - margin;
    let size = vec2(default.x.min(most.x), default.y.min(bottom - top)).max(min);
    let frame = Container::new(ctx, Surface::Window).frame(ctx, t.dialog_body, Side::Right).inner_margin(0.0);
    let window = Container::new(ctx, Surface::Window)
        .window(title)
        .id(id)
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .min_size(min)
        .max_size(most)
        .default_size(size)
        .scroll(false)
        .frame(frame)
        .fade_in(false)
        .fade_out(false)
        .pivot(egui::Align2::LEFT_TOP)
        .default_pos(egui::pos2((screen.center().x - size.x / 2.0).max(screen.left()), top));
    (solidcraft_ui_kit::container::FeatureWindow::new(window, id, frame), frame)
}

/// The one way to start a modal prompt (#4815): `egui::Modal` with the
/// shared [`frame`], so a prompt has the same fill, hairline, radius and
/// shadow as a window. The backdrop, focus trap and Escape handling stay
/// egui's own.
pub fn modal(ctx: &egui::Context, id: Id) -> egui::Modal {
    egui::Modal::new(id).frame(frame(ctx))
}
