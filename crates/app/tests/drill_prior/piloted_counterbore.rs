//! #4990: a counterbore with a pilot cuts a stepped hole. The stated
//! depth is the cutting face's; the tip runs one pilot length deeper, in
//! the bore a drill cut ahead. The program generates, passes the
//! verifier, simulates with the stepped shape, posts, and the posted
//! program simulates from NC code. A pilot wider
//! than the hole, a pilot below a blind hole's floor and a hole with no
//! pilot bore ahead are refused by name.
//!
//! Gate map (#4990): covers camcraft_motion::drilling (cycle, pilot),
//! camcraft_sim::verify (probe: the pilot atom; nc_rapids: the NC cut), camcraft_app::operation
//! (bore_ahead, generate), camcraft_app::stock_sim (plan: the pilot pass),
//! camcraft_app::nc_sim (the stepped cutter read back from the posted
//! G-code), and the posted golden nc/counterbore_piloted.nc.
//!
//! Provenance: our own fixtures (common::solid_part); counterboring
//! practice of machining handbooks (the pilot guides in the drilled hole
//! and does not cut), RS-274/NGC G82. No vendor material.
//!
//! A submodule of the `drill_prior` suite (#3187).

use crate::common::solid_part::{cap, circle, rect, walls};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::cl::{CycleKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::post::{cnc, engine};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

const DRILL: &str = "DR-0600";
const PILOTED: &str = "CB-1100-P";
/// The counterbore: 11 mm, with a 6 mm x 3 mm pilot.
const PILOT_LEN: f64 = 3.0;
/// The cutting face's depth: the ring floor of the stepped hole.
const FACE: f64 = 6.0;

fn tool(base: &str, patch: Value) -> camcraft_app::tools::Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == base).map(|(_, t)| t).expect("catalog");
    let mut d = project::tool_to_json(&t);
    if let (Value::Object(o), Value::Object(p)) = (&mut d, patch) {
        o.extend(p);
    }
    project::tool_from_json(&d).expect("the tool reads from its file words")
}

/// A 40 x 40 plate, z 0..10: a dia. 11 counterbore down to `FACE` over a
/// dia. 6 hole down to `floor` (0 = through). The wide wall has 96 flats:
/// its sagitta (0.003 mm) is inside the NC simulation's tolerance, which
/// reads no declared hole wall.
fn stepped_plate(floor: f64) -> Vec<Triangle> {
    let (o, wide, narrow) = (rect(-20.0, -20.0, 20.0, 20.0), circle((0.0, 0.0), 5.5, 96), circle((0.0, 0.0), 3.0, 48));
    let mut f = Vec::new();
    walls(&o, 0.0, 10.0, true, &mut f);
    cap(&o, Some(&wide), 10.0, true, &mut f);
    walls(&wide, FACE, 10.0, false, &mut f);
    cap(&wide, Some(&narrow), FACE, true, &mut f);
    walls(&narrow, floor, FACE, false, &mut f);
    if floor > 0.0 {
        cap(&narrow, None, floor, true, &mut f);
        cap(&o, None, 0.0, false, &mut f);
    } else {
        cap(&o, Some(&narrow), 0.0, false, &mut f);
    }
    f
}

fn world(floor: f64) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(stepped_plate(floor))));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, Default::default()).expect("stock"),
    );
    let piloted = tool(
        "EM-1000-4FL",
        json!({ "kind": "counterbore", "diameter": 11.0, "tip_diameter": 6.0, "width": PILOT_LEN }),
    );
    h.execute(&world, AddTool::new(&world, PILOTED, piloted).expect("a sane piloted counterbore"));
    h.execute(&world, AddTool::new(&world, DRILL, tool(DRILL, json!({}))).expect("drill"));
    (world, h)
}

fn hole(radius: f64, floor_z: f64) -> Hole {
    Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: 10.0, floor_z, through: floor_z == 0.0, stepped: true }
}

fn op(hole: Hole, bottom_z: Option<f64>, dwell: f64) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: bottom_z.map(Height::fixed),
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    }
}

fn generate(world: &World, h: &mut History, name: &str, tool: &str, p: OpParams) -> Result<Toolpath, String> {
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("plate".into()), p).map_err(|e| e.to_string())?);
    h.execute(world, GenerateOperation::new(world, name).map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, name).expect("op");
    match camcraft_app::operation::status_of(world, &e) {
        OpStatus::Ok => Ok(model::toolpath_of(world, &e).expect("cached path").path),
        other => Err(format!("{other:?}: {:?}", camcraft_app::operation::failure_of(world, &e))),
    }
}

/// The drill ahead: the dia. 6 bore, through.
fn drill_ahead(world: &World, h: &mut History, floor: f64) {
    generate(world, h, "DRILL", DRILL, op(Hole { stepped: false, ..hole(3.0, floor) }, None, 0.0)).expect("the bore drills");
}

/// The simulated top over a ring of radii `lo..hi` about the hole's axis.
fn sim_top(world: &World, lo: f64, hi: f64) -> f64 {
    let sim = camcraft_app::stock_sim::simulate_document(world).expect("the program simulates");
    sim.surface
        .verts
        .iter()
        .filter(|v| (lo..hi).contains(&v.x.hypot(v.y)))
        .map(|v| v.z)
        .fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn a_piloted_counterbore_cuts_its_face_to_the_stated_depth_and_simulates_stepped() {
    let (world, mut h) = world(0.0);
    drill_ahead(&world, &mut h, 0.0);
    let t = generate(&world, &mut h, "CBORE", PILOTED, op(hole(3.0, 0.0), Some(FACE), 0.5)).expect("the counterbore cuts");
    assert_eq!(t.cycles.len(), 1);
    let c = t.cycles[0];
    assert_eq!(c.kind, CycleKind::Drill, "one plunge with the dwell");
    assert_eq!((c.bottom_z, c.dwell), (FACE - PILOT_LEN, 0.5), "the tip runs one pilot length below the face");
    let deepest = t.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert_eq!(deepest, FACE - PILOT_LEN, "the chain's tip agrees with the cycle");
    // The face cuts the ring to its depth, not a pilot length deeper.
    let ring = sim_top(&world, 3.6, 5.0);
    assert!((ring - FACE).abs() < 0.2, "the simulated ring floor is at the face depth: {ring}");
    camcraft_app::stock_play::PlaySeed::gather(&world, false, 4096.0).expect("the stepped cutter plays back");
    // The post: one G82 to the tip, with its dwell (Fanuc, built-in VMC).
    let program = posted(&world);
    assert!(program.lines().any(|l| l.starts_with("G82") && l.contains("Z3.")), "{program}");
    crate::common::write_golden("nc/counterbore_piloted.nc", &program);
}

/// The document's program through the Fanuc post on the built-in VMC.
fn posted(world: &World) -> String {
    let records = posting::stream_records(world).expect("the program dumps to records");
    let machine = serde_json::from_str(include_str!("../../../../assets/machines/3axis-vmc.mch")).expect("built-in VMC");
    let out = engine::run(include_str!("../../../../assets/posts/fanuc.cps"), &machine, &cnc::serialize(&records))
        .expect("the program posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

#[test]
fn the_posted_program_simulates_from_nc_with_the_stepped_cutter() {
    // The posted G-code, read back: the NC simulation sweeps the pilot at
    // the G82's Z and the cutting face one pilot length above it, so the
    // stepped hole is cut to the model - nothing left, nothing gouged -
    // and no rapid meets stock or part.
    let (world, mut h) = world(0.0);
    drill_ahead(&world, &mut h, 0.0);
    generate(&world, &mut h, "CBORE", PILOTED, op(hole(3.0, 0.0), Some(FACE), 0.5)).expect("the counterbore cuts");
    let program = posted(&world);
    let mut parse = camcraft_gcode::ParseOptions::default();
    let home = camcraft_app::geometry::Point3::new(0.0, 0.0, 40.0);
    parse.dialect.initial_position = home;
    // The program ends at G28; the reference stands above the work, in a
    // machine frame on the work offset.
    parse.references = camcraft_gcode::ReferencePositions { g28: Some(home), g53_origin: Some(camcraft_app::geometry::Point3::new(0.0, 0.0, 0.0)), ..Default::default() };
    let opts = camcraft_app::nc_sim::NcSimOptions { initial_position_known: true, ..Default::default() };
    let report = camcraft_app::nc_sim::simulate_nc_text(&world, &program, &parse, &opts).expect("the NC program simulates");
    assert!(report.findings.is_empty(), "{:?}", report.findings);
    let dev = report.deviation.as_ref().expect("judged against the plate");
    assert!(dev.max_gouge <= report.tol, "the face stops at its depth: gouge {} at {:?}", dev.max_gouge, dev.max_gouge_at);
    assert!(dev.max_rest <= report.tol, "the face opens the ring: rest {} at {:?}", dev.max_rest, dev.max_rest_at);
    let parsed = camcraft_gcode::parse_with(&program, &parse).expect("the posted program parses");
    camcraft_app::nc_sim::play_seed(&world, &parsed, &opts, 4096.0).expect("the NC program plays back stepped");
}

#[test]
fn a_pilot_wider_than_the_hole_is_refused_by_name() {
    let (world, mut h) = world(0.0);
    drill_ahead(&world, &mut h, 0.0);
    let err = generate(&world, &mut h, "CBORE", PILOTED, op(hole(2.5, 0.0), Some(FACE), 0.0)).expect_err("refused");
    assert!(err.contains("pilot dia. 6") && err.contains("will not enter the dia. 5 hole"), "{err}");
}

#[test]
fn a_counterbore_whose_pilot_passes_a_blind_floor_is_refused_by_name() {
    // The bore stops at z 4; the face at 6 puts the pilot's tip at 3.
    let (world, mut h) = world(4.0);
    drill_ahead(&world, &mut h, 4.0);
    let err = generate(&world, &mut h, "CBORE", PILOTED, op(hole(3.0, 4.0), Some(FACE), 0.0)).expect_err("refused");
    assert!(err.contains("too deep for its hole") && err.contains("below the hole's floor"), "{err}");
}

#[test]
fn a_hole_with_no_pilot_bore_ahead_is_refused_by_name() {
    let (world, mut h) = world(0.0);
    let err = generate(&world, &mut h, "CBORE", PILOTED, op(hole(3.0, 0.0), Some(FACE), 0.0)).expect_err("refused");
    assert!(err.contains("no pilot bore ahead") && err.contains("does not cut"), "{err}");
}

#[test]
fn the_verifier_reads_the_pilot_below_the_cutting_face() {
    let tool = tool("EM-1000-4FL", json!({ "kind": "counterbore", "diameter": 11.0, "tip_diameter": 6.0, "width": 3.0 }));
    let ring = camcraft_tools::hole_kinds::pilot(&tool);
    assert_eq!(ring, Some((3.0, 3.0)), "the pilot the cycle and the verifier read");
    let c = camcraft_app::verify::Cutter::of(&tool);
    assert_eq!(c.tip_height(), 3.0, "the full radius starts at the cutting face");
    assert_eq!((c.lift_at(2.9), c.lift_at(4.0)), (0.0, 3.0), "the pilot below, the face above it");
}
