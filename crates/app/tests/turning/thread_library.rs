//! Thread library integration tests (#5564): pins `1/2-13 UNC` (ASME B1.1)
//! and `M20x2.5` (ISO 261 / ISO 724 / ISO 965-1) end-to-end through
//! `OpParams::apply_thread_library`, toolpath generation, verification,
//! lathe G76 posting, manual override, and `.camproj` roundtrip.
//!
//! Gate map: covers camcraft_tools::thread_library, camcraft_app::operation
//! (Threading params, stamp, generate), camcraft_app::project (thread_spec
//! roundtrip), and camcraft_app::posting (tormach-lathe G76 pitch/depth).
//! Lane shape: all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel,
    LoadMachine, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::Machine;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::post::{cnc, engine};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostOptions, ThreadingOutput};
use camcraft_app::thread_library::{compute_values, find_thread, ThreadSide, ThreadSpec};
use camcraft_app::tools::{catalog, Tool, ToolKind};
use camcraft_app::world::new_world;

const TAU: f64 = std::f64::consts::TAU;
const TORMACH_LATHE_CPS: &str = include_str!("../../../../assets/posts/tormach-lathe.cps");

fn revolve(meridian: &[(f64, f64)]) -> Mesh {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / 16.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut facets = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..16 {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                facets.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                facets.push(Triangle::new(a1, a2, b2));
            } else {
                facets.push(Triangle::new(a1, a2, b2));
                facets.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    Mesh::from_facets(facets)
}

/// A revolved V-grooved bar matching `major_r`, `pitch`, and `depth`
/// (with valleys starting at `z_lo` up to `z_hi`, capped at both ends).
fn threaded_bar(major_r: f64, pitch: f64, depth: f64, z_lo: f64, z_hi: f64) -> Mesh {
    let half = depth * (30.0_f64).to_radians().tan();
    let root = major_r - depth;
    let mut m = vec![(0.0, -16.0), (major_r, -16.0), (major_r, z_lo - half)];
    let mut c = z_lo;
    while c <= z_hi + 1e-9 {
        m.push((root, c));
        m.push((major_r, c + half));
        if c + pitch <= z_hi + 1e-9 {
            m.push((major_r, c + pitch - half));
        }
        c += pitch;
    }
    m.push((major_r, z_hi + half));
    m.push((0.0, z_hi + half));
    revolve(&m)
}

fn setup_lathe(mesh: Mesh, bar_dia: f64, stock_h: f64, tool_name: &str, tool: Tool) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let lathe = Machine {
        model: "TestBench lathe".into(),
        kind: Some("lathe".into()),
        ..Default::default()
    };
    history.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(lathe)).expect("lathe"));
    history.execute(
        &world,
        SetStock::new(
            &world,
            camcraft_app::stock::StockShape::Cylinder { diameter: bar_dia, height: stock_h },
            Location { pos: Point3::new(0.0, 0.0, -16.0), ..Default::default() },
        )
        .expect("stock"),
    );
    history.execute(&world, ImportModel::from_mesh("bar", mesh));
    history.execute(&world, AddTool::new(&world, tool_name, tool).expect("tool"));
    (world, history)
}

fn default_threading(clearance: f64, top: f64, bottom: f64) -> OpParams {
    OpParams::Threading {
        tolerance: 0.05,
        clearance_z: Height::fixed(clearance),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        pitch: 2.0,
        depth: 1.08,
        infeed: 0.4,
        feed: 120.0,
        plunge_feed: 40.0,
        infeed_plan: Default::default(),
        hand: camcraft_app::cl::ThreadHand::Right,
        thread_spec: None,
        picks: Default::default(),
    }
}

#[test]
fn unc_half_13_external_generates_and_posts_standard_pitch_and_depth() {
    let entry = find_thread("1/2-13 UNC").expect("1/2-13 UNC");
    let vals = compute_values(entry, ThreadSide::External, Some(60.0));
    let major_r = vals.major_diameter_mm * 0.5;
    let z_lo = 8.0;
    let z_hi = z_lo + 4.0 * vals.pitch_mm;
    let mesh = threaded_bar(major_r, vals.pitch_mm, vals.depth_mm, z_lo, z_hi);

    let insert = catalog()
        .into_iter()
        .find(|(n, _)| *n == "TD-1732-60")
        .map(|(_, t)| t)
        .expect("TD-1732-60");
    let stock_h = z_hi + vals.depth_mm * (30.0_f64).to_radians().tan() + 16.0;
    let (world, mut history) = setup_lathe(mesh, vals.major_diameter_mm, stock_h, "TD-1732-60", insert);

    // Start from default Threading params and select 1/2-13 UNC external (no manual pitch/depth).
    let mut params = default_threading(z_hi + 12.0, z_hi + 2.5, z_lo - 0.3);
    params
        .apply_thread_library("1/2-13 UNC", ThreadSide::External, Some(60.0))
        .expect("apply 1/2-13 UNC");
    history.execute(
        &world,
        CreateOperation::new(&world, "TH1", "TD-1732-60", SrcRef::Entity("bar".into()), params)
            .expect("create"),
    );
    history.execute(&world, GenerateOperation::new(&world, "TH1").expect("gen"));

    let entity = model::find_by_name(&world, "TH1").expect("TH1");
    assert_eq!(camcraft_app::operation::status_of(&world, &entity), OpStatus::Ok);
    let tp = model::toolpath_of(&world, &entity).expect("toolpath");
    assert!(tp.warnings.is_empty(), "expected clean verdict, got {:?}", tp.warnings);
    assert_eq!(tp.path.threads.len(), 1, "one ThreadCycle record");
    let rec = &tp.path.threads[0];
    assert!((rec.lead - 25.4 / 13.0).abs() < 1e-6, "lead = {:.6}", rec.lead);
    assert!((rec.height - vals.depth_mm).abs() < 1e-3, "height = {:.6}", rec.height);

    // Post through tormach-lathe (LinuxCNC G76) and verify pitch (P) and depth (K).
    let records = posting::stream_records(&world).expect("stream records");
    let g76 = PostOptions { threading: ThreadingOutput::G76Cycle, ..PostOptions::default() };
    let posted = engine::run_with(
        TORMACH_LATHE_CPS,
        &posting::machine_value(&world),
        &cnc::serialize(&records),
        &posting::options_value(g76),
    )
    .expect("tormach-lathe post runs");
    let g76_line = posted.program.lines().find(|l| l.contains("G76")).expect("G76 line in NC");
    // LinuxCNC/PathPilot G76 (G7 diameter mode): P<pitch_mm> ... K<full_depth_dia_mm> (= 2 * depth)
    assert!(
        g76_line.contains("P1.953846"),
        "G76 line should carry 1/2-13 UNC pitch (P1.953846): {g76_line}"
    );
    let expected_k = format!("K{:.3}", 2.0 * vals.depth_mm);
    assert!(
        g76_line.contains(&expected_k),
        "G76 line should carry 1/2-13 UNC diameter depth ({expected_k}): {g76_line}"
    );
}

#[test]
fn metric_m20x2_5_external_generates_and_roundtrips_with_manual_override() {
    let entry = find_thread("M20x2.5").expect("M20x2.5");
    let vals = compute_values(entry, ThreadSide::External, Some(60.0));
    let major_r = vals.major_diameter_mm * 0.5;
    let z_lo = 8.0;
    let z_hi = z_lo + 3.0 * vals.pitch_mm;
    let mesh = threaded_bar(major_r, vals.pitch_mm, vals.depth_mm, z_lo, z_hi);

    // 60 deg threading insert wide enough for 2.5 mm pitch (reach 1.905 mm > 1.534 mm).
    let mut insert = catalog()
        .into_iter()
        .find(|(n, _)| *n == "TD-1732-60")
        .map(|(_, t)| t)
        .expect("TD-1732-60");
    insert.kind = ToolKind::Thread;
    insert.width = 2.2;
    let stock_h = z_hi + vals.depth_mm * (30.0_f64).to_radians().tan() + 16.0;
    let (world, mut history) = setup_lathe(mesh, vals.major_diameter_mm, stock_h, "TD-2200-60", insert);

    let mut params = default_threading(z_hi + 12.0, z_hi + 2.5, z_lo - 0.3);
    params
        .apply_thread_library("M20x2.5", ThreadSide::External, Some(60.0))
        .expect("apply M20x2.5");
    history.execute(
        &world,
        CreateOperation::new(&world, "TH_M20", "TD-2200-60", SrcRef::Entity("bar".into()), params)
            .expect("create"),
    );
    history.execute(&world, GenerateOperation::new(&world, "TH_M20").expect("gen"));

    let entity = model::find_by_name(&world, "TH_M20").expect("TH_M20");
    assert_eq!(camcraft_app::operation::status_of(&world, &entity), OpStatus::Ok);
    let tp = model::toolpath_of(&world, &entity).expect("toolpath");
    assert!(tp.warnings.is_empty(), "expected clean verdict, got {:?}", tp.warnings);
    let rec = &tp.path.threads[0];
    assert!((rec.lead - 2.5).abs() < 1e-6, "lead = {:.6}", rec.lead);
    assert!((rec.height - vals.depth_mm).abs() < 1e-3, "height = {:.6}", rec.height);

    // Operator overrides depth after selecting from the library, then saves & reloads.
    let mut edited = model::operation_of(&world, &entity).expect("op").params;
    if let OpParams::Threading { depth, .. } = &mut edited {
        *depth = 1.55;
    }
    history.execute(
        &world,
        EditOperationParams::new(&world, "TH_M20", edited).expect("edit"),
    );
    let file = std::env::temp_dir().join(format!("camcraft-thread-lib-{}.camproj", std::process::id()));
    camcraft_app::project::save(&world, &file).expect("save");
    let loaded = new_world();
    camcraft_app::project::load(&loaded, &file).expect("load");
    let _ = std::fs::remove_file(&file);

    let le = model::find_by_name(&loaded, "TH_M20").expect("loaded op");
    let lo = model::operation_of(&loaded, &le).expect("op");
    let OpParams::Threading { pitch, depth, thread_spec, .. } = lo.params else {
        panic!("expected Threading");
    };
    assert!((pitch - 2.5).abs() < 1e-9);
    assert!((depth - 1.55).abs() < 1e-9, "manual override survives roundtrip");
    let spec = thread_spec.expect("thread_spec survives roundtrip");
    assert_eq!(spec.designation, "M20x2.5");
    assert_eq!(spec.side, ThreadSide::External);
    assert!((spec.major_diameter - vals.major_diameter_mm).abs() < 1e-6);
    assert!((spec.minor_diameter - vals.minor_diameter_mm).abs() < 1e-6);
}

/// Every door refuses a stored thread that is not usable: create, edit and
/// project open. The edit leaves the operation as it was.
#[test]
fn a_bad_thread_spec_is_refused_at_create_edit_and_open() {
    let mesh = threaded_bar(6.0, 2.0, 1.08, 8.0, 14.0);
    let insert = catalog()
        .into_iter()
        .find(|(n, _)| *n == "TD-1732-60")
        .map(|(_, t)| t)
        .expect("TD-1732-60");
    let (world, mut history) = setup_lathe(mesh, 12.0, 32.0, "TD-1732-60", insert);
    let mut good = default_threading(24.0, 14.3, 7.7);
    good.apply_thread_library("M12x1.75", ThreadSide::External, Some(60.0)).expect("M12x1.75");

    type Spoil = fn(&mut ThreadSpec);
    let bad: [(&str, Spoil); 5] = [
        ("empty name", |s| s.designation.clear()),
        ("unknown name", |s| s.designation = "M12x1.9".into()),
        ("minor over major", |s| s.minor_diameter = s.major_diameter + 1.0),
        ("zero minor", |s| s.minor_diameter = 0.0),
        ("NaN major", |s| s.major_diameter = f64::NAN),
    ];
    let spoiled = |spoil: Spoil| {
        let mut p = good.clone();
        let OpParams::Threading { thread_spec: Some(spec), .. } = &mut p else {
            panic!("a Threading operation with a library thread");
        };
        spoil(spec);
        p
    };
    for (what, spoil) in bad {
        let src = SrcRef::Entity("bar".into());
        let made = CreateOperation::new(&world, "TH_BAD", "TD-1732-60", src, spoiled(spoil));
        assert!(made.is_err(), "create: {what}");
    }
    history.execute(
        &world,
        CreateOperation::new(&world, "TH", "TD-1732-60", SrcRef::Entity("bar".into()), good.clone())
            .expect("the good thread creates"),
    );
    for (what, spoil) in bad {
        assert!(EditOperationParams::new(&world, "TH", spoiled(spoil)).is_err(), "edit: {what}");
    }

    let file = std::env::temp_dir().join(format!("camcraft-thread-bad-{}.camproj", std::process::id()));
    camcraft_app::project::save(&world, &file).expect("save");
    camcraft_app::project::load(&new_world(), &file).expect("the good file opens");
    let text = std::fs::read_to_string(&file).expect("read");
    assert!(text.contains("M12x1.75"), "the file names the thread");
    std::fs::write(&file, text.replace("M12x1.75", "M12x1.9")).expect("write");
    let opened = camcraft_app::project::load(&new_world(), &file);
    let _ = std::fs::remove_file(&file);
    let why = opened.expect_err("an unknown thread on file is refused").to_string();
    assert!(why.contains("not usable") && why.contains("'TH'"), "{why}");
}

/// The two refusals of `apply_thread_library`; each leaves the operation as
/// it was.
#[test]
fn apply_thread_library_refuses_an_unknown_thread_and_a_different_kind() {
    let before = default_threading(24.0, 14.3, 7.7);
    let mut params = before.clone();
    let why = params
        .apply_thread_library("M12x1.9", ThreadSide::External, None)
        .expect_err("not in the library");
    assert!(why.contains("M12x1.9"), "{why}");
    assert_eq!(params, before);

    let before = camcraft_app::operation::seed_params(0);
    assert!(!matches!(before, OpParams::Threading { .. }));
    let mut other = before.clone();
    let why = other
        .apply_thread_library("M12x1.75", ThreadSide::External, None)
        .expect_err("not a Threading operation");
    assert!(why.contains("only to Threading"), "{why}");
    assert_eq!(other, before);
}

#[test]
fn default_manual_threading_omits_thread_spec_in_project_file() {
    let mesh = threaded_bar(6.0, 2.0, 1.08, 8.0, 14.0);
    let insert = catalog()
        .into_iter()
        .find(|(n, _)| *n == "TD-1732-60")
        .map(|(_, t)| t)
        .expect("TD-1732-60");
    let (world, mut history) = setup_lathe(mesh, 12.0, 32.0, "TD-1732-60", insert);
    let params = default_threading(24.0, 14.3, 7.7);
    history.execute(
        &world,
        CreateOperation::new(&world, "TH_MANUAL", "TD-1732-60", SrcRef::Entity("bar".into()), params)
            .expect("create"),
    );
    let file = std::env::temp_dir().join(format!("camcraft-thread-manual-{}.camproj", std::process::id()));
    camcraft_app::project::save(&world, &file).expect("save");
    let text = std::fs::read_to_string(&file).expect("read");
    let _ = std::fs::remove_file(&file);
    assert!(!text.contains("thread_spec"), "manual threading omits thread_spec key");
}
