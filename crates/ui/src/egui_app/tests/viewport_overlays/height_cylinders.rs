//! #8007: the radius heights' cylinders as pixels, through the real scene and
//! the real pipelines - a light tint in the height's own colour, the part
//! readable through four nested walls, and a wall that shows from inside.
//! The ignored test renders the shell for the PR's before and after shots.
//! Provenance: our own tests over our own renderer; no vendor material.
//! Gate map: covers ui::viewport::shader, ui::radial_cylinder,
//! ui::egui_app::world.

use egui_wgpu::wgpu;

use camcraft_app::operation::{OpParams, OpType, RadialHeight, RadialSource};

use super::*;
use crate::radial_view_fixture::{Bar, generate, open, params};
use crate::state::DisplayMode;
use crate::viewport::{Camera, View3D};

const LAID: Bar = Bar { axis: 0, at: [0.0; 3] };
const SIDE: u32 = 400;

/// The scene's parts (no overlay line) from `cam`, as RGBA pixels.
fn pixels(state: &State, cam: &Camera) -> Option<Vec<[u8; 4]>> {
    let gpu = crate::headless_gpu::test_gpu("height_cylinders").unwrap_or_else(|e| panic!("{e}"))?;
    let mut view = View3D::new(&gpu.device, crate::egui_app::shell::VIEW3D_FORMAT, SIDE, SIDE);
    view.set_document(&gpu.device, &gpu.queue, &world::collect(state).parts);
    let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("height-cylinders") });
    view.render(&gpu.queue, &mut enc, &cam.mvp(1.0), cam.eye_f32(), DisplayMode::Shaded);
    gpu.queue.submit([enc.finish()]);
    let (rgba, ..) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
    Some(rgba.as_chunks::<4>().0.to_vec())
}

fn at(px: &[[u8; 4]], uv: [f32; 2]) -> [i32; 3] {
    let [x, y] = uv.map(|v| (v * SIDE as f32) as usize);
    let p = px[y * SIDE as usize + x];
    [0, 1, 2].map(|k| i32::from(p[k]))
}

fn largest_change(a: [i32; 3], b: [i32; 3]) -> i32 {
    (0..3).map(|k| (a[k] - b[k]).abs()).max().unwrap_or(0)
}

/// Rotary Parallel with all four heights a radius about the laid bar; the
/// stock is not drawn.
fn four_radii() -> State {
    let mut p = params(OpType::RotaryParallel);
    if let OpParams::RotaryParallel { top_r, bottom_r, .. } = &mut p {
        *top_r = Some(RadialHeight::of(RadialSource::Absolute, 9.0));
        *bottom_r = Some(RadialHeight::of(RadialSource::Absolute, 7.5));
    }
    let mut state = open(LAID, true, 1.0, p);
    assert_eq!(crate::radial_view::heights(&state).len(), 4);
    let setup = camcraft_app::setup::active(&state.world);
    state.hidden_stocks.push(camcraft_app::setup::stock_entity_name(&state.world, setup.as_deref()));
    state
}

#[test]
fn four_nested_walls_tint_the_view_and_leave_the_part_readable() {
    let mut state = four_radii();
    let cam = Camera::frame([0.0; 3], 30.0).toward([0.0, -1.0, 0.0]);
    let uv = |z: f64| crate::interact::project_uv(&cam.mvp(1.0), [-8.0, 0.0, z]).expect("in view");
    let Some(with) = pixels(&state, &cam) else { return };
    state.hidden_paths.push("R1".into());
    let Some(without) = pixels(&state, &cam) else { return };
    // Beside the part, between the retract and the clearance wall.
    let beside = largest_change(at(&with, uv(13.5)), at(&without, uv(13.5)));
    assert!(beside >= 6, "the clearance wall shows on the open ground: {beside}/255");
    // On the part: the four near walls together change it by less than a
    // third, and its own light and dark stay apart.
    let (lit, dark) = (uv(3.0), uv(-4.5));
    for spot in [lit, dark] {
        let d = largest_change(at(&with, spot), at(&without, spot));
        assert!(d > 0 && d < 85, "four walls change the part by {d}/255");
    }
    let contrast = |px: &[[u8; 4]]| largest_change(at(px, lit), at(px, dark));
    assert!(contrast(&with) * 3 >= contrast(&without) * 2, "the part's shading stays: {} of {}", contrast(&with), contrast(&without));
}

/// The tint is the height's own colour: a red Bottom wall reddens where a
/// blue Retract wall does not.
#[test]
fn a_wall_wears_its_own_height_colour() {
    let one = |slot: usize| {
        let mut state = open(LAID, true, 1.0, params(OpType::RotaryParallel));
        if let OpParams::RotaryParallel { clearance_r, retract_r, bottom_r, .. } = &mut state.op_ui.params {
            (*clearance_r, *retract_r, *bottom_r) = (None, None, None);
            *(if slot == 1 { retract_r } else { bottom_r }) = Some(RadialHeight::of(RadialSource::Absolute, 14.0));
        }
        state
    };
    let cam = Camera::frame([0.0; 3], 30.0).toward([0.0, -1.0, 0.0]);
    let uv = crate::interact::project_uv(&cam.mvp(1.0), [0.0, 0.0, 12.5]).expect("in view");
    let Some(retract) = pixels(&one(1), &cam) else { return };
    let Some(bottom) = pixels(&one(3), &cam) else { return };
    let (blue, red) = (at(&retract, uv), at(&bottom, uv));
    assert!(red[0] > blue[0] && blue[2] > red[2], "Bottom {red:?} is redder and Retract {blue:?} bluer");
}

#[test]
fn a_wall_shows_from_inside_the_cylinder() {
    let mut state = four_radii();
    state.hidden_models.push("bar".into());
    // The target is on the axis: every ray through it ends on a far wall.
    let cam = Camera::frame([0.0; 3], 4.0).toward([0.35, -1.0, 0.2]);
    let Some(with) = pixels(&state, &cam) else { return };
    state.hidden_paths.push("R1".into());
    let Some(without) = pixels(&state, &cam) else { return };
    let d = largest_change(at(&with, [0.5, 0.5]), at(&without, [0.5, 0.5]));
    assert!(d >= 4, "the walls show: {d}/255");
}

/// The shell with `params` applied through the command, generated, and open
/// on its Heights tab, in a window tall enough for the whole tab: the page,
/// the key, the cylinders and the path are one state.
fn shell(params: OpParams, theme: &str) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    sh.state = open(LAID, true, 1.0, params);
    generate(&mut sh.state);
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1500.0)).build_ui_state(frame, sh);
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
    crate::actions::target(&mut h.state_mut().state, crate::state::UiTarget::Operation("R1".into()));
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_HEIGHTS;
    h.run_steps(4);
    h.state_mut().state.cam = Camera::frame([2.0, 0.0, 0.0], 34.0).toward([0.9, -1.3, 0.55]);
    h.run_steps(4);
    h
}

/// The live shell paints the tags and the key rows of Rotary Flow.
#[test]
fn the_shell_paints_the_tags_and_the_key_of_the_cylinders() {
    let h = shell(params(OpType::RotaryFlow), "dark");
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    for want in ["Clearance (ball center)", "Retract (ball center)", "R 25.00 mm (ball center)"] {
        assert!(texts.iter().any(|t| t == want), "{want:?} is painted: {texts:?}");
    }
    assert_overlay_layout(&h);
}

/// Before and after shots for the PR body, `<tag>_<theme>_<kind>.png`.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_8007_SHOTS_OUT"]
fn render_height_cylinder_evidence_8007() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_8007_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_8007_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        for (kind, name) in [(OpType::RotaryParallel, "parallel"), (OpType::RotaryFlow, "flow")] {
            let mut h = shell(params(kind), theme);
            let png = crate::egui_app::tests::guide_images::paint_and_capture(&mut h);
            std::fs::write(out.join(format!("{tag}_{theme}_{name}.png")), png).expect("save image");
        }
        // The hard cases: four nested radii, and the eye between the walls.
        let views = [("nested", 34.0, [0.9, -1.3, 0.55]), ("inside", 5.0, [0.5, -1.0, 0.3])];
        for (name, reach, dir) in views {
            let mut p = params(OpType::RotaryParallel);
            if let OpParams::RotaryParallel { top_r, bottom_r, .. } = &mut p {
                *top_r = Some(RadialHeight::of(RadialSource::Absolute, 7.5));
                *bottom_r = Some(RadialHeight::of(RadialSource::Absolute, 5.5));
            }
            let mut h = shell(p, theme);
            h.state_mut().state.cam = Camera::frame([2.0, 0.0, 0.0], reach).toward(dir);
            let png = crate::egui_app::tests::guide_images::paint_and_capture(&mut h);
            std::fs::write(out.join(format!("{tag}_{theme}_{name}.png")), png).expect("save image");
        }
    }
}
