//! A tap's way in (#5180): a tap cuts only the thread form, between the
//! hole's minor and major diameters, so the hole must be drilled to the
//! tap-drill size before it. A Drill operation that taps a hole the
//! program ahead has not opened - nothing drilled, a drill narrower than
//! the thread's minor diameter, or a Drill moved after it - is refused by
//! name at generate, as #992 refuses a thread mill; the same tap after a
//! tap drill generates, verifies clean and posts. A stock-source tap
//! reads its own material as the stock, and a setup with no stock is
//! never air: only the program ahead can open the hole there.
//!
//! Provenance: public handbook tapping (the tap-drill hole is made first,
//! at least to the minor diameter, deeper than the thread; the minor
//! cylinder is #266's, M8 x 1.25: minor 6.647 mm); our own fixtures.
//! It reads the prior grid this suite covers, so it joins it (#5180).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{CreateOperation, GenerateOperation, History, ReorderOperation};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::tools::Tool;

use crate::thread_support::*;

const TAP: &str = "TAP-M8";

/// An M8 x 1.25 tap: the catalog's M6 tap at the M8 size.
fn tap_m8() -> Tool {
    Tool { diameter: 8.0, shank_d: 8.0, pitch: 1.25, flute_len: 25.0, ..catalog_tool("TAP-M6") }
}

fn tap_world() -> (World, History) {
    bare_world(R_M8, &[(TAP, tap_m8())])
}

/// The tap: a Drill operation with the tap cycle (`cycle`) into the M8
/// hole at the origin, down to the thread's floor.
fn tap_params(cycle: CycleChoice) -> OpParams {
    let mut p = drill(4.0, FLOOR);
    if let OpParams::Drill { cycle: c, .. } = &mut p {
        *c = cycle;
    }
    p
}

/// Create "Tap1" and generate it: the refusal's words, or empty when it generated.
fn try_tap(world: &World, history: &mut History, cycle: CycleChoice) -> String {
    try_tap_from(world, history, cycle, SrcRef::Entity("disc".into()))
}

/// [`try_tap`] with the operation's source `src`.
fn try_tap_from(world: &World, history: &mut History, cycle: CycleChoice, src: SrcRef) -> String {
    let op = CreateOperation::new(world, "Tap1", TAP, src, tap_params(cycle));
    history.execute(world, op.expect("an undrilled tap is a valid operation to make"));
    regen_paired(world, history, "Drill1");
    generate(world, history)
}

fn generate(world: &World, history: &mut History) -> String {
    match GenerateOperation::new(world, "Tap1") {
        Ok(cmd) => {
            history.execute(world, cmd);
            String::new()
        }
        Err(e) => e.to_string(),
    }
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("op"))
}

#[test]
fn a_tap_with_nothing_drilled_ahead_is_refused_by_name() {
    for cycle in [CycleChoice::Tap, CycleChoice::FloatingTap, CycleChoice::Auto] {
        let (world, mut history) = tap_world();
        let msg = try_tap(&world, &mut history, cycle);
        assert!(msg.contains("Tap1") && msg.contains("the hole at (0.000, 0.000) is not drilled yet"), "{cycle:?}: {msg}");
        assert!(msg.contains("add a drilling operation of at least the 6.647 mm minor diameter"), "{cycle:?}: {msg}");
        assert_eq!(status(&world, "Tap1"), OpStatus::Never, "{cycle:?}: no path is cached for a refused tap");
        assert!(!posting::verification_gate(&world).is_empty(), "{cycle:?}: nothing posts");
    }
}

#[test]
fn a_tap_drill_ahead_opens_the_hole_and_the_tap_generates() {
    let (world, mut history) = tap_world();
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
    assert_eq!(try_tap(&world, &mut history, CycleChoice::Tap), "", "the drilled tap generates");
    assert_eq!(status(&world, "Tap1"), OpStatus::Ok);
    assert_eq!(posting::verification_gate(&world), Vec::<String>::new(), "the post gate");
}

#[test]
fn a_drill_narrower_than_the_minor_diameter_or_too_shallow_is_refused() {
    let (world, mut history) = tap_world();
    drill_ahead(&world, &mut history, 5.0, DRILL_FLOOR);
    let msg = try_tap(&world, &mut history, CycleChoice::Tap);
    assert!(msg.contains("not drilled yet") && msg.contains("stands at z 20.000"), "{msg}");
    // The tap drill's point ends above the tap's own lowest point.
    let (world, mut history) = tap_world();
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), FLOOR + 1.0);
    let msg = try_tap(&world, &mut history, CycleChoice::Tap);
    assert!(msg.contains("not drilled yet") && msg.contains("above the tap's lowest point"), "{msg}");
}

#[test]
fn moving_the_drill_after_the_tap_marks_it_stale_and_refuses_it() {
    let (world, mut history) = tap_world();
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
    assert_eq!(try_tap(&world, &mut history, CycleChoice::Tap), "");
    assert_eq!(status(&world, "Tap1"), OpStatus::Ok);
    history.execute(&world, ReorderOperation::new(&world, "Drill1", "Tap1", true).expect("reorder"));
    assert_eq!(status(&world, "Tap1"), OpStatus::Stale, "the program ahead of the tap changed");
    assert!(!posting::verification_gate(&world).is_empty(), "a stale tap does not post");
    let msg = generate(&world, &mut history);
    assert!(msg.contains("not drilled yet"), "{msg}");
}

#[test]
fn a_tap_into_a_hole_the_stock_already_has_needs_no_drill_ahead() {
    // Stock made from the model: the M8 hole is in the raw stock at its
    // minor diameter, so the tap has air to enter with nothing cut ahead.
    use camcraft_app::commands::{AddTool, ImportModel, SetStock};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    history.execute(&world, AddTool::new(&world, TAP, tap_m8()).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("disc", disc_with_hole(R_M8)));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "disc".into() }, Location::default());
    history.execute(&world, stock.expect("stock from the model"));
    assert_eq!(try_tap(&world, &mut history, CycleChoice::Tap), "", "the stock's own hole is open to the tap");
    assert_eq!(status(&world, "Tap1"), OpStatus::Ok);
}

/// #5180 review: a stock-source tap's material is the stock itself. With
/// nothing drilled it is refused; after a stock-source tap drill it
/// generates and posts.
#[test]
fn a_stock_source_tap_is_judged_on_its_own_material() {
    let (world, mut history) = tap_world();
    let msg = try_tap_from(&world, &mut history, CycleChoice::Tap, SrcRef::Stock);
    assert!(msg.contains("Tap1") && msg.contains("not drilled yet") && msg.contains("stands at z 20.000"), "{msg}");

    let (world, mut history) = tap_world();
    let d = tap_drill_for(R_M8);
    history.execute(&world, camcraft_app::commands::AddTool::new(&world, DRILL, tap_drill(d)).expect("drill"));
    let op = CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Stock, drill(d * 0.5, DRILL_FLOOR));
    history.execute(&world, op.expect("create drill"));
    history.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    assert_eq!(try_tap_from(&world, &mut history, CycleChoice::Tap, SrcRef::Stock), "", "the drilled stock-source tap generates");
    assert_eq!(posting::verification_gate(&world), Vec::<String>::new(), "the post gate");
}

/// #5180 review: a setup with no stock is never air. The tap is refused
/// by name: nothing tells that the hole is drilled.
#[test]
fn a_tap_in_a_setup_with_no_stock_is_refused_by_name() {
    use camcraft_app::commands::{AddTool, ImportModel};
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    history.execute(&world, AddTool::new(&world, TAP, tap_m8()).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("disc", disc_with_hole(R_M8)));
    let msg = try_tap(&world, &mut history, CycleChoice::Tap);
    assert!(msg.contains("Tap1") && msg.contains("not drilled yet") && msg.contains("no stock"), "{msg}");
}

/// Build a two-setup clevis (or single-lug overhang when `far_lug == false`)
/// matching #5622: stock 60(X) x 70(Y) x 50(Z), Setup1 cuts the gap from
/// Z 50 down to Z 15, Setup2 turns +90 deg about X so +Y is up (near lug
/// Z 15..35, gap Z -15..15, optional far lug Z -35..-15) and drills through
/// the near lug at (X 0, Y -35) before tapping to `tap_bottom`.
fn clevis_tap_result(far_lug: bool, drill_bottom: f64, tap_bottom: f64) -> String {
    use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateSetup, ImportModel, SetStock};
    use camcraft_app::drilling::Hole;
    use camcraft_app::geo2d::Point2;
    use camcraft_app::geometry::{Mesh, Point3, cube};
    use camcraft_app::links::Links;
    use camcraft_app::machining2d::PocketStrategy;
    use camcraft_app::machining3d::Entry3D;
    use camcraft_app::operation::Height;
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;

    let world = camcraft_app::world::new_world();
    let mut h = History::default();

    // Base Z 0..15, near lug Y 15..35 Z 15..50, optional far lug Y -35..-15 Z 15..50.
    let mut facets = cube(Point3::new(-30.0, -35.0, 0.0), Point3::new(30.0, 35.0, 15.0)).facets.to_vec();
    facets.extend(cube(Point3::new(-30.0, 15.0, 15.0), Point3::new(30.0, 35.0, 50.0)).facets.iter().cloned());
    if far_lug {
        facets.extend(cube(Point3::new(-30.0, -35.0, 15.0), Point3::new(30.0, -15.0, 50.0)).facets.iter().cloned());
    }
    h.execute(&world, ImportModel::from_mesh("clevis", Mesh::from_facets(facets)));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 70.0, dz: 50.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));

    let em = catalog_tool("EM-1000-4FL");
    h.execute(&world, AddTool::new(&world, "EM-1000-4FL", em).expect("em"));
    let d14 = Tool { diameter: 14.0, shank_d: 14.0, flute_len: 80.0, shank_len: 30.0, ..catalog_tool("DR-0600") };
    h.execute(&world, AddTool::new(&world, "DR-1400", d14).expect("drill"));
    let tap_m16 = Tool { diameter: 16.0, shank_d: 16.0, pitch: 2.0, flute_len: 80.0, shank_len: 30.0, ..catalog_tool("TAP-M6") };
    h.execute(&world, AddTool::new(&world, "TAP-M16", tap_m16).expect("tap"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let pocket = OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links::ROUGH3D,
        stepover: 6.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: None,
        top_z: Height::fixed(50.0),
        bottom_z: Height::fixed(15.0),
        stepdown: 12.0,
        feed: 1500.0,
        plunge_feed: 400.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::load_of_degrees(60.0),
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Slot1", "EM-1000-4FL", SrcRef::Entity("clevis".into()), pocket).expect("slot"));
    h.execute(&world, GenerateOperation::new(&world, "Slot1").expect("generate slot"));

    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [90.0, 0.0, 0.0]).expect("turn +90 X"));
    let tris = camcraft_app::setup_align::parts_facets_in(&world, Some("Setup2"));
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for t in &tris {
        for p in [t.a, t.b, t.c] {
            for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                lo[i] = lo[i].min(v);
                hi[i] = hi[i].max(v);
            }
        }
    }

    // Hole at X=0, Y=center of the upper lug (old Z=35 -> new Y = lo[1] + 15).
    let hole_y = lo[1] + 15.0;
    let lug_top = hi[2];
    let lug_inner = hi[2] - 20.0;
    let hole = Hole { xy: Point2::new(0.0, hole_y), radius: 7.0, entry_z: lug_top, floor_z: lug_inner, through: true, stepped: false };
    let dr_params = OpParams::Drill {
        break_through: Some(0.0),
        break_through_from: Default::default(),
        clearance_z: Height::fixed(lug_top + 20.0),
        retract_z: None,
        top_z: Height::fixed(lug_top + 1.0),
        bottom_z: Some(Height::fixed(lug_inner + drill_bottom)),
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-1400", SrcRef::Stock, dr_params).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));

    let tap_hole = Hole { xy: Point2::new(0.0, hole_y), radius: 8.0, entry_z: lug_top, floor_z: lug_inner + tap_bottom, through: false, stepped: false };
    let tp_params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(lug_top + 20.0),
        retract_z: None,
        top_z: Height::fixed(lug_top + 1.0),
        bottom_z: Some(Height::fixed(lug_inner + tap_bottom)),
        cycle: CycleChoice::Tap,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![tap_hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Tap1", "TAP-M16", SrcRef::Stock, tp_params).expect("tap"));
    generate(&world, &mut h)
}

#[test]
fn a_tap_running_out_into_a_carried_clevis_gap_is_accepted_and_solid_stock_is_refused() {
    // Drill full-diameter past the lug inner face (tip at -5.5 relative to lug_inner);
    // tap runs 10 mm into the 30 mm gap (-10.0 relative to lug_inner).
    let two_lug = clevis_tap_result(true, -5.5, -10.0);
    assert_eq!(two_lug, "", "two-lug clevis tap into gap: {two_lug}");
    let one_lug = clevis_tap_result(false, -5.5, -10.0);
    assert_eq!(one_lug, "", "single-lug overhang tap into air: {one_lug}");
    // Safety: a drill that stops short inside the near lug is still refused.
    let shallow = clevis_tap_result(true, 3.0, -10.0);
    assert!(shallow.contains("not drilled yet"), "shallow drill must be refused: {shallow}");
    // Safety: a tap that crosses the 30 mm gap and enters the far lug is still refused.
    let hits_far = clevis_tap_result(true, -5.5, -35.0);
    assert!(hits_far.contains("not drilled yet"), "tap entering far lug must be refused: {hits_far}");
}

// #3482: the chip-break tap under the tap laws (a sibling file: the 400-line law).
#[path = "tap_entry_chip_break.rs"]
mod tap_entry_chip_break;

/// #7218: a box stock Z 0..20, a 5.1054 mm drill through the hole at the
/// origin (`drill`: its hole, break-through and where it is measured
/// from), then a 1/4-20 rigid tap (minor 4.975 mm) whose lead runs
/// 6.35 mm out below the stock's bottom face. The tap's refusal, or empty.
fn box_through_tap(drill: (camcraft_app::drilling::Hole, Option<f64>, camcraft_app::drilling::BreakThroughFrom)) -> String {
    use camcraft_app::commands::{AddTool, SetStock};
    use camcraft_app::drilling::Hole;
    use camcraft_app::geo2d::Point2;
    use camcraft_app::operation::Height;
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 50.0, dy: 50.0, dz: 20.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let d = Tool { diameter: 5.1054, shank_d: 5.1054, tip_angle: 118.0, flute_len: 40.0, shank_len: 20.0, ..catalog_tool("DR-0600") };
    h.execute(&world, AddTool::new(&world, "D5.1", d).expect("drill"));
    let t = Tool { diameter: 6.35, shank_d: 6.35, pitch: 1.27, flute_len: 25.0, shank_len: 20.0, ..catalog_tool("TAP-M6") };
    h.execute(&world, AddTool::new(&world, TAP, t).expect("tap"));
    let op = |hole: Hole, cycle, break_through, break_through_from| OpParams::Drill {
        break_through,
        break_through_from,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(22.0),
        bottom_z: None,
        cycle,
        peck: 2.54,
        dwell: 0.0,
        feed: 340.0,
        plunge_feed: 200.0,
        holes: vec![hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    let (hole, bt, from) = drill;
    h.execute(&world, CreateOperation::new(&world, "Drill1", "D5.1", SrcRef::Stock, op(hole, CycleChoice::Deep, bt, from)).expect("drill op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    let tap_hole = Hole { xy: Point2::new(0.0, 0.0), radius: 3.175, entry_z: 20.0, floor_z: 0.0, through: true, stepped: false };
    let tap = op(tap_hole, CycleChoice::Tap, Some(6.35), Default::default());
    h.execute(&world, CreateOperation::new(&world, "Tap1", TAP, SrcRef::Stock, tap).expect("tap op"));
    generate(&world, &mut h)
}

#[test]
fn a_through_tap_running_out_below_the_stock_bottom_is_accepted() {
    use camcraft_app::drilling::{BreakThroughFrom, Hole};
    use camcraft_app::geo2d::Point2;
    let hole = |floor_z, through| Hole { xy: Point2::new(0.0, 0.0), radius: 2.5527, entry_z: 20.0, floor_z, through, stepped: false };
    // #7218: the drill opens the minor diameter through the bottom face,
    // shallower than the tap's run-out: below the stock is air.
    let through = box_through_tap((hole(0.0, true), Some(2.54), BreakThroughFrom::FullDiameter));
    assert_eq!(through, "", "the drill opened the hole through the stock bottom: {through}");
    // Safety: a blind drill that stops 1 mm above the bottom face is refused.
    let blind = box_through_tap((hole(1.0, false), None, BreakThroughFrom::FullDiameter));
    assert!(blind.contains("not drilled yet") && blind.contains("above the tap's lowest point"), "{blind}");
    // Safety: a drill whose tip only touches the bottom face leaves its
    // point's cone of stock inside the minor diameter - refused.
    let tip = box_through_tap((hole(0.0, true), Some(0.0), BreakThroughFrom::Tip));
    assert!(tip.contains("not drilled yet") && tip.contains("above the tap's lowest point"), "{tip}");
}
