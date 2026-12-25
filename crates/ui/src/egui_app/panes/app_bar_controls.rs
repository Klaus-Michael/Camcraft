//! Native-style caption controls for the custom CamCraft title bar.
//! Provenance: original CamCraft glyphs and hit handling over the recorded
//! SolidCraft `window_chrome` contract; no Autodesk material.

use camcraft_ui_kit::window_chrome::{
    self, BUTTON_WIDTH, CAPTIONS, Caption, WindowAction, caption,
};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::egui_app::theme::{self, Tokens};
use crate::state::State;

fn label(caption: Caption, maximized: bool) -> &'static str {
    match caption {
        Caption::Minimize => "Minimize",
        Caption::Maximize if maximized => "Restore",
        Caption::Maximize => "Maximize",
        Caption::Close => "Close window",
    }
}

fn paint_glyph(ui: &Ui, caption: Caption, maximized: bool, at: Pos2, ink: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.0, ink);
    match caption {
        Caption::Minimize => {
            painter.line_segment([Pos2::new(at.x - 5.0, at.y + 4.0), Pos2::new(at.x + 5.0, at.y + 4.0)], stroke);
        }
        Caption::Maximize if maximized => {
            let lower = Rect::from_center_size(at + Vec2::new(-1.5, 1.5), Vec2::splat(9.0));
            let upper = Rect::from_center_size(at + Vec2::new(1.5, -1.5), Vec2::splat(9.0));
            painter.rect_stroke(upper, 0.0, stroke, egui::StrokeKind::Inside);
            painter.rect_stroke(lower, 0.0, stroke, egui::StrokeKind::Inside);
        }
        Caption::Maximize => {
            painter.rect_stroke(
                Rect::from_center_size(at, Vec2::splat(10.0)),
                0.0,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Caption::Close => {
            let half = Vec2::splat(4.5);
            painter.line_segment([at - half, at + half], stroke);
            painter.line_segment(
                [at + Vec2::new(-half.x, half.y), at + Vec2::new(half.x, -half.y)],
                stroke,
            );
        }
    }
}

/// Draw the three caption controls and return the action the app should run.
pub(super) fn caption_buttons(
    ui: &mut Ui,
    bar: Rect,
    pal: &Tokens,
) -> Option<WindowAction> {
    let skin = theme::app_bar(pal);
    let maximized = window_chrome::maximized(ui.ctx());
    let system = window_chrome::systems_window(ui.ctx());
    let mut clicked = None;
    for (index, caption) in CAPTIONS.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            Pos2::new(
                bar.right() - camcraft_ui_kit::window_chrome::WIDTH
                    + index as f32 * BUTTON_WIDTH,
                bar.top(),
            ),
            Vec2::new(BUTTON_WIDTH, bar.height()),
        );
        let response = ui.interact(rect, window_chrome::caption_id(caption), Sense::click());
        let system_maximize = system.filter(|_| caption == Caption::Maximize);
        let held = system_maximize.is_some_and(caption::maximize_pressed);
        let fill = if response.is_pointer_button_down_on() || held {
            skin.open
        } else if response.hovered() || response.has_focus() {
            skin.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 0.0, fill);
        let name = label(caption, maximized);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        paint_glyph(ui, caption, maximized, rect.center(), skin.text);
        let response = if system_maximize.is_some() {
            response
        } else {
            response.on_hover_text(name)
        };
        let system_click = system.is_some()
            && caption == Caption::Maximize
            && response.clicked_by(egui::PointerButton::Primary);
        if response.clicked() && !system_click {
            clicked = Some(match caption {
                Caption::Minimize => WindowAction::Minimize,
                Caption::Maximize => WindowAction::Toggle,
                Caption::Close => WindowAction::Close,
            });
        }
    }
    clicked
}

pub(super) fn run_action(state: &mut State, ctx: &egui::Context, action: WindowAction) {
    match action {
        WindowAction::Minimize => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
        WindowAction::Maximize => {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
        WindowAction::Restore => {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        }
        WindowAction::Toggle => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(
            !window_chrome::maximized(ctx),
        )),
        WindowAction::Close => crate::actions::quit(state),
    }
}
