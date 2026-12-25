//! End-to-end dry-run programs for `assets/posts/haas-lathe.cps` (#6330):
//! generates and posts real turning operations for every operation type named
//! in issue #6330 (facing, profile rough, profile finish on both classic and
//! NGC; groove, part-off, axial drill, axial peck drill, axial tap, and G32 /
//! one-block G76 threading on NGC).
//!
//! Gate map: covers assets/posts/haas-lathe.cps, app::posting (LATHE_POSTS,
//! BUILTINS, stream_records), post::engine.

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{Coolant, HaasControl, Machine};
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::post::{cnc, engine};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;

const CPS: &str = include_str!("../../../../assets/posts/haas-lathe.cps");
const TAU: f64 = std::f64::consts::TAU;

fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

fn revolve(meridian: &[(f64, f64)], segs: usize) -> Mesh {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / segs as f64;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut facets = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..segs {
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

fn haas_lathe_machine(control: HaasControl) -> Machine {
    Machine {
        model: "Haas ST-10".into(),
        vendor: "Haas".into(),
        kind: Some("lathe".into()),
        haas_control: Some(control),
        spindle_min: Some(50.0),
        spindle_max: Some(12000.0),
        max_tool_number: Some(12),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M08".into() }],
        ..Default::default()
    }
}

fn bar_world(meridian: &[(f64, f64)], tools: &[&str], control: HaasControl) -> (World, History) {
    let r = meridian.iter().map(|p| p.0).fold(0.0f64, f64::max);
    let z0 = meridian.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let z1 = meridian.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let world = new_world();
    let mut history = History::default();
    let at = Location { pos: Point3::new(0.0, 0.0, z0), ..Location::default() };
    history.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * r, height: z1 - z0 }, at).expect("stock"));
    history.execute(&world, LoadMachine::new(&world, "haas-st10.mch".into(), Some(haas_lathe_machine(control))).expect("machine"));
    history.execute(&world, SelectPost::new(&world, PostRef::Named("Haas Lathe".into())).expect("Haas Lathe post"));
    for t in tools {
        history.execute(&world, AddTool::new(&world, t, catalog_tool(t)).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("bar", revolve(meridian, 16)));
    (world, history)
}

fn create_op(world: &World, history: &mut History, name: &str, tool: &str, params: OpParams) {
    history.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("bar".into()), params).expect("create"));
    history.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = camcraft_app::model::find_by_name(world, name).expect("op");
    assert_eq!(camcraft_app::operation::status_of(world, &e), OpStatus::Ok, "{name} generated");
}

fn post_clean(world: &World, opts: Value) -> String {
    let records = posting::stream_records(world).expect("stream");
    let out = engine::run_with(CPS, &posting::machine_value(world), &cnc::serialize(&records), &opts)
        .expect("haas-lathe runs");
    let warns: Vec<String> = records
        .iter()
        .filter_map(|r| match r {
            cnc::Record::Warn { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(out.warnings, warns, "unexpected post refusal: {:?}", out.warnings);
    for line in out.program.lines() {
        let code = line.split('(').next().unwrap_or("");
        assert!(code.split_whitespace().filter(|w| w.starts_with('M')).count() <= 1, "multiple M codes: {line}");
    }
    assert!(out.program.starts_with("%\nO00001\n"), "{}", out.program);
    assert!(out.program.ends_with("M30\n%\n"), "{}", out.program);
    out.program
}

#[test]
fn dry_run_facing_profile_rough_and_finish_classic_and_ngc() {
    let flanged = [(0.0, -16.0), (6.0, -16.0), (6.0, 2.0), (3.5, 2.0), (3.5, 16.0), (0.0, 16.0)];
    for control in [HaasControl::Classic, HaasControl::Ngc] {
        let (world, mut history) = bar_world(&flanged, &["TN-1600-0R8"], control);
        create_op(&world, &mut history, "A_FACE", "TN-1600-0R8", OpParams::Facing {
            tolerance: 0.05,
            clearance_z: Height::fixed(25.0),
            top_z: Height::fixed(16.0),
            bottom_z: Height::fixed(15.0),
            stepdown: 0.5,
            feed: 150.0,
            plunge_feed: 80.0,
            picks: Default::default(),
        });
        create_op(&world, &mut history, "B_ROUGH", "TN-1600-0R8", OpParams::ProfileRough {
            tolerance: 0.05,
            clearance_z: Height::fixed(25.0),
            top_z: Height::fixed(15.0),
            bottom_z: Height::fixed(-16.0),
            stepdown: 0.8,
            stock_to_leave: 0.25,
            feed: 150.0,
            plunge_feed: 80.0,
            picks: Default::default(),
        });
        create_op(&world, &mut history, "C_FINISH", "TN-1600-0R8", OpParams::ProfileFinish {
            tolerance: 0.05,
            clearance_z: Height::fixed(25.0),
            top_z: Height::fixed(15.0),
            bottom_z: Height::fixed(2.0),
            feed: 120.0,
            plunge_feed: 60.0,
            picks: Default::default(),
        });
        let prog = post_clean(&world, Value::Null);
        assert!(prog.contains("T0101\n"), "{prog}");
        assert!(prog.contains("G50 S12000\n"), "{prog}");
        assert_eq!(prog.contains("G172"), control == HaasControl::Ngc, "{prog}");
    }
}

#[test]
fn dry_run_groove_and_part_off() {
    let bar = [(0.0, -16.0), (6.0, -16.0), (6.0, -6.8), (4.0, -6.8), (4.0, -3.6), (6.0, -3.6), (6.0, 28.0), (0.0, 28.0)];
    let (world, mut history) = bar_world(&bar, &["GT-0200", "GT-0300"], HaasControl::Ngc);
    create_op(&world, &mut history, "G1", "GT-0200", OpParams::GrooveFinish {
        tolerance: 0.05,
        clearance_z: Height::fixed(20.0),
        top_z: Height::fixed(-3.6),
        bottom_z: Height::fixed(-6.8),
        feed: 150.0,
        plunge_feed: 60.0,
        picks: Default::default(),
    });
    create_op(&world, &mut history, "P1", "GT-0300", OpParams::Part {
        tolerance: 0.05,
        clearance_z: Height::fixed(20.0),
        top_z: Height::fixed(28.0),
        bottom_z: Height::fixed(-10.0),
        stepdown: 0.5,
        feed: 150.0,
        plunge_feed: 60.0,
        bar_load: true,
        bar_advance: 30.0,
        bar_unload: true,
        bar_transfer: false,
        inspect_tol: 0.0,
        kerf: Default::default(),
        picks: Default::default(),
    });
    let prog = post_clean(&world, Value::Null);
    assert!(prog.contains("T0101\n") && prog.contains("T0202\n"), "{prog}");
    assert!(prog.contains("G28 U0\nG28 W0\n"), "{prog}");
}

#[test]
fn dry_run_axial_drill_peck_drill_and_tap() {
    let bar = revolve(&[(0.0, -20.0), (10.0, -20.0), (10.0, 20.0), (2.6, 20.0), (2.6, 5.0), (0.0, 5.0)], 64);
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("bar", bar));
    history.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "bar".into() }, Location::default()).expect("stock"));
    history.execute(&world, LoadMachine::new(&world, "haas-st10.mch".into(), Some(haas_lathe_machine(HaasControl::Ngc))).expect("mch"));
    history.execute(&world, SelectPost::new(&world, PostRef::Named("Haas Lathe".into())).expect("post"));
    let drill52 = Tool { diameter: 5.2, shank_d: 5.2, flute_len: 30.0, ..catalog_tool("DR-0600") };
    history.execute(&world, AddTool::new(&world, "DR-0520", drill52).expect("drill"));
    history.execute(&world, AddTool::new(&world, "TAP-M6", catalog_tool("TAP-M6")).expect("tap"));

    let drill_hole = Hole { xy: Point2::new(0.0, 0.0), radius: 2.6, entry_z: 20.0, floor_z: 5.0, through: false, stepped: false };
    let tap_hole = Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 20.0, floor_z: 10.0, through: false, stepped: false };
    create_op(&world, &mut history, "D1_DRILL", "DR-0520", OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![drill_hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    });
    create_op(&world, &mut history, "D2_PECK", "DR-0520", OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: None,
        cycle: CycleChoice::Peck,
        peck: 3.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![drill_hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    });
    create_op(&world, &mut history, "D3_TAP", "TAP-M6", OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: Some(Height::fixed(10.0)),
        cycle: CycleChoice::Tap,
        peck: 0.0,
        dwell: 0.0,
        feed: 500.0,
        plunge_feed: 500.0,
        holes: vec![tap_hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    });
    // #6125: the tap pairs the two drills of its hole, which moves their stamps; generate them
    // again on the paired reading before the post.
    for name in ["D1_DRILL", "D2_PECK"] {
        history.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
        let e = camcraft_app::model::find_by_name(&world, name).expect("op");
        assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok, "{name} generated again");
    }
    let prog = post_clean(&world, json!({ "rigidTapping": true }));
    assert!(prog.contains("G81 X0."), "axial drill G81:\n{prog}");
    assert!(prog.contains("G83 X0.") && prog.contains("Q3."), "axial peck G83 Q:\n{prog}");
    assert!(prog.contains("G84 X0."), "axial tap G84:\n{prog}");
}

#[test]
fn dry_run_thread_g32_and_one_block_g76() {
    let major = 6.0;
    let pitch = 2.0;
    let depth = 1.2;
    let half = depth * (30.0_f64).to_radians().tan();
    let root = major - depth;
    let mut m = vec![(0.0, -26.0), (major, -26.0), (major, 8.0 - half)];
    let mut c = 8.0;
    while c <= 14.0 + 1e-9 {
        m.push((root, c));
        m.push((major, c + half));
        if c + pitch <= 14.0 + 1e-9 {
            m.push((major, c + pitch - half));
        }
        c += pitch;
    }
    m.push((0.0, 14.0 + half));

    let (world, mut history) = bar_world(&m, &["TD-1732-60"], HaasControl::Ngc);
    create_op(&world, &mut history, "TH1", "TD-1732-60", OpParams::Threading {
        tolerance: 0.05,
        clearance_z: Height::fixed(24.0),
        top_z: Height::fixed(16.3),
        bottom_z: Height::fixed(7.7),
        pitch,
        depth,
        infeed: 0.4,
        feed: 120.0,
        plunge_feed: 40.0,
        infeed_plan: Default::default(),
        hand: ThreadHand::Right,
        thread_spec: None,
        picks: Default::default(),
    });

    let g32 = post_clean(&world, Value::Null);
    assert!(g32.contains("G32 Z"), "G32 passes:\n{g32}");

    let g76 = post_clean(&world, json!({ "Threading": "G76" }));
    assert!(g76.contains("M23\n") && g76.contains("G76 X"), "Haas one-block G76:\n{g76}");
}
