// Provenance: our own timing probe of the native Agie post (#7054 S2,
// open decision 4: is S6 wanted). The synthetic punch is the one of
// tests/agie_native.rs; the public API only.
use std::time::Instant;

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock, SetWcsOrigin,
};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::operation::{DEFAULT_CLEARANCE, Height, OpParams, SrcRef, WireContourOp, WireSide};
use camcraft_app::post::options::OptionValue;
use camcraft_app::posting::{self, agie};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

use super::support::Folder;

fn profile() -> String {
    let template = posting::builtin_machine_text("AGIECUT Classic 2S (template)").expect("template");
    let mut machine: serde_json::Value = serde_json::from_str(template).expect("json");
    machine["edm"]["conditions"] = serde_json::json!([{
        "id": "AGIE_QN2", "role": "rough", "gap": 0.005, "wire_diameter": 0.25
    }]);
    machine.to_string()
}

fn punch() -> World {
    let (height, world) = (20.0, camcraft_app::world::new_world());
    let mut h = History::default();
    let mch = camcraft_app::machine::parse_mch(&profile()).expect("machine");
    h.execute(&world, LoadMachine::new(&world, "agiecut-classic-2s.mch".into(), Some(mch)).expect("load"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(agie::POST.into())).expect("post"));
    h.execute(&world, AddTool::new(&world, "wire", camcraft_app::wire_tools::wire_tool(0.25)).expect("tool"));
    let stock = StockShape::Box { dx: 80.0, dy: 60.0, dz: height };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("punch", cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, height))));
    let at = Location { pos: Point3::new(2.0, 3.0, height), ..Location::default() };
    h.execute(&world, SetWcsOrigin::new(&world, at).expect("origin"));
    let start = camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(-30.0, 0.0));
    let wire = WireContourOp {
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(height),
        bottom_z: Height::fixed(0.0),
        condition: "AGIE_QN2".into(),
        side: WireSide::Punch,
        picks: camcraft_app::path_picks::PathPicks { start: vec![start], exit: Vec::new(), tabs: Vec::new() },
        capture: true,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        tabs: None,
        taper_deg: 0.0,
        burnout: None,
        clearance: DEFAULT_CLEARANCE,
        skims: Vec::new(),
        four_axis: None,
        sharp_corners: false,
        overlap: 0.0,
    };
    let create = CreateOperation::new(&world, "wire1", "wire", SrcRef::Entity("punch".into()), OpParams::WireContour(wire));
    h.execute(&world, create.expect("operation"));
    h.execute(&world, GenerateOperation::new(&world, "wire1").expect("generate"));
    world
}

#[test]
#[ignore = "measurement probe (#7054 S2): run with --release -- --ignored --nocapture --test-threads=1"]
fn probe_the_agie_post_cost() {
    let world = punch();
    let mut times = Vec::new();
    for i in 0..5 {
        let dir = Folder::new(&format!("probe-agie-{i}"));
        let s = Instant::now();
        let option = std::collections::BTreeMap::from([("separationLengthMm".into(), OptionValue::Float(1.0))]);
        let posted = posting::post_mounts_with_script_options(&world, &dir.0.join("PUNCH40"), Some(&option));
        if let Err(why) = &posted {
            println!("PROBE|agie-punch|refused: {why}");
        }
        times.push((s.elapsed().as_secs_f64() * 1000.0, posted.is_ok()));
    }
    let list: Vec<String> = times.iter().map(|(t, ok)| format!("{t:.1}{}", if *ok { "" } else { " refused" })).collect();
    println!("PROBE|agie-punch|post_mounts runs ms {}", list.join(", "));
}
