//! #6865: the playback of an indexed (3+2) op on a machine whose rotary
//! turns the WORK (the shipped Tormach 770MX + microARC 4, right side)
//! turns the part about the A line and keeps the tool upright - the
//! continuous rotary kinds' own work turn (#4266, #6327), not a second
//! mechanism. The issue's three indexes (posted A18.116, A-59.036 and
//! A-180), a back-half `B 180` index, a tilted Pocket, and the draws
//! that must not change: a 3-axis op, and a head that tilts the tool.
//! Real commands, real generation, the real timeline; positions only.
//! Provenance: our own tests over our own playback; no vendor material.

use std::sync::Arc;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::machine::parse_mch;
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef, Tilt};
use camcraft_app::schema::Location;
use camcraft_app::sim_machine_view::{PlayTurn, play_turn, turn_point};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::state::{Sim, State};

const TORMACH: &str = "Tormach 770MX + microARC 4 (right side)";

fn tilt(a_deg: f64, b_deg: f64) -> Tilt {
    Tilt { basis_version: 1, a_deg, b_deg, origin: [0.0; 3] }
}

fn from_stock(offset: f64) -> Height {
    Height { reference: HeightReference::TopOfStock, offset }
}

fn face(tilt: Option<Tilt>) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt,
        stepover: 6.0,
        clearance_z: from_stock(15.0),
        cut_z: from_stock(-1.0),
        top_z: None,
        stepdown: None,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn pocket(tilt: Option<Tilt>) -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: from_stock(15.0),
        retract_z: None,
        top_z: from_stock(0.0),
        bottom_z: from_stock(-2.0),
        stepdown: 2.0,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.4,
        blend_turns: false,
        tilt,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

/// A bar along the A line (X), centred on the WCS origin as the
/// indexed post's setup law reads it, a block part inside it, the
/// machine mounted; each Face generated from the stock, a Pocket from
/// the part.
fn doc(machine: impl FnOnce(&flecs_ecs::prelude::World) -> LoadMachine, ops: Vec<(&str, OpParams)>) -> State {
    let mut state = State::new();
    let mut h = History::default();
    let m = machine(&state.world);
    h.execute(&state.world, m);
    let at = Location { pos: Point3::new(-40.0, -20.0, -20.0), ..Location::default() };
    h.execute(&state.world, SetStock::new(&state.world, StockShape::Box { dx: 80.0, dy: 40.0, dz: 40.0 }, at).expect("stock"));
    let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog");
    h.execute(&state.world, AddTool::new(&state.world, "EM-0600-4FL", tool).expect("tool"));
    let part = cube(Point3::new(-25.0, -15.0, -15.0), Point3::new(25.0, 15.0, 15.0));
    h.execute(&state.world, ImportModel::from_mesh("part", Mesh::from_facets(part.facets.to_vec())));
    for (name, params) in ops {
        let src = if matches!(params, OpParams::Pocket { .. }) { SrcRef::Entity("part".into()) } else { SrcRef::Stock };
        h.execute(&state.world, CreateOperation::new(&state.world, name, "EM-0600-4FL", src, params).expect("create"));
        h.execute(&state.world, GenerateOperation::new(&state.world, name).expect("generate"));
        let e = camcraft_app::model::find_by_name(&state.world, name).expect("op");
        let tp = camcraft_app::model::toolpath_of(&state.world, &e).expect("a toolpath");
        assert!(!tp.path.moves.is_empty(), "{name} generates: {:?}", tp.path.notes);
    }
    state.doc_version += 1;
    state
}

fn tormach(world: &flecs_ecs::prelude::World) -> LoadMachine {
    LoadMachine::builtin(world, TORMACH).expect("the shipped right-side microARC")
}

/// The time at the middle segment of `op`, past its index move: a
/// frame whose pose is the op's own tilt at both ends.
fn mid_of(sc: &camcraft_app::sim::Script, op: &str) -> f64 {
    let i = sc.ops.iter().position(|n| n == op).expect("the op is on the timeline");
    let segs: Vec<usize> = (0..sc.segs.len()).filter(|&k| sc.segs[k].op == i && sc.segs[k].abc.0 == sc.segs[k].abc.1).collect();
    let k = segs[segs.len() / 2];
    let start = if k == 0 { 0.0 } else { sc.cum[k - 1] };
    start + sc.segs[k].secs * 0.5
}

fn near(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < tol)
}

/// The issue's three indexes and the back half's `B 180` form, as a
/// Face, on the work-turning A: every segment of each op carries the A
/// line through the WCS origin, the playhead turns the work by the
/// index angle and the tool stands upright on the carried tip.
#[test]
fn an_indexed_face_on_a_work_turning_rotary_turns_the_work_and_keeps_the_tool_upright() {
    // (a, b) of the op's tilt and the index the A turns, in degrees.
    let cases = [
        ("Upper", tilt(-18.1157841704796, 0.0), 18.1157841704796),
        ("Left", tilt(59.03624346792648, 0.0), 59.03624346792648),
        ("Under", tilt(0.0, 180.0), 180.0),
        ("Back", tilt(30.0, 180.0), 150.0),
    ];
    let state = doc(tormach, cases.iter().map(|(n, t, _)| (*n, face(Some(*t)))).collect());
    let sc = crate::egui_app::shell::sim_script(&state);
    for (name, t, index) in cases {
        let i = sc.ops.iter().position(|n| n == name).expect("op");
        assert!(
            sc.segs.iter().filter(|s| s.op == i).all(|s| s.work.is_some_and(|w| near(w.dir, [1.0, 0.0, 0.0], 1e-9) || near(w.dir, [-1.0, 0.0, 0.0], 1e-9))),
            "{name}: every segment carries the A line"
        );
        let at = mid_of(&sc, name);
        let Some(PlayTurn::Turned { work, angle }) = play_turn(&sc, at) else {
            panic!("{name}: the playhead turns the work, got {:?}", play_turn(&sc, at));
        };
        assert!(near(work.origin, [0.0; 3], 1e-9), "{name}: the line runs through the WCS origin: {:?}", work.origin);
        assert!((angle.abs().to_degrees() - index).abs() < 1e-6, "{name}: the work turns {index} deg, got {}", angle.to_degrees());
        // The op's tool axis, turned with the work, stands upright.
        let axis = t.frame().expect("a frame").axis;
        let stood = turn_point([0.0; 3], work.dir, axis, angle);
        assert!(near(stood, [0.0, 0.0, 1.0], 1e-9), "{name}: the turn stands the tilt upright: {stood:?}");
        // The marker (and the tool body that draws from it): the
        // carried tip, the spindle upright.
        let f = sc.at(at);
        let (tip, up) = crate::egui_app::shell::sim_marker_pose(&sc, at).expect("a pose");
        assert_eq!(up, [0.0, 0.0, 1.0], "{name}: the tool stays upright");
        assert!(near(tip, turn_point([0.0; 3], work.dir, [f.pos.x, f.pos.y, f.pos.z], angle), 1e-9), "{name}: the tip rides the turn");
        assert!(!crate::egui_app::shell::sim_place(&sc, at, camcraft_app::units::Unit::Millimeters).contains("NOT REACHABLE"), "{name}: no unreachable note");
    }
    // The scene shares the turn: the work view at the playhead is the
    // index turn.
    let mut state = state;
    let at = mid_of(&sc, "Left");
    state.sim_script_cache = Some((state.doc_version, Arc::new(sc)));
    state.sim = Some(Sim { t: at, playing: false, speed: 1.0 });
    let view = crate::work_turn::play_view(&state).expect("the scene turns the work");
    assert!((view.angle.abs().to_degrees() - 59.03624346792648).abs() < 1e-6, "scene turn {}", view.angle.to_degrees());
}

/// The same law for a tilted Pocket (the issue's second kind).
#[test]
fn an_indexed_pocket_on_a_work_turning_rotary_turns_the_work() {
    let state = doc(tormach, vec![("P", pocket(Some(tilt(-18.1157841704796, 0.0))))]);
    let sc = crate::egui_app::shell::sim_script(&state);
    let at = mid_of(&sc, "P");
    let Some(PlayTurn::Turned { angle, .. }) = play_turn(&sc, at) else {
        panic!("the pocket's playhead turns the work, got {:?}", play_turn(&sc, at));
    };
    assert!((angle.abs().to_degrees() - 18.1157841704796).abs() < 1e-6, "turn {}", angle.to_degrees());
    let (_, up) = crate::egui_app::shell::sim_marker_pose(&sc, at).expect("a pose");
    assert_eq!(up, [0.0, 0.0, 1.0], "the tool stays upright");
}

/// What must draw as before: a 3-axis op on the same machine carries
/// no turn, and on a head that tilts the TOOL (the shipped tilthead,
/// no `turns_part`) the indexed op keeps the tilted tool.
#[test]
fn a_three_axis_op_and_a_tool_tilting_head_draw_as_before() {
    let state = doc(tormach, vec![("Flat", face(None))]);
    let sc = crate::egui_app::shell::sim_script(&state);
    assert!(sc.segs.iter().all(|s| s.work.is_none()), "a 3-axis op carries no work turn");

    let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/tilthead.mch"))
        .expect("read tilthead");
    let head = parse_mch(&text).expect("the tilthead parses");
    assert!(head.axes.iter().all(|a| a.turns_part != Some(true)), "the head turns the tool");
    let t = tilt(-18.1157841704796, 0.0);
    let state = doc(|w| LoadMachine::new(w, "tilthead.mch".into(), Some(head)).expect("mount"), vec![("Tilted", face(Some(t)))]);
    let sc = crate::egui_app::shell::sim_script(&state);
    assert!(sc.segs.iter().all(|s| s.work.is_none()), "a tool-tilting head carries no work turn");
    let at = mid_of(&sc, "Tilted");
    let (_, axis) = crate::egui_app::shell::sim_marker_pose(&sc, at).expect("a pose");
    assert!(near(axis, t.frame().expect("frame").axis, 1e-9), "the tool tilts as before: {axis:?}");
}

/// The line is the one that stands the index upright, not the first
/// the machine states: with a work-turning C stated ahead of the A (a
/// table that also turns flat), an A index still turns about the A
/// line - the C line cannot stand it up, and reading it would name the
/// pose unreachable.
#[test]
fn an_index_turns_about_the_line_that_stands_it_upright_not_the_first_stated() {
    let tormach_c = |w: &flecs_ecs::prelude::World| {
        let text = camcraft_app::posting::builtin_machine_text(TORMACH).expect("shipped");
        let mut m = parse_mch(text).expect("parses");
        let mut c = m.axes.iter().find(|a| a.name == "A").expect("an A").clone();
        c.name = "C".into();
        c.axis = Some([0.0, 0.0, 1.0]);
        let at = m.axes.iter().position(|a| a.name == "A").expect("an A");
        m.axes.insert(at, c);
        LoadMachine::new(w, "tormach-c.mch".into(), Some(m)).expect("mount")
    };
    let state = doc(tormach_c, vec![("Left", face(Some(tilt(59.03624346792648, 0.0))))]);
    let lines = camcraft_app::rotary_stated::axis_lines_of(&state.world, None, None)
        .expect("stated lines")
        .expect("level or vertical lines");
    assert_eq!(lines.first().map(|(n, _)| n.as_str()), Some("C"), "the C is stated first");
    let sc = crate::egui_app::shell::sim_script(&state);
    let at = mid_of(&sc, "Left");
    let Some(PlayTurn::Turned { work, angle }) = play_turn(&sc, at) else {
        panic!("the A index turns the work, got {:?}", play_turn(&sc, at));
    };
    assert!(near(work.dir, [1.0, 0.0, 0.0], 1e-9) || near(work.dir, [-1.0, 0.0, 0.0], 1e-9), "the A line: {:?}", work.dir);
    assert!((angle.abs().to_degrees() - 59.03624346792648).abs() < 1e-6, "turn {}", angle.to_degrees());
}

/// Screenshot capture for the PR (run by hand, `#[ignore]`): the issue's
/// three indexes as Faces on the right-side microARC, paused mid-op at
/// each, rendered through the real `view_pass::encode` path and written
/// as `<index>.png` into the directory `CAMCRAFT_INDEXED_TURN_SHOTS`
/// names. The before and after heads run this same file, so the pixels
/// differ only by the code under review. The rig is `sim_turn_shots`'s.
#[ignore = "screenshot capture for #6865, run by hand with CAMCRAFT_INDEXED_TURN_SHOTS set"]
#[test]
fn the_indexed_playback_shots_capture_each_index() {
    use crate::viewport::{Camera, View3D};
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};

    let dir = std::env::var_os("CAMCRAFT_INDEXED_TURN_SHOTS")
        .map(std::path::PathBuf::from)
        .expect("CAMCRAFT_INDEXED_TURN_SHOTS names the output directory");
    let cases = [
        ("upper", tilt(-18.1157841704796, 0.0)),
        ("left", tilt(59.03624346792648, 0.0)),
        ("under", tilt(0.0, 180.0)),
    ];
    let mut state = doc(tormach, cases.iter().map(|(n, t)| (*n, face(Some(*t)))).collect());
    let sc = Arc::new(crate::egui_app::shell::sim_script(&state));
    let Some(gpu) = crate::headless_gpu::test_gpu("sim_indexed_turn_shots").unwrap_or_else(|e| panic!("{e}")) else {
        eprintln!("sim_indexed_turn_shots: no adapter - skipped");
        return;
    };
    let fmt = crate::egui_app::shell::VIEW3D_FORMAT;
    for (name, _) in cases {
        state.sim_script_cache = Some((state.doc_version, Arc::clone(&sc)));
        state.sim = Some(Sim { t: mid_of(&sc, name), playing: false, speed: 1.0 });
        // Seen from the front, above and to the side: the A line (X)
        // runs across the picture, so a turn of the part shows.
        state.cam = Camera::frame([0.0, 0.0, 10.0], 90.0).toward([0.35, -1.3, 0.75]);
        let mut view = View3D::new(&gpu.device, fmt, 1200, 760);
        let scene = crate::egui_app::world::collect(&state);
        view.set_document(&gpu.device, &gpu.queue, &scene.parts);
        view.set_overlay(&gpu.device, &gpu.queue, &scene.overlay.flat());
        let mut eye = Some(crate::trace::eye::StockEye::new(&gpu.device, fmt).expect("the stock eye builds"));
        for _ in 0..600 {
            let mut enc = gpu.device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("indexed-shots") });
            crate::egui_app::view_pass::encode(&mut state, &mut view, &mut eye, &gpu.device, &gpu.queue, &mut enc, 1.0);
            gpu.queue.submit([enc.finish()]);
            if state.field_view.as_ref().is_some_and(|r| r.is_ok()) {
                let mut enc = gpu.device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("indexed-shots-final") });
                crate::egui_app::view_pass::encode(&mut state, &mut view, &mut eye, &gpu.device, &gpu.queue, &mut enc, 1.0);
                gpu.queue.submit([enc.finish()]);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let (rgba, w, h) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        let mut png = Vec::new();
        PngEncoder::new_with_quality(&mut png, CompressionType::Best, FilterType::Adaptive)
            .write_image(img.as_raw(), img.width() as u32, img.height() as u32, image::ExtendedColorType::Rgba8)
            .expect("encode PNG");
        let out = dir.join(format!("{name}.png"));
        std::fs::write(&out, &png).unwrap_or_else(|e| panic!("write {}: {e}", out.display()));
        eprintln!("sim_indexed_turn_shots: wrote {}", out.display());
    }
}
