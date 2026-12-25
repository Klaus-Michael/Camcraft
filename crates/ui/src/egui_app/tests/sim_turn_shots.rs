//! #5221 screenshot capture (run by hand, `#[ignore]`): the reporter's
//! shape through the real command machinery, played to the same
//! mid-play frame, rendered through the real `view_pass::encode` path
//! (the traced stock eye and its work turn included), and written as a
//! PNG to `CAMCRAFT_SIM_TURN_SHOT`. The before and after heads run this
//! same file, so the pixels differ only by the code under review.
//! Provenance: our own capture rig (`guide_images.rs`'s pattern); no
//! vendor material consulted.

use std::path::PathBuf;
use std::sync::Arc;

use egui::ColorImage;
use egui_wgpu::wgpu;
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};

use super::*;
use crate::state::Sim;
use crate::viewport::{Camera, View3D};

/// The viewport the shots render at (the guide rig's own size).
const SHOT: (u32, u32) = (1200, 760);

#[ignore = "screenshot capture for #5226, run by hand with CAMCRAFT_SIM_TURN_SHOT set"]
#[test]
fn the_rotary_playback_shot_captures_the_traced_stock_at_one_playhead() {
    use camcraft_app::commands::{
        AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock,
    };
    use camcraft_app::geometry::{Mesh, Point3, Triangle, feature};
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
    h.execute(
        &state.world,
        SetStock::new(
            &state.world,
            StockShape::Box { dx: 40.0, dy: 18.0, dz: 18.0 },
            Location { pos: Point3::new(-20.0, -9.0, -9.0), ..Default::default() },
        )
        .expect("box stock"),
    );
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
        tolerance: 0.1,
        stepover: Some(2.0),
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
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
        stated_axis: None,
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    };
    h.execute(
        &state.world,
        CreateOperation::new(
            &state.world,
            "OP",
            "BN-0600",
            SrcRef::Selection(items.into_iter().map(|(_, g)| g).collect()),
            params,
        )
        .expect("create"),
    );
    h.execute(&state.world, GenerateOperation::new(&state.world, "OP").expect("generate"));
    state.doc_version += 1;

    // The playback: paused at the same mid-cut frame on both heads.
    let sc = crate::egui_app::shell::sim_script(&state);
    assert!(sc.total > 0.0, "the Rotary Flow program scripted");
    state.sim_script_cache = Some((state.doc_version, Arc::new(sc)));
    let t = state
        .sim_script_cache
        .as_ref()
        .and_then(|(_, sc)| Some(sc.total * 0.5).filter(|t| t.is_finite()))
        .expect("a finite mid-play time");
    state.sim = Some(Sim { t, playing: false, speed: 1.0 });
    let view_turn = crate::work_turn::play_view(&state).expect("the playhead carries a turn");
    assert!(view_turn.angle.abs() > 1e-6, "a nonzero work turn at the shot");

    // The camera: the stock box seen from the front, above and aside.
    state.cam = Camera::frame([0.0, 0.0, 0.0], 30.0).toward([0.9, -1.3, 0.55]);

    let Some(gpu) = crate::headless_gpu::test_gpu("sim_turn_shots").unwrap_or_else(|e| panic!("{e}")) else {
        eprintln!("sim_turn_shots: no adapter - skipped");
        return;
    };
    let mut view = View3D::new(&gpu.device, super::super::shell::VIEW3D_FORMAT, SHOT.0, SHOT.1);
    // The scene parts ride the turn (`world::collect` under the paused
    // playhead); the eye's traced frame is prepared inside `encode`.
    let scene = world::collect(&state);
    view.set_document(&gpu.device, &gpu.queue, &scene.parts);
    view.set_overlay(&gpu.device, &gpu.queue, &scene.overlay.flat());
    let mut eye = Some(
        crate::trace::eye::StockEye::new(&gpu.device, super::super::shell::VIEW3D_FORMAT)
            .expect("the stock eye builds"),
    );
    // Playback builds its field off-thread (play_layer): run frames
    // until the eye's traced frame is ready, as the live shell does.
    let mut traced_shown = false;
    for _ in 0..600 {
        let mut enc = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sim-turn-shots") });
        crate::egui_app::view_pass::encode(&mut state, &mut view, &mut eye, &gpu.device, &gpu.queue, &mut enc, 1.0);
        gpu.queue.submit([enc.finish()]);
        if state.field_view.as_ref().is_some_and(|r| r.is_ok()) {
            // One more frame: the eye binds the field that just landed.
            let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("sim-turn-shots-final"),
            });
            crate::egui_app::view_pass::encode(&mut state, &mut view, &mut eye, &gpu.device, &gpu.queue, &mut enc, 1.0);
            gpu.queue.submit([enc.finish()]);
            traced_shown = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(traced_shown, "the playback field never landed for the traced stock");
    let (rgba, rw, rh) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
    let bg = rgba.first_chunk::<4>().copied().expect("non-empty readback");
    let non_bg = rgba.as_chunks::<4>().0.iter().filter(|px| **px != bg).count();
    assert!(non_bg > 200, "the viewport rendered blank ({non_bg} non-bg pixels)");

    let out = std::env::var_os("CAMCRAFT_SIM_TURN_SHOT")
        .map(PathBuf::from)
        .expect("CAMCRAFT_SIM_TURN_SHOT names the PNG to write");
    let img = ColorImage::from_rgba_unmultiplied([rw as usize, rh as usize], &rgba);
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Best, FilterType::Adaptive)
        .write_image(img.as_raw(), img.width() as u32, img.height() as u32, image::ExtendedColorType::Rgba8)
        .expect("encode PNG");
    std::fs::write(&out, &png).unwrap_or_else(|e| panic!("write {}: {e}", out.display()));
    eprintln!("sim_turn_shots: wrote {} ({} bytes)", out.display(), png.len());
}
