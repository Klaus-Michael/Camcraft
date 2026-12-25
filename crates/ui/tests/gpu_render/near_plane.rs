//! #8696: the near plane rides the camera distance (a thousandth of it, #8751) and never cuts what
//! is in front of the eye. Three views where a near plane that is too far would show a hole: a
//! zoom to a detail (the eye 0.5 mm over a face), a long part seen from its end, and the same part
//! seen from far away. Each reads the middle pixel: the part, not the ground.
//! Same device, lock and skip policy as the rest of `gpu_render`.
//! Provenance: our own tests over our own camera.

use super::super::{FORMAT, GPU_TEST_LOCK, SIDE, soup_of, shared_device};
use camcraft_app::stock::StockShape;
use camcraft_ui::state::DisplayMode;
use camcraft_ui::viewport::{Camera, GpuPart, View3D};

/// A box of `size` mm as a model part: centred on x and y, from z = 0 up, moved by `at`.
fn bar(size: [f64; 3], at: [f32; 3]) -> GpuPart {
    let mut verts = soup_of(&StockShape::Box { dx: size[0], dy: size[1], dz: size[2] });
    for v in &mut verts {
        for k in 0..3 {
            v[k] += at[k];
        }
    }
    GpuPart { source: None, verts, selected: false, stock: false, fill: false, classes: Vec::new() }
}

/// The middle pixel of one frame of `parts`; `None` without an adapter.
fn middle(parts: &[GpuPart], cam: &Camera) -> Option<[u8; 4]> {
    let _guard = GPU_TEST_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (device, queue) = shared_device()?;
    let mut view = View3D::new(&device, FORMAT, SIDE, SIDE);
    view.set_document(&device, &queue, parts);
    let mut enc = device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("near-plane") });
    view.render(&queue, &mut enc, &cam.mvp(1.0), cam.eye_f32(), DisplayMode::Shaded);
    queue.submit([enc.finish()]);
    let (rgba, ..) = view.snapshot_rgba(&device, &queue)?;
    let at = ((SIDE / 2) * SIDE + SIDE / 2) as usize * 4;
    rgba[at..at + 4].try_into().ok()
}

fn differs(a: [u8; 4], b: [u8; 4]) -> bool {
    (0..3).any(|k| (i32::from(a[k]) - i32::from(b[k])).abs() > 12)
}

/// The middle of the box of `part` in x and y, at its top (`top`) or half way up.
fn centre(part: &GpuPart, top: bool) -> [f64; 3] {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in &part.verts {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    let m = |k: usize| f64::from(lo[k] + hi[k]) / 2.0;
    [m(0), m(1), if top { f64::from(hi[2]) } else { m(2) }]
}

#[test]
fn a_zoom_to_a_detail_a_long_part_end_on_and_a_far_view_cut_nothing_off() {
    let top = [bar([40.0, 40.0, 40.0], [0.0; 3])];
    let detail = Camera { target: centre(&top[0], true), yaw: 0.9, pitch: 0.6, dist: 0.5, ..Camera::default() };
    // A long bar; the eye is 3000 mm out from the middle of its end face (+x).
    let long = [bar([6000.0, 400.0, 400.0], [-3000.0, 0.0, 0.0])];
    let mut at = centre(&long[0], false);
    at[0] = f64::from(long[0].verts.iter().map(|v| v[0]).fold(f32::MIN, f32::max));
    let end_on = Camera { target: at, yaw: 0.0, pitch: 0.0, dist: 3000.0, ..Camera::default() };
    // A far view of a small part: 5 m away, the near plane is 5 mm out.
    let small = [bar([200.0, 200.0, 200.0], [0.0, 0.0, -100.0])];
    let far = Camera { target: centre(&small[0], false), yaw: 0.9, pitch: 0.5, dist: 5000.0, ..Camera::default() };
    for (what, parts, cam) in [("a detail at 0.5 mm", &top[..], &detail), ("a long part end on", &long[..], &end_on), ("a part 5 m away", &small[..], &far)] {
        // The ground is the middle of the same frame without the part: a part that fills the
        // frame is also its corner.
        let (Some(middle), Some(ground)) = (middle(parts, cam), middle(&[], cam)) else {
            eprintln!("gpu test skipped: no usable adapter");
            return;
        };
        assert!(differs(middle, ground), "{what}: the middle is the ground, the part is cut off: {middle:?} on {ground:?}");
    }
}

