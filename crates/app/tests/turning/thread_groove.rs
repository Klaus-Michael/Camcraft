//! App-level tests for Lathe Threading with a Groove tool (#5566):
//! helical oil grooves (3 mm blade, 20 mm lead, single- and multi-start),
//! one non-blocking warning ("a Groove tool runs a thread pattern"),
//! posting (G32 and G76), and full gouge/collision safety gates.
//!
//! Gate map: covers camcraft_app::operation::tool_law (`THREAD_INSERT`),
//! camcraft_app::operation::tool_gate (`fitting_tools`),
//! camcraft_app::commands::operation::gates (`infeed_plan_gate`),
//! camcraft_app::operation::generate (Groove arm + `GrooveThreadPattern`),
//! camcraft_app::posting (post gate allowing advisory warning and
//! blocking real gouges).

use flecs_ecs::prelude::World;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost,
    SetPostOptions, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{Coolant, Machine};
use camcraft_app::model;
use camcraft_app::operation::{tool_gate, Height, OpParams, OpStatus, OpType, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostOptions, PostRef, ThreadingOutput};
use camcraft_app::tools::{catalog, Tool, ToolKind};
use camcraft_app::turning::{InfeedMethod, ThreadInfeed};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TAU: f64 = std::f64::consts::TAU;
const MAJOR: f64 = 20.0;
const DEPTH: f64 = 1.5;

fn catalog_tool(name: &str) -> Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog entry")
}

fn add_tool(world: &World, history: &mut History, name: &str) {
    history.execute(world, AddTool::new(world, name, catalog_tool(name)).expect("tool"));
}

fn revolve(meridian: &[(f64, f64)]) -> Mesh {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / 24.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut facets = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..24 {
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

fn oil_groove_bar(width: f64, centers: &[f64], end_z: f64) -> Mesh {
    let half = width * 0.5;
    let root = MAJOR - DEPTH;
    let mut m = vec![(0.0, -20.0), (MAJOR, -20.0)];
    for &c in centers {
        m.push((MAJOR, c - half));
        m.push((root, c - half));
        m.push((root, c + half));
        m.push((MAJOR, c + half));
    }
    m.push((MAJOR, end_z));
    m.push((0.0, end_z));
    revolve(&m)
}

fn lathe_world(mesh: Mesh, stock_height: f64) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let lathe = Machine {
        model: "Test Lathe".into(),
        vendor: "Camcraft Testbench".into(),
        kind: Some("lathe".into()),
        spindle_min: Some(25.0),
        spindle_max: Some(12000.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    };
    history.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(lathe)).expect("lathe"));
    history.execute(
        &world,
        SetStock::new(
            &world,
            camcraft_app::stock::StockShape::Cylinder { diameter: MAJOR * 2.0, height: stock_height },
            Location { pos: Point3::new(0.0, 0.0, -20.0), ..Location::default() },
        )
        .expect("stock"),
    );
    add_tool(&world, &mut history, "GT-0300");
    history.execute(&world, ImportModel::from_mesh("shaft", mesh));
    history.execute(&world, SelectPost::new(&world, PostRef::Named("Fanuc Lathe".into())).expect("lathe post"));
    (world, history)
}

fn thread_params(pitch: f64, top_z: f64, bottom_z: f64, infeed_plan: ThreadInfeed) -> OpParams {
    OpParams::Threading {
        tolerance: 0.05,
        clearance_z: Height::fixed(top_z + 10.0),
        top_z: Height::fixed(top_z),
        bottom_z: Height::fixed(bottom_z),
        pitch,
        depth: DEPTH,
        infeed: 0.5,
        feed: 120.0,
        plunge_feed: 60.0,
        infeed_plan,
        hand: ThreadHand::Right,
        thread_spec: None,
        picks: Default::default(),
    }
}

fn post_to_string(world: &World, tag: &str) -> Result<String, String> {
    let path = std::env::temp_dir().join(format!("camcraft-5566-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let res = posting::post_setup(world, &path);
    match res {
        Ok(_) => {
            let text = std::fs::read_to_string(&path).expect("written");
            let _ = std::fs::remove_file(&path);
            Ok(text)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            Err(e.to_string())
        }
    }
}

#[test]
fn groove_tool_oil_groove_generates_warns_once_and_posts() {
    // 3 mm Groove tool (GT-0300), 20 mm lead, grooves at z = 10, 30, 50;
    // end face at z = 55 so a start at z = 70 enters in free air for G76.
    let (world, mut history) = lathe_world(oil_groove_bar(3.0, &[10.0, 30.0, 50.0], 55.0), 75.0);
    let params = thread_params(20.0, 70.0, 5.0, ThreadInfeed::default());
    history.execute(
        &world,
        CreateOperation::new(&world, "OG1", "GT-0300", SrcRef::Entity("shaft".into()), params)
            .expect("Threading accepts Groove tool"),
    );
    history.execute(&world, GenerateOperation::new(&world, "OG1").expect("generate"));
    let ent = model::find_by_name(&world, "OG1").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &ent), OpStatus::Ok);
    let cached = model::toolpath_of(&world, &ent).expect("cached");
    assert_eq!(cached.warnings.len(), 1, "one advisory warning only: {:?}", cached.warnings);
    assert!(matches!(cached.warnings[0], Warning::GrooveThreadPattern { .. }), "{:?}", cached.warnings);
    assert!(!cached.warnings[0].blocks_post(), "groove warning must not block the post");
    assert!(
        cached.warnings[0].to_string().contains("a Groove tool runs a thread pattern"),
        "{}",
        cached.warnings[0]
    );
    assert_eq!(cached.path.threads.len(), 1);
    assert!((cached.path.threads[0].lead - 20.0).abs() < 1e-6);

    // G32 passes post cleanly through the post gate.
    let g32 = post_to_string(&world, "g32").expect("G32 post succeeds with advisory warning");
    assert!(g32.contains("G32 ") && g32.contains("F20."), "G32 with 20 mm lead: {g32}");

    // G76 cycle also posts cleanly through the post gate.
    history.execute(
        &world,
        SetPostOptions::new(&world, PostOptions { threading: ThreadingOutput::G76Cycle, ..Default::default() })
            .expect("G76"),
    );
    let g76 = post_to_string(&world, "g76").expect("G76 post succeeds with advisory warning");
    assert!(g76.contains("G76 ") && g76.contains("F20."), "G76 with 20 mm lead: {g76}");
}

#[test]
fn multi_start_groove_oil_groove_generates_warns_once_and_posts() {
    // 2-start oil groove, 10 mm pitch = 20 mm lead, grooves at z = 10, 20, 30, 40.
    let (world, mut history) = lathe_world(oil_groove_bar(3.0, &[10.0, 20.0, 30.0, 40.0], 45.0), 65.0);
    let plan = ThreadInfeed { starts: 2, ..ThreadInfeed::default() };
    let params = thread_params(10.0, 45.0, 5.0, plan);
    history.execute(
        &world,
        CreateOperation::new(&world, "OG2", "GT-0300", SrcRef::Entity("shaft".into()), params)
            .expect("multi-start Groove Threading accepted"),
    );
    history.execute(&world, GenerateOperation::new(&world, "OG2").expect("generate"));
    let ent = model::find_by_name(&world, "OG2").expect("op");
    let cached = model::toolpath_of(&world, &ent).expect("cached");
    assert_eq!(cached.warnings.len(), 1, "one advisory warning: {:?}", cached.warnings);
    assert!(matches!(cached.warnings[0], Warning::GrooveThreadPattern { .. }));
    assert_eq!(cached.path.threads.len(), 2, "two starts");
    assert!(cached.path.threads.iter().all(|t| (t.lead - 20.0).abs() < 1e-6));

    let g32 = post_to_string(&world, "multi").expect("multi-start G32 posts cleanly");
    assert!(g32.contains("G32 ") && g32.contains("F20."), "{g32}");
}

#[test]
fn groove_tool_gouge_still_blocks_the_post() {
    // 3 mm Groove tool run on a 1.5 mm wide groove must gouge and block the post.
    let (world, mut history) = lathe_world(oil_groove_bar(1.5, &[10.0, 30.0, 50.0], 55.0), 75.0);
    let params = thread_params(20.0, 55.0, 5.0, ThreadInfeed::default());
    history.execute(
        &world,
        CreateOperation::new(&world, "BAD", "GT-0300", SrcRef::Entity("shaft".into()), params).expect("create"),
    );
    history.execute(&world, GenerateOperation::new(&world, "BAD").expect("generate"));
    let ent = model::find_by_name(&world, "BAD").expect("op");
    let cached = model::toolpath_of(&world, &ent).expect("cached");
    assert!(
        cached.warnings.iter().any(|w| matches!(w, Warning::Envelope { gouge_mm, .. } if *gouge_mm > 1.0)),
        "gouge must be reported: {:?}",
        cached.warnings
    );
    assert!(
        cached.warnings.iter().any(Warning::blocks_post),
        "gouge must block post: {:?}",
        cached.warnings
    );
    let err = post_to_string(&world, "gouge").expect_err("unsafe groove gouge must block the post");
    assert!(err.contains("BAD"), "refusal names the unsafe op: {err}");
}

#[test]
fn groove_tool_flank_infeed_refused_at_creation() {
    let (world, _history) = lathe_world(oil_groove_bar(3.0, &[10.0, 30.0, 50.0], 55.0), 75.0);
    let flank = ThreadInfeed { method: InfeedMethod::Flank, flank_angle: 29.5, ..ThreadInfeed::default() };
    let params = thread_params(20.0, 55.0, 5.0, flank);
    let Err(err) = CreateOperation::new(&world, "OG_FLANK", "GT-0300", SrcRef::Entity("shaft".into()), params) else {
        panic!("flank infeed must be refused for Groove tool");
    };
    let msg = err.to_string();
    assert!(msg.contains("radial infeed"), "{msg}");
}

#[test]
fn fitting_tools_prefers_thread_insert_over_groove_blade() {
    let (world, mut history) = lathe_world(oil_groove_bar(3.0, &[10.0, 30.0, 50.0], 55.0), 75.0);
    add_tool(&world, &mut history, "TD-1732-60");
    let mut z_groove = catalog_tool("GT-0300");
    z_groove.kind = ToolKind::Groove;
    history.execute(&world, AddTool::new(&world, "ZZ-GROOVE", z_groove).expect("zz groove"));
    let fit = tool_gate::fitting_tools(&world, OpType::Threading.info());
    assert_eq!(fit.last().map(String::as_str), Some("TD-1732-60"), "quick-add prefers thread insert: {fit:?}");
}
