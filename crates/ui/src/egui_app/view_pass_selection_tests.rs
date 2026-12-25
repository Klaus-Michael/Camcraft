//! #8694: the 3D pass wears the live palette. A theme whose `sel_face` is another colour shows
//! at once in the pixel of a selected part, through the real `sync_scene` and `encode`; the
//! built-in table (`palette_of`) would still draw SolidCraft's blue.
//! Provenance: our own test over our own frame pass.
//!
//! Gate map: covers ui::egui_app::view_pass.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};

use super::{encode, sync_scene};
use crate::egui_app::{scene_gate::SceneGate, world};
use crate::state::{CommandKind, State};
use crate::viewport::{Camera, View3D};

const SIDE: u32 = 128;

/// The middle pixel of the frame of a selected cube, with the live theme as it is.
fn selected_middle() -> Option<[u8; 4]> {
    let gpu = crate::headless_gpu::test_gpu("view_pass_selection").unwrap_or_else(|e| panic!("{e}"))?;
    let mut st = State::new();
    st.history.execute(&st.world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(40.0, 40.0, 40.0))));
    st.pending.push_back(CommandKind::Select(Some("part".into())));
    st.drain_actions();
    st.cam = Camera { target: [20.0, 20.0, 40.0], yaw: 0.0, pitch: 1.5, dist: 120.0, ..Camera::default() };
    let mut view = View3D::new(&gpu.device, super::VIEW3D_FORMAT, SIDE, SIDE);
    let scene = world::collect(&st);
    sync_scene(&mut view, &gpu.device, &gpu.queue, &scene, &mut SceneGate::default());
    let mut enc = gpu.device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("view-pass-selection") });
    encode(&mut st, &mut view, &mut None, &gpu.device, &gpu.queue, &mut enc, 1.0);
    gpu.queue.submit([enc.finish()]);
    let (rgba, ..) = view.snapshot_rgba(&gpu.device, &gpu.queue)?;
    let (w, h) = view.extent();
    let at = ((h / 2) * w + w / 2) as usize * 4;
    rgba[at..at + 4].try_into().ok()
}

#[test]
fn the_frame_pass_draws_a_selected_part_in_the_live_theme_selection_ink() {
    let Some(builtin) = selected_middle() else { return };
    assert!(builtin[2] > builtin[0], "the built-in selection is a blue: {builtin:?}");
    let mut tokens = solidcraft_theme::Tokens::dark();
    tokens.sel_face = egui::Color32::from_rgb(220, 30, 120);
    solidcraft_theme::set_custom(Some(solidcraft_theme::Custom { dark: true, tokens }));
    let themed = selected_middle();
    solidcraft_theme::set_custom(None);
    let themed = themed.expect("an adapter, as a moment ago");
    assert!(themed[0] > themed[2] && themed[0] > 3 * themed[1], "the live theme's selection ink is drawn, not the built-in one: {themed:?}");
}
