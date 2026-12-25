//! Caption hit geometry published to the native Windows frame.
//! Provenance: adapted with recorded permission from SolidCraft's
//! `window_chrome.rs` at f6c96216790db2919f160f531981975550bf5c6c.

use egui::{Context, Id, LayerId, PointerButton, Rect, Sense, Ui, ViewportCommand};

use super::{Caption, caption_id};

fn native_window(ctx: &Context) -> Option<u64> {
    ctx.input(|input| input.viewport().native_window)
}

#[must_use]
pub fn systems_window(ctx: &Context) -> Option<u64> {
    native_window(ctx).filter(|window| super::caption::is_hooked(*window))
}

#[must_use]
pub fn maximized(ctx: &Context) -> bool {
    ctx.input(|input| input.viewport().maximized.unwrap_or(false))
}

fn bar_key(ctx: &Context) -> Id {
    Id::unique("camcraft-titlebar-bar-this-pass").with(ctx.viewport_id())
}

fn bar_this_pass(ctx: &Context) -> Option<Rect> {
    let (key, pass) = (bar_key(ctx), ctx.cumulative_pass_nr());
    ctx.data(|data| data.get_temp::<(Rect, u64)>(key))
        .filter(|(_, at)| *at == pass)
        .map(|(rect, _)| rect)
}

/// Register the native caption and provide the same drag behavior when the
/// current host does not answer the window hit test.
pub fn drag_area(ui: &Ui, rect: Rect) {
    let ctx = ui.ctx();
    let (key, pass) = (bar_key(ctx), ctx.cumulative_pass_nr());
    ctx.data_mut(|data| data.insert_temp(key, (rect, pass)));
    let response = ui.interact(
        rect,
        Id::unique("camcraft-titlebar-drag"),
        Sense::click_and_drag(),
    );
    if systems_window(ctx).is_some() {
        return;
    }
    if ctx.input(|input| input.pointer.any_pressed()) {
        let bare = ctx
            .viewport(|viewport| viewport.hits.click.is_some_and(|hit| hit.id == response.id));
        ctx.data_mut(|data| data.insert_temp(response.id, bare));
    }
    if response.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(ctx)));
    } else if response.drag_started_by(PointerButton::Primary)
        && ctx.data(|data| data.get_temp(response.id)).unwrap_or(false)
    {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

pub(super) fn publish_caption(ctx: &Context) {
    let Some(window) = native_window(ctx) else {
        return;
    };
    let layout = bar_this_pass(ctx).and_then(|bar| caption_layout(ctx, bar));
    super::caption::publish(
        window,
        ctx,
        ctx.viewport_id(),
        ctx.pixels_per_point(),
        layout,
    );
}

fn caption_layout(ctx: &Context, bar: Rect) -> Option<super::caption::CaptionLayout> {
    let drag_id = Id::unique("camcraft-titlebar-drag");
    let maximize_id = caption_id(Caption::Maximize);
    let areas: Vec<LayerId> = ctx.memory(|memory| memory.layer_ids().collect());
    let depth = |layer: LayerId| (layer.order, areas.iter().position(|item| *item == layer));
    let mut interactive = Vec::new();
    let mut maximize = None;
    let laid_out = ctx.viewport(|viewport| {
        let Some((drag_layer, drag_index)) = viewport.this_pass.widgets.order(drag_id) else {
            return false;
        };
        let drag_depth = depth(drag_layer);
        for (layer, widgets) in viewport.this_pass.widgets.layers() {
            let first = if *layer == drag_layer {
                drag_index + 1
            } else if layer.order.allow_interaction() && depth(*layer) > drag_depth {
                0
            } else {
                continue;
            };
            for widget in widgets.iter().skip(first) {
                if !widget.visible || !(widget.sense.senses_click() || widget.sense.senses_drag()) {
                    continue;
                }
                let rect = widget.interact_rect.intersect(bar);
                if !rect.is_positive() {
                    continue;
                }
                if widget.id == maximize_id {
                    maximize = Some(rect);
                } else {
                    interactive.push(rect);
                }
            }
        }
        true
    });
    if !laid_out {
        return None;
    }
    let pixels_per_point = ctx.pixels_per_point();
    let pixels = |rect: Rect| super::caption::PxRect::from_points(rect, pixels_per_point);
    let maximize = match maximize {
        Some(rect) => Some(pixels(rect)?),
        None => None,
    };
    Some(super::caption::CaptionLayout {
        bar: pixels(bar)?,
        interactive: interactive.into_iter().map(pixels).collect::<Option<Vec<_>>>()?,
        maximize,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{RawInput, ViewportId, pos2, vec2};

    #[test]
    fn a_drawn_bar_publishes_controls_but_not_bare_space_as_client() {
        const WINDOW: u64 = 0xCA70_0002;
        let context = Context::default();
        super::super::install(&context);
        super::super::caption::hooked(WINDOW);
        let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, super::super::HEIGHT));
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 700.0))),
            ..Default::default()
        };
        let viewport = input.viewports.get_mut(&ViewportId::ROOT).expect("root viewport");
        viewport.native_window = Some(WINDOW);
        let mut output = context.run_ui(input, |ui| {
            drag_area(ui, bar);
            for (index, caption) in super::super::CAPTIONS.into_iter().enumerate() {
                let rect = Rect::from_min_size(
                    pos2(
                        bar.right() - super::super::WIDTH
                            + index as f32 * super::super::BUTTON_WIDTH,
                        bar.top(),
                    ),
                    vec2(super::super::BUTTON_WIDTH, bar.height()),
                );
                ui.interact(rect, caption_id(caption), Sense::click());
            }
        });
        output.textures_delta.clear();
        let hit = |point: egui::Pos2| {
            super::super::caption::hit(WINDOW, point.x as i32, point.y as i32)
        };
        assert_eq!(hit(pos2(500.0, 17.0)), super::super::caption::CaptionHit::Drag);
        assert_eq!(
            hit(pos2(1200.0 - 2.5 * super::super::BUTTON_WIDTH, 17.0)),
            super::super::caption::CaptionHit::Client
        );
        assert_eq!(
            hit(pos2(1200.0 - 1.5 * super::super::BUTTON_WIDTH, 17.0)),
            super::super::caption::CaptionHit::MaximizeButton
        );
        assert!(super::super::caption::title_bar(WINDOW).is_some());
        super::super::caption::closed(WINDOW);
    }
}
