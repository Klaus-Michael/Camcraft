//! A stock whose top lies in the plane of the model's top (after a Face) is
//! drawn in one tint: the two surfaces have other triangles, so without a
//! depth bias each pixel took the one or the other (a patchy top). A stock
//! top some millimetres below the model's top is not drawn over it: the bias
//! is a step of the depth value, a longer distance on a larger part (#8696).
//! Provenance: our own tests over our own renderer; no vendor material.
//! Gate map: covers ui::viewport::pipes.

use egui_wgpu::wgpu;

use camcraft_app::commands::{CreateSetup, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::*;
use crate::state::DisplayMode;
use crate::viewport::{Camera, View3D};

const SIDE: u32 = 400;
/// Three views: oblique (the first pin's), steep from above, low and from the side.
const VIEWS: [[f64; 3]; 3] = [[-0.6, -0.7, 0.5], [-0.05, -0.1, 1.0], [-0.8, -0.5, 0.3]];

/// One frame of a block of `size` mm width, `size / 3` high, in a see-through stock whose top is
/// `gap` mm below the block's top, seen toward `view`; `None` for the stock leaves the stock out.
fn frame(size: f64, gap: Option<f64>, view: [f64; 3], zoom: f64) -> (Camera, Vec<[u8; 4]>) {
    let (hx, hy, h, m) = (size / 2.0, size * 25.0 / 60.0, size / 3.0, size / 30.0);
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-hx, -hy, 0.0), Point3::new(hx, hy, h))));
    state.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    if let Some(gap) = gap {
        let at = Location { pos: Point3::new(m / 2.0, m, -m), ..Default::default() };
        let shape = StockShape::Box { dx: size * 71.0 / 60.0, dy: size * 63.0 / 60.0, dz: h - gap + m };
        state.history.execute(w, SetStock::new(w, shape, at).expect("stock"));
    }
    let Some(gpu) = crate::headless_gpu::test_gpu("stock_on_model").unwrap_or_else(|e| panic!("{e}")) else { return (Camera::default(), Vec::new()) };
    let cam = camera(size, view, zoom);
    let mut view = View3D::new(&gpu.device, crate::egui_app::shell::VIEW3D_FORMAT, SIDE, SIDE);
    view.set_document(&gpu.device, &gpu.queue, &world::collect(&state).parts);
    let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("stock-on-model") });
    view.render(&gpu.queue, &mut enc, &cam.mvp(1.0), cam.eye_f32(), DisplayMode::Shaded);
    gpu.queue.submit([enc.finish()]);
    let (rgba, ..) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
    (cam, rgba.as_chunks::<4>().0.to_vec())
}

/// The camera of a block of `size` mm width: framed, then `zoom` times as far away.
fn camera(size: f64, view: [f64; 3], zoom: f64) -> Camera {
    let mut cam = Camera::frame([0.0, 0.0, size / 6.0], size).toward(view);
    cam.dist *= zoom;
    cam
}

/// The 40 x 40 points of the model's top, away from its edges (neighbours have the same light), as
/// pixel indices in a frame.
fn top_points(cam: &Camera, size: f64) -> Vec<(usize, usize)> {
    let (s, h) = (size / 60.0, size / 3.0);
    let at = |x: f64, y: f64| {
        let uv = crate::interact::project_uv(&cam.mvp(1.0), [x * s, y * s, h]).expect("in view").map(|v| (v * SIDE as f32) as usize);
        uv[1] * SIDE as usize + uv[0]
    };
    let mut points = Vec::new();
    for i in 0..40 {
        for j in 0..40 {
            let (x, y) = (-25.0 + f64::from(i) * 1.2, -20.0 + f64::from(j));
            points.push((at(x, y), at(x + 1.2, y)));
        }
    }
    points
}

fn spread(a: [u8; 4], b: [u8; 4]) -> i32 {
    (0..3).map(|k| (i32::from(a[k]) - i32::from(b[k])).abs()).max().unwrap_or(0)
}

/// With the stock top `gap` mm below the model's top: how many of the 1,600 points of the top are
/// tinted (differ from the bare model), and the worst step between two neighbours.
fn read(size: f64, gap: f64, view: [f64; 3], zoom: f64) -> Option<(usize, i32)> {
    let (cam, with) = frame(size, Some(gap), view, zoom);
    if with.is_empty() {
        return None;
    }
    let (_, bare) = frame(size, None, view, zoom);
    let points = top_points(&cam, size);
    let tinted = points.iter().filter(|(p, _)| spread(with[*p], bare[*p]) > 6).count();
    let worst = points.iter().map(|(p, q)| spread(with[*p], with[*q])).max().unwrap_or(0);
    Some((tinted, worst))
}


/// The bias in steps of the depth value (`pipes::ON_MODEL`, `constant: -4`): the pins hold its own
/// number, so that a bigger bias is red.
const STEPS: f64 = 4.0;

/// The constant part of the reach of the bias in mm, at the camera and the point of the model's top
/// that it looks at: a step of a `Depth32Float` near 1 is 2^-24, which is `2^-24 * d^2 / (2 * near)`
/// mm at the distance `d`. The slope term of the bias adds to it, more in a low view than in a steep
/// one; the measured reach (llvmpipe and an Apple GPU, `docs/decisions/8645-stock-tint.md`) is
/// under 40 times this number in all three views, and in the steep view under 6 times.
fn reach_mm(cam: &Camera, point: [f64; 3]) -> f64 {
    let e = cam.eye();
    let d = ((e[0] - point[0]).powi(2) + (e[1] - point[1]).powi(2) + (e[2] - point[2]).powi(2)).sqrt();
    STEPS * 2f64.powi(-24) * d * d / (2.0 * cam.near_plane())
}

/// Each size, seen as framed and from three times as far.
fn cases() -> impl Iterator<Item = (f64, f64)> {
    [60.0, 600.0, 1800.0].into_iter().flat_map(|size| [1.0, 3.0].map(|zoom| (size, zoom)))
}

/// Stock top in the plane of the model's top, three sizes, two zooms, three views: one even tint
/// over the whole top (a bias too small leaves patches, #8645).
#[test]
fn a_stock_top_on_the_model_top_is_one_even_tint() {
    for (size, zoom) in cases() {
        for view in VIEWS {
            let Some((tinted, worst)) = read(size, 0.0, view, zoom) else { return };
            assert!(worst <= 6, "{size} mm x{zoom}, view {view:?}: the top is patchy, neighbours differ by {worst}/255");
            assert_eq!(tinted, 1600, "{size} mm x{zoom}, view {view:?}: the stock does not cover the whole top ({tinted}/1600)");
        }
    }
}

/// A stock top below the model's top is not drawn over it (#8696). The gap of each case is a
/// multiple of the reach that `reach_mm` calculates at that case's camera distance, never a number
/// that was found by trying (#8751): 40 times in each of the three views, and 6 times in the steep
/// view, where the slope term is small. With a bias of -16 the second row is red.
#[test]
fn a_stock_top_below_the_model_top_leaves_the_top_bare() {
    for (size, zoom) in cases() {
        for (view, times) in [(VIEWS[0], 40.0), (VIEWS[1], 40.0), (VIEWS[2], 40.0), (VIEWS[1], 6.0)] {
            let reach = reach_mm(&camera(size, view, zoom), [0.0, 0.0, size / 3.0]);
            let gap = times * reach;
            assert!(gap >= 2.0 * reach, "a pin is at least two reaches clear of the limit");
            let Some((tinted, _)) = read(size, gap, view, zoom) else { return };
            assert_eq!(tinted, 0, "{size} mm x{zoom}, stock top {gap:.2} mm ({times} x {reach:.3} mm) below, view {view:?}: {tinted}/1600 points of the top are tinted");
        }
    }
}

/// The near plane is a thousandth of the distance to the target (and 1e-5 at least), which is what
/// makes the reach grow in proportion to the distance, not with its square (#8751): a fixed 0.1 mm
/// from 100 mm on made it 9 mm at 5 m. It is always in front of the target.
#[test]
fn the_near_plane_rides_the_distance_and_stays_in_front_of_the_target() {
    for dist in [0.5, 10.0, 100.0, 5760.0, 1.0e5] {
        let cam = Camera { dist, ..Camera::default() };
        let near = cam.near_plane();
        assert!((near - (dist * 0.001).max(1e-5)).abs() < 1e-12, "dist {dist}: near {near}");
        assert!(near < dist * 0.01, "dist {dist}: the near plane {near} is far inside the way to the target");
    }
    let (far, near) = (Camera { dist: 5760.0, ..Camera::default() }, Camera { dist: 100.0, ..Camera::default() });
    assert!(far.near_plane() > 50.0 * near.near_plane() * 0.99, "a camera 57 times as far has a near plane 57 times as far");
}

/// Clip coordinates (x, y, z, w) of a world point by a column-major mvp.
fn clip(m: &[[f32; 4]; 4], p: [f64; 3]) -> [f64; 4] {
    let v = [p[0], p[1], p[2], 1.0];
    std::array::from_fn(|i| (0..4).map(|c| f64::from(m[c][i]) * v[c]).sum())
}

/// At 5 m `near` is 5 mm. The depth row is the OpenGL span and wgpu clips at z = 0, so what is
/// nearer than about twice `near` (10 mm) is clipped and nothing else (a point 8 mm in front of the
/// eye is, one 12 mm in front is not), and the picking ray of a screen point
/// passes through the point that the matrix projects to that screen point, to under half a
/// millimetre at 5 m (one pixel there is about 13 mm; the matrix is f32): x, y and w of the matrix do not hold the near plane (#8751).
#[test]
fn at_5_m_only_what_is_nearer_than_10_mm_is_clipped_and_picking_stays_exact() {
    let cam = Camera { target: [10.0, -20.0, 5.0], yaw: 0.7, pitch: 0.4, dist: 5000.0, ..Camera::default() };
    assert!((cam.near_plane() - 5.0).abs() < 1e-9);
    let (e, m) = (cam.eye(), cam.mvp(1.5));
    let fwd = {
        let t = cam.target;
        let v = [t[0] - e[0], t[1] - e[1], t[2] - e[2]];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / l, v[1] / l, v[2] / l]
    };
    let ahead = |mm: f64| [e[0] + fwd[0] * mm, e[1] + fwd[1] * mm, e[2] + fwd[2] * mm];
    assert!(clip(&m, ahead(8.0))[2] < 0.0, "8 mm in front of the eye is clipped");
    assert!(clip(&m, ahead(12.0))[2] > 0.0, "12 mm in front of the eye is not");
    for p in [[300.0, 40.0, -200.0], [-1500.0, 800.0, 900.0], [10.0, -20.0, 5.0]] {
        let uv = crate::interact::project_uv(&m, p).expect("in front of the eye");
        let ndc = [uv[0] * 2.0 - 1.0, 1.0 - uv[1] * 2.0];
        let (o, d) = cam.ray_through(ndc, 1.5).expect("a ray");
        let w = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
        let t = w[0] * d[0] + w[1] * d[1] + w[2] * d[2];
        let off = ((w[0] - t * d[0]).powi(2) + (w[1] - t * d[1]).powi(2) + (w[2] - t * d[2]).powi(2)).sqrt();
        assert!(off < 0.5, "the ray of the screen point of {p:?} misses it by {off} mm at 5 m");
    }
}
