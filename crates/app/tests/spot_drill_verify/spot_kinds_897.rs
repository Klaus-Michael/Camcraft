//! #897 slice 1: a spot drill spots to a stated mouth diameter (depth from
//! the point angle), the same head chamfers as ONE tool number, a spot
//! wider than the hole still blocks the post, and the center drill is
//! refused by name. Provenance: cone trigonometry on our own synthetic
//! bores and a stock block; no vendor material.
//! Gate map: covers app::operation::generate (spot to a diameter, 2D Chamfer
//! with a spot drill), app::operation::stamp, app::tool_numbers, app::posting.

use super::*;
use camcraft_app::cl::MoveKind;
use camcraft_app::machining2d::Side;
use camcraft_app::operation::tool_law;
use camcraft_app::tools::{Tool, ToolKind};

fn spot_drill(angle: f64) -> Tool {
    // A 6 mm carbide spot drill, made from the catalog's 6 mm drill.
    let mut t = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    t.kind = ToolKind::SpotDrill;
    t.tip_angle = angle;
    t.flute_len = 12.0;
    t
}

fn spot_to_params(mouth: f64, top: f64, hole: Hole) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(top + 15.0),
        retract_z: None,
        top_z: Height::fixed(top),
        bottom_z: None,
        cycle: CycleChoice::spot_to(mouth).expect("a usable mouth"),
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    }
}

/// The bored blank with a spot drill of `angle` degrees and a spot to `mouth`.
fn bore_spot(angle: f64, mouth: f64) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("blank", bored_blank()));
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: TOP }, Location::default()).expect("stock"),
    );
    history.execute(&world, AddTool::new(&world, "Spot90", spot_drill(angle)).expect("spot drill"));
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: BORE, entry_z: TOP, floor_z: FLOOR, through: false, stepped: false };
    history.execute(
        &world,
        CreateOperation::new(&world, "SpotTo", "Spot90", SrcRef::Entity("blank".into()), spot_to_params(mouth, TOP, hole))
            .expect("create spot to"),
    );
    history.execute(&world, GenerateOperation::new(&world, "SpotTo").expect("generate spot to"));
    (world, history)
}

#[test]
fn a_spot_to_a_stated_diameter_bottoms_at_the_depth_of_the_point() {
    // 90 degrees: a 4 mm mouth is 2 mm deep; the cone's 2 mm radius stays
    // inside the 2.5 mm bore, so it verifies and posts.
    let (world, _h) = bore_spot(90.0, 4.0);
    let entity = model::find_by_name(&world, "SpotTo").expect("entity");
    let cached = model::toolpath_of(&world, &entity).expect("toolpath");
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok, "{:?}", cached.warnings);
    // The gouge check reads the point's cone: a flat 6 mm cylinder would cut the bore's wall.
    assert!(cached.warnings.is_empty(), "the cone clears the bore: {:?}", cached.warnings);
    assert!((cached.path.cycles[0].bottom_z - (TOP - 2.0)).abs() < 1e-9, "{}", cached.path.cycles[0].bottom_z);
    // The stock simulation reads the point's cone (a flat 6 mm cylinder would cut the bore's wall).
    assert!(posting::verification_gate(&world).is_empty(), "{:?}", posting::verification_gate(&world));
    let nc = nc_path("spot-to-4");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    assert!(posted.is_ok_and(|p| p.program.contains("G81") || p.program.contains("G82")), "the spot to 4 mm posts");
    // 60 degrees: the same 4 mm mouth is 2 / tan(30) = 3.464 mm deep.
    let (world, _h) = bore_spot(60.0, 4.0);
    let entity = model::find_by_name(&world, "SpotTo").expect("entity");
    let cached = model::toolpath_of(&world, &entity).expect("toolpath");
    assert!((cached.path.cycles[0].bottom_z - (TOP - 2.0 * 3.0_f64.sqrt())).abs() < 1e-9, "{}", cached.path.cycles[0].bottom_z);
}

#[test]
fn a_spot_to_wider_than_the_hole_still_blocks_the_post() {
    // A 5.5 mm mouth cuts the 5 mm bore's sharp mouth: a real wall cut.
    let (world, _h) = bore_spot(90.0, 5.5);
    let entity = model::find_by_name(&world, "SpotTo").expect("entity");
    let cached = model::toolpath_of(&world, &entity).expect("toolpath");
    assert!(cached.warnings.iter().any(|w| matches!(w, Warning::Gouge { .. })), "{:?}", cached.warnings);
    let nc = nc_path("spot-to-wide");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    assert!(posted.is_err(), "the wide spot must not post");
}

const CHAMFER_TOOL: &str = "SPOT90";

/// A 60 x 60 x 20 stock with one spot drill, a spot to 4 mm at its centre
/// and a 1 mm 2D Chamfer on the stock's edge - the SAME tool for both.
fn spot_and_chamfer() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"),
    );
    history.execute(&world, AddTool::new(&world, CHAMFER_TOOL, spot_drill(90.0)).expect("spot drill"));
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 20.0, floor_z: 10.0, through: false, stepped: false };
    history.execute(
        &world,
        CreateOperation::new(&world, "Spot", CHAMFER_TOOL, SrcRef::Stock, spot_to_params(4.0, 20.0, hole)).expect("spot"),
    );
    let chamfer = OpParams::Chamfer2D {
        width: 1.0,
        angle_deg: 45.0,
        minimum_cone_radius: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
        tolerance: 0.01,
        tilt: None,
        picks: Default::default(),
    };
    history.execute(
        &world,
        CreateOperation::new(&world, "Break", CHAMFER_TOOL, SrcRef::Stock, chamfer).expect("a spot drill takes a 2D Chamfer"),
    );
    for name in ["Spot", "Break"] {
        history.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    (world, history)
}

#[test]
fn one_spot_drill_spots_and_chamfers_as_one_tool_number() {
    let (world, _h) = spot_and_chamfer();
    let spot = model::find_by_name(&world, "Spot").expect("spot");
    let cached = model::toolpath_of(&world, &spot).expect("spot path");
    assert_eq!(operation::status_of(&world, &spot), OpStatus::Ok, "{:?}", cached.warnings);
    assert!((cached.path.cycles[0].bottom_z - 18.0).abs() < 1e-9, "the spot is 2 mm deep");
    let rim = model::find_by_name(&world, "Break").expect("break");
    let cached = model::toolpath_of(&world, &rim).expect("break path");
    assert_eq!(operation::status_of(&world, &rim), OpStatus::Ok, "{:?}", cached.warnings);
    let feeds: Vec<_> = cached.path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(!feeds.is_empty(), "the chamfer cuts");
    // ONE tool in the project, so ONE number.
    let numbers = camcraft_app::tool_numbers::numbers(&world).expect("numbers");
    assert_eq!(numbers.len(), 1, "{numbers:?}");
    assert_eq!(numbers[0].0, CHAMFER_TOOL);
    // Both operations name that one tool.
    for name in ["Spot", "Break"] {
        let e = model::find_by_name(&world, name).expect("op");
        assert_eq!(model::operation_of(&world, &e).expect("op").tool, CHAMFER_TOOL);
    }
    let nc = nc_path("spot-chamfer");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    let posted = posted.expect("the spot and the chamfer post as one program");
    assert!(posted.program.contains("G81") || posted.program.contains("G82"), "{}", posted.program);
}

#[test]
fn the_2d_chamfer_still_refuses_a_plain_drill_and_the_tool_family_says_so() {
    assert!(operation::OpType::Chamfer2D.info().accepts(ToolKind::SpotDrill));
    assert!(!operation::OpType::Chamfer2D.info().accepts(ToolKind::Drill));
    assert!(operation::OpType::Drill.info().accepts(ToolKind::SpotDrill));
    // The Deburr keeps the cone family without the spot drill.
    assert!(!operation::OpType::Deburr.info().accepts(ToolKind::SpotDrill));
    assert!(tool_law::CHAMFER_2D.contains(&ToolKind::SpotDrill) && !tool_law::CONE.contains(&ToolKind::SpotDrill));
}

#[test]
fn a_chamfer_with_a_spot_drill_of_the_wrong_point_is_refused_by_name() {
    // A 45-degree chamfer takes a 90-degree cone; a 120-degree point is not it.
    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"),
    );
    history.execute(&world, AddTool::new(&world, CHAMFER_TOOL, spot_drill(120.0)).expect("spot drill"));
    let chamfer = OpParams::Chamfer2D {
        width: 1.0,
        angle_deg: 45.0,
        minimum_cone_radius: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
        tolerance: 0.01,
        tilt: None,
        picks: Default::default(),
    };
    history.execute(&world, CreateOperation::new(&world, "Break", CHAMFER_TOOL, SrcRef::Stock, chamfer).expect("create"));
    let why = GenerateOperation::new(&world, "Break").map(|_| ()).expect_err("a 120-degree point cuts no 45-degree chamfer");
    assert!(why.to_string().contains("takes a 90-degree cone"), "{why}");
}

#[test]
fn a_spot_to_names_its_mouth_in_the_stamp() {
    let hole = || Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 20.0, floor_z: 10.0, through: false, stepped: false };
    let (world, _h) = spot_and_chamfer();
    let stamp = |p: &OpParams| operation::current_stamp(&world, CHAMFER_TOOL, &SrcRef::Stock, p, "Spot", None).expect("stamp");
    let four = stamp(&spot_to_params(4.0, 20.0, hole()));
    assert_eq!(four, stamp(&spot_to_params(4.0, 20.0, hole())), "the same ask digests the same");
    assert_ne!(four, stamp(&spot_to_params(5.0, 20.0, hole())), "a new mouth is a new cut");
    let mut plain = spot_to_params(4.0, 20.0, hole());
    if let OpParams::Drill { cycle, .. } = &mut plain {
        *cycle = CycleChoice::Spot;
    }
    assert_ne!(four, stamp(&plain), "a plain spot is not a spot to a diameter");
}

#[test]
fn a_spot_to_with_no_mouth_or_a_stated_bottom_is_refused_when_the_command_is_made() {
    let (world, _h) = spot_and_chamfer();
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 20.0, floor_z: 10.0, through: false, stepped: false };
    let mut none = spot_to_params(4.0, 20.0, hole);
    if let OpParams::Drill { cycle, .. } = &mut none {
        *cycle = CycleChoice::SpotTo { mouth_um: 0 };
    }
    let why = CreateOperation::new(&world, "NoMouth", CHAMFER_TOOL, SrcRef::Stock, none).err().map(|e| e.to_string());
    assert!(why.is_some_and(|w| w.contains("needs a diameter")));
    let mut both = spot_to_params(4.0, 20.0, hole);
    if let OpParams::Drill { bottom_z, .. } = &mut both {
        *bottom_z = Some(Height::fixed(15.0));
    }
    let why = CreateOperation::new(&world, "Both", CHAMFER_TOOL, SrcRef::Stock, both).err().map(|e| e.to_string());
    assert!(why.is_some_and(|w| w.contains("remove the stated Bottom")));
}

#[test]
fn a_spot_drill_on_auto_over_a_deep_hole_is_refused_by_name_not_posted() {
    // A 4 mm flute and a 20 mm deep hole: Auto would drill it to the floor with a rigid point.
    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"),
    );
    let mut tool = spot_drill(90.0);
    tool.flute_len = 4.0;
    history.execute(&world, AddTool::new(&world, CHAMFER_TOOL, tool).expect("spot drill"));
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 20.0, floor_z: 0.0, through: false, stepped: false };
    for cycle in [CycleChoice::Auto, CycleChoice::Drill, CycleChoice::Peck] {
        let mut params = spot_to_params(4.0, 20.0, hole);
        if let OpParams::Drill { cycle: c, .. } = &mut params {
            *c = cycle;
        }
        let name = format!("Deep{cycle:?}");
        history.execute(&world, CreateOperation::new(&world, &name, CHAMFER_TOOL, SrcRef::Stock, params).expect("create"));
        let why = GenerateOperation::new(&world, &name).map(|_| ()).expect_err("a spot drill does not drill");
        assert!(why.to_string().contains("a spot drill only spots"), "{cycle:?}: {why}");
    }
}

/// A new Drill and the hole-group plan mount a tool that drills: a spot drill
/// is refused on Auto and a center drill on every cycle (#5776's order).
#[test]
fn a_new_drill_is_offered_a_hole_tool_before_the_tools_that_only_spot() {
    use camcraft_app::drilling::{HoleGroup, HoleType};
    use camcraft_app::operation::{HoleOpKind, OpType, pick_tool_for_hole_group, tool_gate};
    let world = new_world();
    let mut history = History::default();
    let pick = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
    let center = Tool { kind: ToolKind::CenterDrill, tip_angle: 60.0, tip_diameter: 2.0, width: 2.5, ..spot_drill(90.0) };
    for (name, t) in [("W CHAMFER", pick("CM-0600-90")), ("Y SPOT", spot_drill(90.0)), ("Z CENTER", center)] {
        history.execute(&world, AddTool::new(&world, name, t).expect(name));
    }
    let chamfer = tool_gate::fitting_tools(&world, OpType::Chamfer2D.info());
    assert_eq!(chamfer, ["Y SPOT", "W CHAMFER"], "a new 2D Chamfer mounts the last: a chamfer mill");
    // No other kind takes one of the two new tools, so no other order needs a rule.
    for row in operation::KindInfo::ALL {
        let takes = row.accepts(ToolKind::SpotDrill) || row.accepts(ToolKind::CenterDrill);
        assert_eq!(takes, matches!(row.ty, OpType::Drill | OpType::Chamfer2D), "{:?}", row.ty);
    }
    let group = HoleGroup { diameter: 8.0, hole_type: HoleType::Blind, holes: Vec::new() };
    assert_eq!(pick_tool_for_hole_group(&world, &group, HoleOpKind::Drill), None, "no tool here drills the group");
    history.execute(&world, AddTool::new(&world, "A DRILL", pick("DR-0400")).expect("drill"));
    let fit = tool_gate::fitting_tools(&world, OpType::Drill.info());
    assert_eq!(fit, ["Z CENTER", "Y SPOT", "W CHAMFER", "A DRILL"], "the quick-add mounts the last: a hole tool");
}
