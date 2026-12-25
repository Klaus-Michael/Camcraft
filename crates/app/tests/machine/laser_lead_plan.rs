//! #5107: the sheet lead plan on the Laser Profile through the commands:
//! the plan generates in the laser's voice (the lead styles, the corner
//! start, a lead override, the cut sequence), the edge start reads the
//! stock outline as the plate, the command door refuses a bad plan by
//! name against the mounted head's kerf, the stamp digests the plan, and
//! the project file keeps it on the plasma profile's keys.
//! Provenance: our own tests over our own fixtures; the rules they pin
//! are cited in `crates/motion/src/sheet/lead_plan.rs`.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{LaserOp, OpParams, SrcRef};
use camcraft_app::waterjet::{ContourLead, LeadPlan, LeadStyle};
use camcraft_app::world::new_world;

use super::laser_profile::{cut, laser_op, path, HEAD};

fn laser_doc() -> (World, History) {
    use camcraft_app::commands::{AddTool, LoadMachine, SetStock};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    let world = new_world();
    let mut h = History::default();
    let m = camcraft_app::machine::parse_mch(super::laser_profile::LASER).expect("valid laser");
    h.execute(&world, LoadMachine::new(&world, "laser.mch".into(), Some(m)).expect("mounts"));
    h.execute(&world, AddTool::new(&world, HEAD, camcraft_tools::laser::laser_tool(0.2)).expect("laser head"));
    h.execute(&world, ImportModel::from_mesh("plate", super::laser_profile::holed_plate()));
    h.execute(&world, ImportModel::from_mesh("solid", solid_plate()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 3.0 }, Location::default()).expect("stock"));
    (world, h)
}

/// A solid 30 x 30 x 3 mm plate.
fn solid_plate() -> Mesh {
    let ring = |z: f64| [Point3::new(-15.0, -15.0, z), Point3::new(15.0, -15.0, z), Point3::new(15.0, 15.0, z), Point3::new(-15.0, 15.0, z)];
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let (lo, hi) = (ring(0.0), ring(3.0));
    let mut facets = Vec::new();
    facets.extend(quad(hi[0], hi[1], hi[2], hi[3]));
    facets.extend(quad(lo[0], lo[3], lo[2], lo[1]));
    for i in 0..4 {
        let j = (i + 1) % 4;
        facets.extend(quad(lo[i], lo[j], hi[j], hi[i]));
    }
    Mesh::from_facets(facets)
}

fn plan() -> LeadPlan {
    let own = ContourLead { contour: 2, style_in: Some(LeadStyle::Perpendicular), lead_in: Some(1.0), ..Default::default() };
    LeadPlan { style_in: LeadStyle::Tangent, style_out: LeadStyle::Angled(45.0), corner_start: true, contours: vec![own], order: vec![2, 1], ..Default::default() }
}

fn noted(notes: &[String], words: &str) -> bool {
    notes.iter().any(|n| n.starts_with("laser: ") && n.contains(words))
}

#[test]
fn the_lead_plan_generates_in_the_lasers_voice_and_round_trips_the_project_file() {
    let (world, mut h) = laser_doc();
    let op = LaserOp { leads: plan(), ..laser_op() };
    cut(&world, &mut h, OpParams::LaserProfile(op.clone()));
    let notes = path(&world).notes;
    assert!(noted(&notes, "starts at its outside corner"), "{notes:?}");
    assert!(noted(&notes, "the contours are cut in the operation's own sequence"), "{notes:?}");
    let file = std::env::temp_dir().join(format!("camcraft_laser_leads_5107_{}.ccam", std::process::id()));
    camcraft_app::project::save(&world, &file).expect("save");
    let first = std::fs::read_to_string(&file).expect("read");
    for key in ["\"lead_in_style\": \"tangent\"", "\"angled\": 45.0", "\"corner_start\": true", "\"contour_leads\"", "\"cut_sequence\""] {
        assert!(first.contains(key), "the file keeps {key}");
    }
    let again = new_world();
    camcraft_app::project::load(&again, &file).expect("load");
    let e = model::find_by_name(&again, "Laser1").expect("op");
    assert_eq!(model::operation_of(&again, &e).map(|o| o.params), Some(OpParams::LaserProfile(op)));
    camcraft_app::project::save(&again, &file).expect("resave");
    let second = std::fs::read_to_string(&file).expect("reread");
    let _ = std::fs::remove_file(&file);
    assert_eq!(first, second, "byte-identical");
    // A file with no plan key (each file from before the plan) loads
    // the default plan.
    let (plain_world, mut plain_h) = laser_doc();
    cut(&plain_world, &mut plain_h, OpParams::LaserProfile(laser_op()));
    let plain = std::env::temp_dir().join(format!("camcraft_laser_leads_5107_plain_{}.ccam", std::process::id()));
    camcraft_app::project::save(&plain_world, &plain).expect("save");
    let text = std::fs::read_to_string(&plain).expect("read");
    let loaded = new_world();
    camcraft_app::project::load(&loaded, &plain).expect("load");
    let _ = std::fs::remove_file(&plain);
    for key in ["lead_in_style", "lead_out_style", "corner_start", "edge_start", "contour_leads", "cut_sequence"] {
        assert!(!text.contains(&format!("\"{key}\"")), "a default plan writes no {key}");
    }
    let e = model::find_by_name(&loaded, "Laser1").expect("op");
    let Some(OpParams::LaserProfile(p)) = model::operation_of(&loaded, &e).map(|o| o.params) else { panic!("a laser op") };
    assert!(p.leads.is_default(), "{:?}", p.leads);
}

#[test]
fn an_edge_start_reads_the_stock_outline_and_a_hole_is_refused_by_name() {
    let (world, mut h) = laser_doc();
    let edge = LaserOp { leads: LeadPlan { edge_start: true, ..Default::default() }, ..laser_op() };
    h.execute(&world, CreateOperation::new(&world, "Laser1", HEAD, SrcRef::Entity("solid".into()), OpParams::LaserProfile(edge.clone())).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Laser1").expect("generates"));
    let notes = path(&world).notes;
    assert!(noted(&notes, "starts off the plate edge") && noted(&notes, "a straight lead-in of"), "{notes:?}");
    // The holed plate's hole cannot be reached from the edge.
    h.execute(&world, CreateOperation::new(&world, "Laser2", HEAD, SrcRef::Entity("plate".into()), OpParams::LaserProfile(edge)).expect("op"));
    let why = format!("{:?}", GenerateOperation::new(&world, "Laser2").err().expect("refused"));
    assert!(why.contains("laser profile: contour C0 is a hole - an edge start cannot reach it"), "{why}");
}

#[test]
fn the_command_door_refuses_a_bad_plan_by_name_and_the_stamp_digests_the_plan() {
    let (world, mut h) = laser_doc();
    cut(&world, &mut h, OpParams::LaserProfile(laser_op()));
    let bad = LaserOp { leads: LeadPlan { style_in: LeadStyle::Angled(0.0), ..Default::default() }, ..laser_op() };
    let why = format!("{:?}", EditOperationParams::new(&world, "Laser1", OpParams::LaserProfile(bad.clone())).err().expect("refused"));
    assert!(why.contains("laser profile: the angle of an angled lead-in must lie between 0 and 180 degrees"), "{why}");
    let why = format!("{:?}", CreateOperation::new(&world, "Laser2", HEAD, SrcRef::Entity("plate".into()), OpParams::LaserProfile(bad)).err().expect("refused"));
    assert!(why.contains("the angle of an angled lead-in"), "{why}");
    // The kerf is the head's own (0.2 mm): under G41/G42 a lead override
    // shorter than its 0.1 mm radius is refused at the edit.
    let short = LeadPlan { contours: vec![ContourLead { contour: 1, lead_in: Some(0.05), ..Default::default() }], ..Default::default() };
    let op = LaserOp { control_comp: true, lead_in: 1.0, lead_out: 1.0, leads: short, ..laser_op() };
    let why = format!("{:?}", EditOperationParams::new(&world, "Laser1", OpParams::LaserProfile(op)).err().expect("refused"));
    assert!(why.contains("the lead override of contour 1") && why.contains("kerf radius (0.100 mm)"), "{why}");
    let stamp = |leads: LeadPlan| {
        let p = OpParams::LaserProfile(LaserOp { leads, ..laser_op() });
        camcraft_app::operation::current_stamp(&world, HEAD, &SrcRef::Entity("plate".into()), &p, "Laser1", None).map(|g| g.0).expect("stamp")
    };
    assert_ne!(stamp(LeadPlan::default()), stamp(plan()), "the stamp digests the plan");
}

/// The stamp of the default laser op over the plate in this document,
/// recorded on the code before #5107 (main 2b473cab0). A default plan
/// adds nothing to the stamp, so a project saved before the plan opens
/// with its cached path current. Re-record only with a change that is
/// meant to stale every laser path (a `GENERATOR_OUTPUT_VERSION` bump).
/// Re-recorded at `GENERATOR_OUTPUT_VERSION` 8 (#6555).
const LASER_STAMP_BEFORE_5107: u64 = 10_121_928_431_185_453_895;

#[test]
fn a_default_plan_keeps_the_stamp_of_each_earlier_laser_op() {
    let (world, _h) = laser_doc();
    let p = OpParams::LaserProfile(laser_op());
    let got = camcraft_app::operation::current_stamp(&world, HEAD, &SrcRef::Entity("plate".into()), &p, "Laser1", None).map(|g| g.0);
    assert_eq!(got, Some(LASER_STAMP_BEFORE_5107));
}
