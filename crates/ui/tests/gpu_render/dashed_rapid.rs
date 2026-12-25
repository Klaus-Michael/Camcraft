//! #8695: a rapid line is a dashed line, cut by the wide-line shader in pixels. A long rapid shows
//! several dashes with gaps; a plain line stays whole; a rapid so short that its length is under
//! a dash still shows one dash; a rapid seen end-on stays a dot. The lines are the overlay's own
//! (`viewport::dashed` ink, `segment_bytes`), so a shader that forgets the flag is red.
//! Same device, lock and skip policy as the rest of `gpu_render`.
//! Provenance: our own tests over our own shader.

use super::{FORMAT, GPU_TEST_LOCK, SIDE, shared_device};
use camcraft_ui::state::DisplayMode;
use camcraft_ui::viewport::{Camera, View3D, dashed};

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

fn seg(a: [f32; 3], b: [f32; 3], ink: [f32; 3]) -> [[f32; 6]; 2] {
    [[a[0], a[1], a[2], ink[0], ink[1], ink[2]], [b[0], b[1], b[2], ink[0], ink[1], ink[2]]]
}

/// A frame of the overlay `lines` from straight above, 2 px wide; `None` without an adapter.
fn frame(lines: &[[f32; 6]]) -> Option<Vec<u8>> {
    let _guard = GPU_TEST_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (device, queue) = shared_device()?;
    let mut view = View3D::new(&device, FORMAT, SIDE, SIDE);
    view.set_line_px(2.0);
    view.set_overlay(&device, &queue, lines);
    let cam = Camera { target: [0.0, 0.0, 0.0], yaw: 0.0, pitch: 1.5, dist: 120.0, ..Camera::default() };
    let mut enc = device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("dashed-rapid") });
    view.render(&queue, &mut enc, &cam.mvp(1.0), cam.eye_f32(), DisplayMode::Shaded);
    queue.submit([enc.finish()]);
    Some(view.snapshot_rgba(&device, &queue)?.0)
}

/// Lit pixels (bright) of the central row, the central column, and the whole frame.
fn lit(img: &[u8], i: usize) -> bool {
    img[i * 4] > 150 && img[i * 4 + 1] > 150
}

/// The runs of lit pixels along the central row and the central column: the larger count.
fn runs(img: &[u8]) -> usize {
    let n = SIDE as usize;
    let count = |at: &dyn Fn(usize) -> usize| (0..n).filter(|k| lit(img, at(*k)) && (*k == 0 || !lit(img, at(*k - 1)))).count();
    count(&|k| (n / 2) * n + k).max(count(&|k| k * n + n / 2))
}

fn total(img: &[u8]) -> usize {
    (0..(SIDE * SIDE) as usize).filter(|i| lit(img, *i)).count()
}

#[test]
fn a_long_rapid_shows_dashes_with_gaps_and_a_plain_line_is_whole() {
    let long = |ink| seg([-45.0, 0.0, 0.0], [45.0, 0.0, 0.0], ink);
    let (Some(plain), Some(dash)) = (frame(&long(WHITE)), frame(&long(dashed(WHITE)))) else {
        eprintln!("gpu test skipped: no usable adapter");
        return;
    };
    let rp = runs(&plain);
    let rd = runs(&dash);
    assert_eq!(rp, 1, "a plain line is one run");
    assert!(rd >= 5, "a rapid shows several dashes: {rd} runs");
    assert!(total(&dash) * 10 < total(&plain) * 8 && total(&dash) * 10 > total(&plain) * 3, "about 4 of 7 of the line is lit: {} of {}", total(&dash), total(&plain));
}

#[test]
fn a_short_rapid_keeps_a_dash_and_one_seen_end_on_stays_a_dot() {
    let tiny = seg([0.0, 0.0, 0.0], [0.3, 0.0, 0.0], dashed(WHITE));
    let end_on = seg([0.0, 0.0, 30.0], [0.0, 0.0, 0.0], dashed(WHITE));
    let (Some(a), Some(b)) = (frame(&tiny), frame(&end_on)) else {
        eprintln!("gpu test skipped: no usable adapter");
        return;
    };
    assert!(total(&a) >= 2, "a rapid under one dash long still shows: {} lit pixels", total(&a));
    assert!(total(&b) >= 1, "a rapid seen end-on stays a dot: {} lit pixels", total(&b));
}

/// Pictures of the app for the pull request (#8695): the first-part example with every path
/// shown and the second operation selected, in each colour-vision mode, on the dark and the
/// light ground. Opt-in: writes PNGs only when `CAMCRAFT_8695_SHOTS_OUT` names a folder.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_8695_SHOTS_OUT"]
fn render_ink_evidence_8695() {
    use super::{DOC_H, DOC_W, doc_parts, docs_steps};
    use camcraft_app::schema::ColorVision;
    use camcraft_ui::egui_app::{colorvision, theme::{self, Tokens}};
    use camcraft_ui::interact;
    use camcraft_ui::state::CommandKind;
    let Some(out) = std::env::var_os("CAMCRAFT_8695_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let (mut state, ..) = docs_steps();
    let ops: Vec<String> = camcraft_app::setup::operation_order(&state.world).into_iter().map(|(n, _)| n).collect();
    state.show_all_paths = true;
    state.hidden_paths = Vec::new();
    state.pending.push_back(CommandKind::Select(Some(ops[ops.len().min(2) - 1].clone())));
    state.drain_actions();
    let cam = Camera { target: [0.0, 0.0, 10.0], yaw: 0.9, pitch: 0.42, dist: 150.0, ..Camera::default() };
    let _guard = GPU_TEST_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some((device, queue)) = shared_device() else { return };
    for (light, name) in [(false, "dark"), (true, "light")] {
        theme::set_current(if light { &Tokens::LIGHT } else { &Tokens::DARK });
        for (mode, word) in [(ColorVision::Off, "normal"), (ColorVision::Protan, "protan"), (ColorVision::Deutan, "deutan"), (ColorVision::Tritan, "tritan")] {
            camcraft_app::commands::color_vision_set(&mut state.session_prefs, mode);
            let paths = interact::toolpath_overlay(&state);
            // The app's own target format (not sRGB), so the ground is the theme's ground.
            let mut view = View3D::new(&device, egui_wgpu::wgpu::TextureFormat::Rgba8Unorm, DOC_W, DOC_H);
            view.set_document(&device, &queue, &doc_parts(&state));
            view.set_overlay(&device, &queue, &paths.lines.flat());
            view.set_arrows(&device, &queue, &paths.arrows.flat());
            view.set_marks(&device, &queue, &paths.marks.flat());
            view.set_palette(&colorvision::palette_live(&state.session_prefs));
            view.set_line_px(2.0);
            let mut enc = device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("ink-evidence") });
            view.render(&queue, &mut enc, &cam.mvp(f64::from(DOC_W) / f64::from(DOC_H)), cam.eye_f32(), DisplayMode::ShadedEdges);
            queue.submit([enc.finish()]);
            let (rgba, w, h) = view.snapshot_rgba(&device, &queue).expect("readback");
            image::RgbaImage::from_raw(w, h, rgba).expect("image").save(out.join(format!("{name}-{word}.png"))).expect("save");
        }
    }
    theme::set_current(&Tokens::DARK);
}
