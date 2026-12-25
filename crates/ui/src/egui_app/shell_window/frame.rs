//! The native shell's frame (#31 split it out of shell.rs): one draw per
//! redraw request and the winit `ApplicationHandler` that schedules them.
//! Native only, like its parent `shell_window`.
//! Provenance: our own code, moved unchanged from shell.rs (M-a, from our
//! own spike), specced from the winit/egui-winit/egui-wgpu docs.

use egui_wgpu::wgpu;
use egui_wgpu::{Renderer, ScreenDescriptor};

use super::super::shell::*;
use super::super::{icons, report, ui_scale, view_pass, world};
use super::{eye_boot, viewport_output, Shell};


impl Shell {
    /// The eye that `eye_boot` built, once: taken into the shell, or refused by name.
    fn take_eye(&mut self) {
        match eye_boot::take(&mut self.eye_rx) {
            Some(Ok(eye)) => self.stock_eye = Some(eye),
            Some(Err(err)) => diag_warn!("stock eye: {err} - the deviate sheet stands in"),
            None => {}
        }
    }


    fn draw(&mut self) {
        if self.failed || self.occluded {
            return;
        }
        let now = std::time::Instant::now;
        let followup_redraw = std::mem::take(&mut self.followup_redraw);
        self.frame_watch.begin(now());
        // #2262: the frame-rate rule logs on a level change only.
        if let Some(line) = self.state.frame_rate.frame(now()) {
            diag_warn!("{line}");
        }
        // Commands the panels queued last frame land before the scene is
        // collected, so this frame draws what the user's click did.
        self.take_eye();
        self.state.drain_frame_actions();
        let title = self.state.window_title();
        if title != self.window_title {
            if let Some(window) = &self.window {
                window.set_title(&title);
            }
            self.window_title = title;
        }
        // #866: a modal file dialog's open time is the user's, not ours.
        self.frame_watch.excuse(crate::file_dialog::take_waited(), now());
        self.frame_watch.mark("commands", now());
        let scene = world::collect(&self.state);

        let Self {
            window,
            device,
            queue,
            surface,
            config,
            renderer,
            winit_state,
            egui_ctx,
            dock_state,
            view,
            stock_eye,
            view_tex,
            icons,
            viewport_points,
            left_press,
            scene_gate,
            exit_requested,
            frame_watch,
            next_repaint,
            capture,
            state,
            ..
        } = self;
        frame_watch.mark("scene", now());
        let (
            Some(window),
            Some(device),
            Some(queue),
            Some(surface),
            Some(conf),
            Some(renderer),
            Some(winit_state),
            Some(view),
            Some(tex_id),
        ) = (
            window.as_ref(),
            device.as_ref(),
            queue.as_ref(),
            surface.as_ref(),
            config.as_ref(),
            renderer.as_mut(),
            winit_state.as_mut(),
            view.as_mut(),
            view_tex.as_ref().copied(),
        ) else {
            return;
        };

        view_pass::sync_scene(view, device, queue, &scene, scene_gate);

        // #4563: the user's UI scale reaches egui before this frame starts.
        ui_scale::apply(egui_ctx, state.ui_scale);
        let scale = view_pass::shell_scale(window.scale_factor(), state.ui_scale.factor());
        {
            let info = winit_state
                .egui_input_mut()
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default();
            egui_winit::update_viewport_info(info, egui_ctx, window, false);
        }
        let raw_input = winit_state.take_egui_input(window);
        // #1696: deliver the finished pictures before drawing the report.
        capture.drain(state);

        // Size the 3D target from last frame's layout, like the imgui shell:
        // the ground under the cards when the view lies in it (#5354).
        let points = super::super::view_lens::target_points(state.viewport_rect, state.ground_rect, *viewport_points);
        let want = view_pass::target_extent(points, scale);
        if view_pass::fit_target(view, device, want) {
            // Rebind the SAME egui texture id to the recreated view.
            renderer.update_egui_texture_from_wgpu_texture(
                device,
                view.color_view(),
                wgpu::FilterMode::Linear,
                tex_id,
            );
        }
        // #5354 review: the frame's ONE lens decision, for the target as sized.
        super::super::view_lens::settle(state, view.extent());

        // Icons decode once, on the first frame that reaches this point -
        // the GPU-backed one. The deltas they queue ride the drain below
        // like the font atlas does.
        if icons.is_none() {
            *icons = Some(icons::IconSet::load(egui_ctx));
        }

        // UI logic first: the dock reports the viewport tab's size, the GPU
        // passes follow (the imgui shell's ordering law - panels drive
        // extent).
        let size_before_layout = *viewport_points;
        let mut full_output = egui_ctx.run_ui(raw_input, |ui| {
            shell_layout(
                ui,
                state,
                dock_state,
                tex_id,
                icons.as_ref(),
                viewport_points,
                left_press,
            );
        });
        let post_landed = state.finish_post_frame();
        let win_px = window.inner_size();
        *viewport_points =
            view_pass::viewport_after_layout(size_before_layout, *viewport_points, (win_px.width, win_px.height));
        let egui_delay = full_output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(std::time::Duration::MAX, |v| v.repaint_delay);
        let delay = view_pass::state_redraw_delay(state, egui_delay, followup_redraw || post_landed);
        *next_repaint = delay.and_then(|d| now().checked_add(d));
        // #1696: the Report door asked egui for a window picture. Record
        // its callback; this same frame's egui pass is the subject, so the
        // dialog the user just pressed is in the picture too - the whole
        // window, the picture a triage needs.
        let report_callbacks = report::take_screenshot_callbacks(egui_ctx);
        if viewport_output::process(
            egui_ctx,
            winit_state,
            window,
            &mut full_output,
            capture,
            &report_callbacks,
            now(),
        ) {
            *next_repaint = Some(now());
        }
        drain_textures(renderer, device, queue, &mut full_output);
        winit_state.handle_platform_output(window, full_output.platform_output);

        let clipped: Vec<_> = egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point)
            .into_iter()
            .filter(renderable_paint_job)
            .collect();
        // Panels open file dialogs while they draw, so collect that wait here too.
        frame_watch.excuse(crate::file_dialog::take_waited(), now());
        frame_watch.mark("ui", now());

        let st = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(st)
            | wgpu::CurrentSurfaceTexture::Suboptimal(st) => st,
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Validation => {
                *next_repaint = now().checked_add(std::time::Duration::from_millis(16));
                return;
            }
            wgpu::CurrentSurfaceTexture::Occluded => {
                // Some platforms report this through wgpu without sending
                // WindowEvent::Occluded. Wait for the next window event.
                *next_repaint = None;
                return;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(device, conf);
                *next_repaint = now().checked_add(std::time::Duration::from_millis(16));
                return;
            }
        };
        frame_watch.mark("acquire", now());
        let target = st.texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Pass 1: the 3D offscreen target (shared with the browser shell).
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("egui-shell-frame"),
        });
        view_pass::encode(state, view, stock_eye, device, queue, &mut encoder, scale);

        // Pass 2: egui over the surface.
        let sd = ScreenDescriptor {
            size_in_pixels: [conf.width, conf.height],
            pixels_per_point: full_output.pixels_per_point,
        };
        let mut buffer_encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("egui-shell-buffers"),
        });
        let extra = renderer.update_buffers(device, queue, &mut buffer_encoder, &clipped, &sd);
        // SAFETY of forget_lifetime: everything the pass encodes against
        // (target view, egui textures, buffer binds) outlives this block -
        // the pass is finished when the encoder closes the scope.
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        renderer.render(&mut pass, &clipped, &sd);
        drop(pass);
        // #1696: a wanted picture renders this same frame a second time
        // into a private texture - egui re-draws the identical clipped
        // primitives (the renderer keeps no per-frame state), the 3D view
        // is an image widget reading its already-uploaded texture - then
        // the copy to the read-back buffer rides this encoder. The surface
        // keeps its own config; only the private texture carries COPY_SRC.
        let shot = if capture.due(state, now()) {
            capture.begin(device, [conf.width, conf.height], conf.format)
        } else {
            None
        };
        if let Some(shot) = &shot {
            let mut cpass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("report-capture-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: shot.view(),
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            renderer.render(&mut cpass, &clipped, &sd);
            drop(cpass);
            shot.encode_copy(&mut encoder);
        }
        frame_watch.mark("encode", now());
        let mut submits = extra;
        submits.push(buffer_encoder.finish());
        submits.push(encoder.finish());
        queue.submit(submits);
        if let Some(shot) = shot {
            shot.finish();
        }
        capture.pump(device);
        if capture.busy() {
            // A completion must reach a frame without waiting for input:
            // keep redrawing while the read-back is outstanding (the
            // capture's timeout bounds how long this can spin).
            window.request_redraw();
        }
        queue.present(st);
        crate::reopen::note_presented_frame(state);
        frame_watch.mark("submit+present", now());
        if let Some(line) = frame_watch.end(now()) {
            diag_warn!("{line}");
        }

        if state.request_quit {
            *exit_requested = true;
        }
    }
}

fn drain_textures(
    renderer: &mut Renderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    out: &mut egui::FullOutput,
) {
    for (id, deltas) in out.textures_delta.set.drain() {
        for delta in deltas {
            renderer.update_texture(device, queue, id, &delta);
        }
    }
    for id in out.textures_delta.free.drain() {
        renderer.free_texture(&id);
    }
}

mod events;
