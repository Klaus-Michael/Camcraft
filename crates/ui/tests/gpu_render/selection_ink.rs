//! #8694: the colours that the 3D view really draws for a selection (#7557). A selected part
//! wears the palette's face ink (`u.hot`), not a literal in the shader; a selected stock is
//! denser than a plain one by the ratio of `STOCK_ALPHA_SELECTED` to `STOCK_ALPHA`. Each test
//! reads one pixel of a frame, so a shader that goes back to the old amber or the old alpha is red.
//! Same device, lock and skip policy as the rest of `gpu_render`.
//! Provenance: our own tests over our own shader and palette.

use super::{FORMAT, GPU_TEST_LOCK, SIDE, model_part, shared_device, stock_part};
use camcraft_app::schema::ColorVision;
use camcraft_app::stock::StockShape;
use camcraft_ui::egui_app::colorvision::{STOCK_ALPHA, STOCK_ALPHA_SELECTED, Semantic, palette};
use camcraft_ui::state::DisplayMode;
use camcraft_ui::viewport::{Camera, GpuPart, View3D};

/// Straight down on the middle of a 40 mm block whose top is at z = 40.
fn top_view() -> Camera {
    Camera { target: [0.0, 0.0, 40.0], yaw: 0.0, pitch: 1.5, dist: 120.0, ..Camera::default() }
}

/// The middle pixel of one frame of `parts` under `pal`; `None` without an adapter.
fn middle(parts: &[GpuPart], pal: &Semantic) -> Option<[u8; 4]> {
    let _guard = GPU_TEST_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (device, queue) = shared_device()?;
    let mut view = View3D::new(&device, FORMAT, SIDE, SIDE);
    view.set_document(&device, &queue, parts);
    view.set_palette(pal);
    let cam = top_view();
    let mut enc = device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("selection-ink") });
    view.render(&queue, &mut enc, &cam.mvp(1.0), cam.eye_f32(), DisplayMode::Shaded);
    queue.submit([enc.finish()]);
    let (rgba, ..) = view.snapshot_rgba(&device, &queue)?;
    let at = ((SIDE / 2) * SIDE + SIDE / 2) as usize * 4;
    rgba[at..at + 4].try_into().ok()
}

/// A selected part is drawn in the palette's face ink. The palette here has a green face ink that
/// no literal of the shader has: the pixel is green, and the same block unselected is grey.
#[test]
fn a_selected_part_wears_the_face_ink_of_the_palette() {
    let pal = Semantic { select_hot: [0.10, 0.90, 0.10], ..*palette(ColorVision::Off) };
    let mut selected = model_part(40.0);
    selected.selected = true;
    let (Some(sel), Some(plain)) = (middle(&[selected], &pal), middle(&[model_part(40.0)], &pal)) else {
        eprintln!("gpu test skipped: no usable adapter");
        return;
    };
    let [r, g, b, _] = sel.map(i32::from);
    assert!(g > 2 * r && g > 2 * b, "the selected top is green, the palette's face ink: {sel:?}");
    let [pr, pg, pb, _] = plain.map(i32::from);
    assert!((pr - pb).abs() < 40 && (pg - pb).abs() < 40, "the plain top is grey: {plain:?}");
}

/// sRGB byte to linear light.
fn lin(u: u8) -> f64 {
    let s = f64::from(u) / 255.0;
    if s <= 0.040_45 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

/// A selected stock is denser than a plain one: over the same ground and in the same tint, what the
/// stock adds to the ground is in the ratio of the two alphas (0.70 to 0.30), read in linear light.
/// The palette gives selected and plain stock one tint, so only the density differs.
#[test]
fn a_selected_stock_is_denser_than_a_plain_one_by_the_alpha_ratio() {
    let tint = [0.90, 0.40, 0.20];
    let pal = Semantic { clean: tint, select_warm: tint, ..*palette(ColorVision::Off) };
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: 40.0 };
    let mut selected = stock_part(&stock);
    selected.selected = true;
    let (Some(ground), Some(plain), Some(sel)) = (middle(&[], &pal), middle(&[stock_part(&stock)], &pal), middle(&[selected], &pal)) else {
        eprintln!("gpu test skipped: no usable adapter");
        return;
    };
    let added = |p: [u8; 4]| lin(p[0]) - lin(ground[0]);
    let (a_plain, a_sel) = (added(plain), added(sel));
    assert!(a_plain > 0.01, "the plain stock adds its tint to the ground: {plain:?} over {ground:?}");
    let ratio = a_sel / a_plain;
    let want = f64::from(STOCK_ALPHA_SELECTED / STOCK_ALPHA);
    assert!((ratio - want).abs() < 0.15, "selected stock is {ratio:.2} times as dense as plain, the alphas say {want:.2}");
}
