//! Wake a native post when the window stops getting redraws.
//! Provenance: CamCraft’s native event loop and post-job review.

use std::time::{Duration, Instant};

use egui::{Context, Event, Key, PointerButton};

use super::Shell;
use crate::egui_app::view_notices::post_card::CANCEL_SCOPE;
use crate::state::State;

pub(super) struct Wake {
    at: Instant,
    frame: u64,
}

const POLL: Duration = Duration::from_millis(75);

impl Shell {
    pub(super) fn poll_post_timer(&mut self, now: Instant) -> Option<Instant> {
        if !self.state.needs_post_timer() {
            self.post_wakeup = None;
            return None;
        }
        let wake = self.post_wakeup.get_or_insert_with(|| Wake {
            at: now + POLL,
            frame: self.egui_ctx.cumulative_frame_nr(),
        });
        if now < wake.at {
            return Some(wake.at);
        }
        let frame = self.egui_ctx.cumulative_frame_nr();
        let missed_frame = frame == wake.frame || self.occluded;
        *wake = Wake { at: now + POLL, frame };
        if missed_frame {
            // The draw drains already queued commands before it sees new
            // input. Preserve that order and honor a Quit from this batch
            // before a checked post can land.
            let events = self.winit_state.as_mut().map(|winit| &mut winit.egui_input_mut().events);
            if advance_without_draw(&self.egui_ctx, &mut self.state, events) && !self.occluded
                && let Some(window) = &self.window
            {
                window.request_redraw();
            }
        }
        if !self.state.needs_post_timer() {
            self.post_wakeup = None;
        }
        self.post_wakeup.as_ref().map(|wake| wake.at)
    }
}

fn advance_without_draw(ctx: &Context, state: &mut State, events: Option<&mut Vec<Event>>) -> bool {
    let views = (!state.pending.is_empty()).then(|| state.tool_views());
    state.drain_window_commands();
    if let Some(views) = views {
        state.follow_renamed_tools(views);
    }
    if !state.request_quit && let Some(events) = events {
        apply_post_input(ctx, state, events);
        state.drain_window_commands();
    }
    state.finish_post_frame()
}

/// A redraw normally handles these in egui. If there is no redraw,
/// consume only the input that would retire a post before it can land.
/// The kit already publishes both buttons’ geometry during layout.
fn apply_post_input(ctx: &Context, state: &mut State, events: &mut Vec<Event>) {
    let focused = ctx.memory(|memory| memory.focused());
    let mut cancel_focused = focused.is_some_and(|id| {
        ctx.data(|data| data.get_temp(crate::egui_app::view_notices::post_card::focused_cancel_id())) == Some(id)
    });
    events.retain(|event| match event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. }
            if solidcraft_ui_registry::rects(&format!("dialog:button:{CANCEL_SCOPE}:"))
                .iter().any(|(_, rect)| rect.contains(*pos)) =>
        {
            state.cancel_post();
            false
        }
        Event::Key { key: Key::Space | Key::Enter, pressed: true, .. } if cancel_focused => {
            state.cancel_post();
            false
        }
        Event::Key { key: Key::Q, pressed: true, modifiers, .. }
            if modifiers.command && focused.is_none() =>
        {
            crate::actions::quit(state);
            false
        }
        Event::PointerButton { pressed: true, .. }
        | Event::Key { key: Key::Tab, pressed: true, .. }
        | Event::WindowFocused(false) => {
            cancel_focused = false;
            true
        }
        _ => true,
    });
}

#[cfg(test)]
impl State {
    pub(crate) fn advance_post_without_draw_test(&mut self, ctx: &Context, events: &mut Vec<Event>) {
        advance_without_draw(ctx, self, Some(events));
    }

    /// Drive the same native watchdog as the event loop, with no redraw.
    pub(crate) fn post_timer_test_shell(self, occluded: bool) -> impl FnMut(Instant, bool) -> (Option<Instant>, bool) {
        let mut shell = Shell::new(super::gpu::GpuPick::Auto, None);
        shell.state = self;
        shell.occluded = occluded;
        move |now, quit| {
            if quit {
                shell.state.discard_confirmed = true;
                crate::actions::quit(&mut shell.state);
            }
            let next = shell.poll_post_timer(now);
            (next, shell.state.post_jobs.busy())
        }
    }
}
