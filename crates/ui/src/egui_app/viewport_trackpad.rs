//! Precision-touchpad viewport navigation. On Windows, winit reports
//! two-finger motion as point wheel deltas and pinch as egui zoom deltas.
//! Provenance: CamCraft's own camera pan/dolly laws over egui input.

use egui::{InputState, Pos2, Rect, Vec2};

use crate::state::State;

pub(crate) fn update(
    state: &mut State,
    input: &InputState,
    pointer: Option<Pos2>,
    viewport: Rect,
    enabled: bool,
) -> bool {
    let point_scroll = input.raw.events.iter().any(|event| {
        matches!(
            event,
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                phase: egui::TouchPhase::Start | egui::TouchPhase::Move,
                ..
            } | egui::Event::Zoom(_)
        )
    });
    let line_scroll = input.raw.events.iter().any(|event| {
        matches!(
            event,
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page,
                phase: egui::TouchPhase::Start | egui::TouchPhase::Move,
                ..
            }
        )
    });
    if line_scroll || !enabled {
        state.trackpad_navigation = false;
    }
    if !enabled {
        return false;
    }
    if point_scroll {
        state.trackpad_navigation = true;
    }

    let mut consumed_scroll = false;
    let scroll = input.smooth_scroll_delta;
    let zoom = input.zoom_delta();
    let has_zoom = zoom.is_finite() && zoom > 1e-3 && (zoom - 1.0).abs() > 1e-4;
    if !point_scroll && !input.is_scrolling() && !has_zoom {
        state.trackpad_navigation = false;
    }
    let active = state.trackpad_navigation;
    if active
        && !has_zoom
        && scroll != Vec2::ZERO
        && scroll.x.is_finite()
        && scroll.y.is_finite()
    {
        state.cam.pan(scroll.x, scroll.y);
        consumed_scroll = true;
    }
    if has_zoom && let Some(pointer) = pointer {
        let width = viewport.width();
        let height = viewport.height();
        if width > 1.0 && height > 1.0 {
            let ndc = [
                (pointer.x - viewport.left()) / width * 2.0 - 1.0,
                1.0 - (pointer.y - viewport.top()) / height * 2.0,
            ];
            let steps = 10.0 * (1.0 - 1.0 / zoom);
            super::nav_input::wheel::zoom_at(state, ndc, f64::from(width / height), steps, false);
            consumed_scroll = true;
        }
    }

    consumed_scroll
}
