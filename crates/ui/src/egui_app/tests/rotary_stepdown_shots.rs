//! #7470 evidence (run by hand, `#[ignore]`): Rotary Flow's generated
//! program on the turned bar in a d18 blank, as one full-depth pass and
//! as a 1 mm radial stepdown, rendered through the real viewport path
//! (`view_pass::encode`). The PNGs go to the folder
//! `CAMCRAFT_7470_LADDER_OUT`.
//! Gate map: evidence only; asserts only that the program generated and
//! the viewport is not blank.
//! Provenance: our own capture rig (`sim_turn_shots.rs`'s pattern); no
//! vendor material consulted.

use std::path::PathBuf;

use egui::ColorImage;
use egui_wgpu::wgpu;
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};

use super::*;
use crate::viewport::{Camera, View3D};

// #8033: the spiral link styles' levels, in the shell.
mod spiral;

const SHOT: (u32, u32) = (1200, 760);

#[ignore = "screenshot capture for #7470, run by hand with CAMCRAFT_7470_LADDER_OUT set"]
#[test]
fn render_rotary_stepdown_ladder_7470() {
    let Some(out) = std::env::var_os("CAMCRAFT_7470_LADDER_OUT").map(PathBuf::from) else { return };
    std::fs::create_dir_all(&out).expect("the folder");
    for (file, stepdown) in [("ladder-one-pass.png", None), ("ladder-stepdown-1mm.png", Some(1.0))] {
        let png = shot(stepdown);
        std::fs::write(out.join(file), &png).expect("write the PNG");
    }
}

fn shot(stepdown: Option<f64>) -> Vec<u8> {
    use camcraft_app::commands::{
        AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock,
    };
    use camcraft_app::geometry::{Mesh, Point3, Triangle, feature, quat_from_axis_angle};
    use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::catalog;

    // The laid bar: a d12 shank necked to d10, revolved about +Z and
    // relaid along +X (the same fixture `sim_work_turn.rs` pins).
    let meridian: [(f64, f64); 6] =
        [(0.0, -16.0), (6.0, -16.0), (6.0, -2.0), (5.0, 2.0), (5.0, 16.0), (0.0, 16.0)];
    let pt = |rho: f64, z: f64, j: usize| {
        let th = std::f64::consts::TAU * j as f64 / 72.0;
        Point3::new(rho * th.cos(), rho * th.sin(), z)
    };
    let mut revolved = Vec::new();
    for w in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..72 {
            let k = (j + 1) % 72;
            let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
            if ra <= 1e-12 {
                revolved.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                revolved.push(Triangle::new(a1, a2, b2));
            } else {
                revolved.push(Triangle::new(a1, a2, b2));
                revolved.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    let laid: Vec<Triangle> = revolved
        .iter()
        .map(|t| {
            Triangle::new(
                Point3::new(t.a.z, t.a.x, t.a.y),
                Point3::new(t.b.z, t.b.x, t.b.y),
                Point3::new(t.c.z, t.c.x, t.c.y),
            )
        })
        .collect();

    let mut state = State::new();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&state.world, AddTool::new(&state.world, "BN-0600", tool).expect("tool"));
    h.execute(
        &state.world,
        LoadMachine::builtin(&state.world, "Tormach 770MX + microARC 4").expect("machine"),
    );
    // A d18 bar blank over the neck (x 2..16): 4 mm of stock on the d10.
    let loc = Location { pos: Point3::new(2.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&state.world, SetStock::new(&state.world, StockShape::Cylinder { diameter: 18.0, height: 14.0 }, loc).expect("bar blank"));
    h.execute(&state.world, ImportModel::from_mesh("bar", Mesh::from_facets(laid)));
    state.doc_version += 1;

    // The flow band's picks: the two edge rings of the neck (x 2, x 16).
    let bar = model::find_by_name(&state.world, "bar").expect("bar");
    let f = model::features_of(&state.world, &bar).expect("features");
    let mut items: Vec<([f64; 3], GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let at = |s: f64| pts.iter().all(|p| (p[0] - s).abs() < 1e-4);
            let on_band = at(2.0) || at(16.0);
            let n = pts.len() as f64;
            let key =
                pts.iter().fold([0.0f64; 3], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n, a[2] + p[2] / n]);
            on_band.then(|| (key, GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    items.sort_by(|a, b| {
        a.0[0].total_cmp(&b.0[0]).then(a.0[1].total_cmp(&b.0[1])).then(a.0[2].total_cmp(&b.0[2]))
    });
    assert!(items.len() >= 2, "the band's two edge rings must exist, got {}", items.len());
    let params = OpParams::RotaryFlow {
        tolerance: 0.05,
        stepover: Some(1.0),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: camcraft_app::multiaxis::RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        stock_to_leave: 0.0,
        stepdown,
        max_passes: None,
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
    };
    let picks = SrcRef::Selection(items.into_iter().map(|(_, g)| g).collect());
    h.execute(&state.world, CreateOperation::new(&state.world, "OP", "BN-0600", picks, params).expect("create"));
    h.execute(&state.world, GenerateOperation::new(&state.world, "OP").expect("generate"));
    state.doc_version += 1;
    let op = model::find_by_name(&state.world, "OP").expect("op");
    let tp = model::toolpath_of(&state.world, &op).expect("the program generated");
    eprintln!("ladder shot {stepdown:?}: {} moves, notes {:?}", tp.path.moves.len(), tp.path.notes);

    state.show_all_paths = true;
    state.cam = Camera::frame([9.0, 0.0, 0.0], 12.0).toward([0.35, -1.3, 0.55]);
    let gpu = crate::headless_gpu::test_gpu("rotary_stepdown_shots").unwrap_or_else(|e| panic!("{e}")).expect("a GPU adapter");
    let mut view = View3D::new(&gpu.device, super::super::shell::VIEW3D_FORMAT, SHOT.0, SHOT.1);
    let scene = world::collect(&state);
    view.set_document(&gpu.device, &gpu.queue, &scene.parts);
    view.set_overlay(&gpu.device, &gpu.queue, &scene.overlay.flat());
    let mut eye = None;
    let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("rotary-stepdown-shots") });
    crate::egui_app::view_pass::encode(&mut state, &mut view, &mut eye, &gpu.device, &gpu.queue, &mut enc, 1.0);
    gpu.queue.submit([enc.finish()]);
    let (rgba, rw, rh) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
    let bg = rgba.first_chunk::<4>().copied().expect("non-empty readback");
    let non_bg = rgba.as_chunks::<4>().0.iter().filter(|px| **px != bg).count();
    assert!(non_bg > 200, "the viewport rendered blank ({non_bg} non-bg pixels)");
    let img = ColorImage::from_rgba_unmultiplied([rw as usize, rh as usize], &rgba);
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Best, FilterType::Adaptive)
        .write_image(img.as_raw(), img.width() as u32, img.height() as u32, image::ExtendedColorType::Rgba8)
        .expect("encode PNG");
    png
}
