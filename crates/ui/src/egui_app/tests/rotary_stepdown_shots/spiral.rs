//! #8033 evidence (run by hand, `#[ignore]`): the shipping shell in the
//! dark theme, side view, with Rotary Flow on an oval bar in a round
//! blank at a 1.5 mm radial stepdown, for each link style. On a kernel
//! that refuses the spiral the picture shows the refusal. The PNGs go to
//! the folder `CAMCRAFT_8033_OUT`, as `<tag>-<style>.png` with the tag of
//! `CAMCRAFT_8033_TAG`.
//! Provenance: our own capture rig (`review_1710_evidence.rs`'s
//! pattern); no vendor material consulted.

use super::super::*;
use crate::viewport::{Camera, View3D};
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{feature, quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::multiaxis::RotaryLinkStyle;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

/// The oval bar's semi-axes and half length, along +X.
const A: f64 = 10.0;
const B: f64 = 6.0;
const L: f64 = 12.0;

fn oval() -> Vec<Triangle> {
    let n = 96;
    let at = |k: usize, x: f64| {
        let th = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        Point3::new(x, A * th.cos(), B * th.sin())
    };
    let mut f = Vec::new();
    for k in 0..n {
        f.push(Triangle::new(at(k, -L), at(k, L), at(k + 1, L)));
        f.push(Triangle::new(at(k, -L), at(k + 1, L), at(k + 1, -L)));
        f.push(Triangle::new(Point3::new(L, 0.0, 0.0), at(k, L), at(k + 1, L)));
        f.push(Triangle::new(Point3::new(-L, 0.0, 0.0), at(k + 1, -L), at(k, -L)));
    }
    f
}

fn shell(style: RotaryLinkStyle) -> ShellUi {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    let w = &st.world;
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    st.history.execute(w, AddTool::new(w, "BN-0600", tool).expect("tool"));
    st.history.execute(w, LoadMachine::builtin(w, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location { pos: Point3::new(-L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    st.history.execute(w, SetStock::new(w, StockShape::Cylinder { diameter: 21.0, height: 2.0 * L }, loc).expect("blank"));
    st.history.execute(w, ImportModel::from_mesh("oval bar", Mesh::from_facets(oval())));
    let bar = model::find_by_name(w, "oval bar").expect("bar");
    let f = model::features_of(w, &bar).expect("features");
    let mut rings: Vec<(f64, GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let x = pts.first()?[0];
            let ring = pts.len() > 10 && pts.iter().all(|p| (p[0] - x).abs() < 1e-4);
            ring.then(|| (x, GeoSel { entity: "oval bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    rings.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(rings.len(), 2, "the bar's two end rings");
    let params = OpParams::RotaryFlow {
        tolerance: 0.05,
        stepover: Some(2.0),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: style,
        lateral_shift: 0.0,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        stock_to_leave: 0.0,
        stepdown: Some(1.5),
        max_passes: None,
        pass_lead: Default::default(),
    };
    let picks = SrcRef::Selection(rings.into_iter().map(|(_, g)| g).collect());
    st.history.execute(w, CreateOperation::new(w, "Rotary Flow", "BN-0600", picks, params).expect("create"));
    st.pending.push_back(CommandKind::Select(Some("Rotary Flow".into())));
    st.drain_actions();
    st.generate_now_or_queue("Rotary Flow".into());
    st.ui_target = UiTarget::Operation("Rotary Flow".into());
    st.sync_ops_ui();
    st.op_tab = super::super::super::op_tabs::SEC_PASSES;
    st.show_all_paths = true;
    st.doc_version += 1;
    let op = model::find_by_name(&st.world, "Rotary Flow").expect("op");
    match model::toolpath_of(&st.world, &op) {
        Some(t) => eprintln!("{style:?}: {} moves, {:#?}", t.path.moves.len(), t.path.notes),
        None => eprintln!("{style:?}: no program"),
    }
    sh
}

/// The viewport drawn into the shell, as the app draws it.
fn viewport(h: &mut Harness<'static, ShellUi>) {
    let gpu = crate::headless_gpu::device().expect("the evidence needs an adapter");
    let sh = h.state_mut();
    let [w, height] = sh.viewport_points.map(|n| n.max(1.0).round() as u32);
    let mut view = View3D::new(&gpu.device, super::super::super::shell::VIEW3D_FORMAT, w, height);
    let scene = world::collect(&sh.state);
    view.set_document(&gpu.device, &gpu.queue, &scene.parts);
    view.set_overlay(&gpu.device, &gpu.queue, &scene.overlay.flat());
    let mut eye = None;
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    crate::egui_app::view_pass::encode(&mut sh.state, &mut view, &mut eye, &gpu.device, &gpu.queue, &mut enc, 1.0);
    gpu.queue.submit([enc.finish()]);
    let (rgba, w, height) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("viewport readback");
    let img = ColorImage::from_rgba_unmultiplied([w as usize, height as usize], &rgba);
    sh.viewport_tex.as_mut().expect("shell initialized").set(img, TextureOptions::LINEAR);
    h.run_steps(2);
}

#[ignore = "screenshot capture for #8033, run by hand with CAMCRAFT_8033_OUT set"]
#[test]
fn render_rotary_spiral_stepdown_8033() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_8033_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_8033_TAG").unwrap_or_else(|_| "after".into());
    std::fs::create_dir_all(&out).expect("the folder");
    for (name, style) in [("lift", RotaryLinkStyle::Lift), ("spiral", RotaryLinkStyle::Spiral), ("spiral-lap", RotaryLinkStyle::SpiralLap)] {
        let mut h = Harness::builder().with_size(Vec2::new(1440.0, 960.0)).build_ui_state(frame, shell(style));
        h.run_steps(3);
        h.state_mut().state.cam = Camera::frame([0.0, 0.0, 0.0], 14.0).toward([0.0, -1.0, 0.0]);
        h.run_steps(2);
        viewport(&mut h);
        h.render().expect("render").save(out.join(format!("{tag}-{name}.png"))).expect("save");
    }
}
