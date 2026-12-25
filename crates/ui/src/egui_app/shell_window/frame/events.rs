//! Native window events and redraw scheduling.
//! Provenance: our own winit event handling, moved from frame.rs.

use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::WindowId;

use super::super::{resize_frame_deadline, Shell};

impl winit::application::ApplicationHandler for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_none() && !self.failed {
            self.init_gpu(el);
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }

    /// #183: the MCP listener's wake-up - draw a frame, which answers it.
    fn user_event(&mut self, _el: &ActiveEventLoop, _event: ()) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let WindowEvent::Occluded(occluded) = &event {
            self.occluded = *occluded;
        }
        // Feed egui first (pointer/keyboard/text/scale), like the imgui
        // shell's platform.prepare_frame; the EventResponse (child-viewport
        // control flow) is inert for our single root viewport.
        let repaint = match (self.winit_state.as_mut(), self.window.as_ref()) {
            (Some(winit_state), Some(window)) => winit_state.on_window_event(window, &event).repaint,
            _ => false,
        };
        if repaint && !self.occluded
            && !matches!(event, WindowEvent::RedrawRequested | WindowEvent::Resized(_))
            && let Some(window) = &self.window
        {
            self.followup_redraw = true;
            window.request_redraw();
        }
        match &event {
            // #107: the window X is a Quit like Ctrl+Q, so unsaved changes
            // ask first. A shell whose GPU failed draws (and drains)
            // nothing, so it closes at once.
            WindowEvent::CloseRequested if self.failed => el.exit(),
            WindowEvent::CloseRequested => {
                crate::actions::quit(&mut self.state);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Resized(size) => {
                self.pending_resize = Some(*size);
            }
            WindowEvent::Occluded(false) | WindowEvent::Focused(true) => {
                if let Some(window) = &self.window && !self.occluded {
                    self.followup_redraw = true;
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                let resized = if let Some(size) = self.pending_resize {
                    let deadline = resize_frame_deadline(self.last_resize_frame);
                    if std::time::Instant::now() < deadline {
                        return;
                    }
                    self.pending_resize = None;
                    self.on_resize(size);
                    self.followup_redraw = true;
                    true
                } else {
                    false
                };
                self.draw();
                if resized {
                    let done = std::time::Instant::now();
                    self.last_resize_frame = Some(done);
                    // The layout's View3D size lands on a follow-up frame.
                    // Keep that frame from immediately blocking the next
                    // batch of pointer and resize events.
                    if let (Some(next), Some(earliest)) = (
                        self.next_repaint.as_mut(),
                        done.checked_add(std::time::Duration::from_millis(16)),
                    ) {
                        *next = (*next).max(earliest);
                    }
                }
                if self.exit_requested || self.state.request_quit {
                    // A lost or occluded surface returns from draw before it
                    // can record, and this exit still runs.
                    if self.state.request_quit {
                        crate::reopen::record_clean_quit_for_state(&self.state);
                    }
                    el.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // #144: an OS quit (macOS Cmd+Q / app-menu Quit) is a Quit like
        // the window X; the window comes forward so the prompt is seen.
        if super::super::super::os_quit::route_pending(&mut self.state) {
            if self.failed {
                el.exit();
                return;
            }
            if let Some(window) = &self.window {
                window.set_minimized(false);
                window.focus_window();
                window.request_redraw();
            }
        }
        let now = std::time::Instant::now();
        let post = self.poll_post_timer(now);
        if self.exit_requested || self.state.request_quit {
            el.exit();
            return;
        }
        let post_wait = post.map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
        if self.occluded {
            // #7432: no frame polls the workers while hidden; a busy one
            // is polled here on a timer, and the timer ends with the work.
            // The post timer (#7054) shares the wake: the earlier one wins.
            let hidden = crate::hidden_poll::wake(&mut self.state, now);
            let flow = match (hidden, post) {
                (Some(a), Some(b)) => ControlFlow::WaitUntil(a.min(b)),
                (Some(at), None) | (None, Some(at)) => ControlFlow::WaitUntil(at),
                (None, None) => ControlFlow::Wait,
            };
            el.set_control_flow(flow);
            return;
        }
        let resize_due = self.pending_resize.map(|_| resize_frame_deadline(self.last_resize_frame));
        // A pending resize carries the repaint too. Its frame deadline
        // supersedes older egui timers, including an immediate follow-up.
        let next = resize_due.or(self.next_repaint);
        match (next, self.window.as_ref()) {
            (Some(deadline), Some(window)) if deadline <= now => {
                self.next_repaint = None;
                window.request_redraw();
                el.set_control_flow(post_wait);
            }
            (Some(deadline), Some(_)) => el.set_control_flow(ControlFlow::WaitUntil(post.map_or(deadline, |at| at.min(deadline)))),
            _ => el.set_control_flow(post_wait),
        }
    }
}
