//! A tap in the program sim (#266). CAD models a tapped hole at the
//! thread's minor (tap-drill) size, and a tap only cuts the thread band
//! outside that wall, so the program sim sweeps a Tap-kind tool at its
//! thread's core, not at its full major diameter. On a hole modelled at
//! tap-drill size the sim must find no gouge; a tap whose core is wider
//! than the hole under it must still be a gouge.
//!
//! Gate map (M4.4): covers app::stock_sim, sim::stock_sim (plan_program's tap atom), app::operation (tool_law::cutting_radius, tap_core).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::world::new_world;

const TOP: f64 = 20.0;
const BOTTOM: f64 = -10.0;
/// 12 mm deep: inside the catalog tap's 20 mm flute, so the reach law
/// (a shank wider than the hole) never enters.
const HOLE_FLOOR: f64 = 8.0;
/// The catalog's M6 x 1 tap: Ø6 major, so its thread core is
/// 6 - 2 x 0.5413 = Ø4.917 and its tap drill Ø5.
const TAP: &str = "TAP-M6";

fn flip(t: &Triangle) -> Triangle {
    Triangle::new(t.a, t.c, t.b)
}

/// A 40 x 40 block from z -10 to 20 with a blind square hole of side
/// `2 x half_width` from the top down to `HOLE_FLOOR`. Outward-wound.
fn block_with_hole(half_width: f64) -> Mesh {
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    let mut f = Vec::new();
    let outer = cube(Point3::new(-20.0, -20.0, BOTTOM), Point3::new(20.0, 20.0, TOP));
    // The outer box without its top face; the top ring is built below.
    f.extend(outer.facets[4..12].iter().cloned());
    f.extend(outer.facets[0..2].iter().cloned());
    let o = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
    let h = half_width;
    let i = [(-h, -h), (h, -h), (h, h), (-h, h)];
    let p = |(x, y): (f64, f64)| Point3::new(x, y, TOP);
    for k in 0..4 {
        let n = (k + 1) % 4;
        quad(p(o[k]), p(o[n]), p(i[n]), p(i[k]), &mut f);
    }
    let inner = cube(Point3::new(-h, -h, HOLE_FLOOR), Point3::new(h, h, TOP));
    f.extend(inner.facets[4..12].iter().map(flip));
    f.extend(inner.facets[0..2].iter().map(flip));
    Mesh::from_facets(f)
}

/// The one hole every test machines, at the block's center.
fn hole(radius: f64) -> Hole {
    Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: TOP, floor_z: HOLE_FLOOR, through: false, stepped: false }
}

/// A world holding the block (hole of `half_width`) and stock made from
/// the block, hole and all, and one operation `params` with `tool`.
/// #5180 (by design): the stock holds the hole, so a tap has it to enter
/// with nothing drilled ahead; a box stock solid over the hole refuses
/// the tap at generate ([`tap_refusal`]).
fn world_ready(half_width: f64, tool_name: &str, tool: Tool, params: OpParams) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, AddTool::new(&world, tool_name, tool).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("block", block_with_hole(half_width)));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "block".into() }, Location::default());
    history.execute(&world, stock.expect("stock from the block"));
    let op = CreateOperation::new(&world, "Op1", tool_name, SrcRef::Entity("block".into()), params);
    history.execute(&world, op.expect("create op"));
    (world, history)
}

/// [`world_ready`] with the operation generated through the command path
/// as the post would find it.
fn world_with_op(half_width: f64, tool_name: &str, tool: Tool, params: OpParams) -> (World, History) {
    let (world, mut history) = world_ready(half_width, tool_name, tool, params);
    history.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate op"));
    let e = model::find_by_name(&world, "Op1").expect("op");
    let cache = model::toolpath_of(&world, &e).expect("cached path");
    assert!(!cache.path.moves.is_empty(), "the operation generated moves");
    (world, history)
}

/// The generated op's warnings that block the post: the generator's
/// own verdict, which the post gate reads beside the program sim.
fn blocking_warnings(world: &World) -> Vec<String> {
    let e = model::find_by_name(world, "Op1").expect("op");
    let cache = model::toolpath_of(world, &e).expect("cached path");
    cache.warnings.iter().filter(|w| w.blocks_post()).map(ToString::to_string).collect()
}

/// The catalog M6 tap's Tap cycle in a hole of `half_width`.
fn tapped_world(half_width: f64) -> (World, History) {
    let tool = catalog().into_iter().find(|(n, _)| *n == TAP).map(|(_, t)| t).expect("catalog tap");
    world_with_op(half_width, TAP, tool, tap_params(half_width, None))
}

/// #5180 review: the #266 guards' fixture the tap still reaches. A box
/// stock with a Ø5 drill ahead (wider than M6 x 1's minor diameter,
/// deeper than the tap) opens the hole to the tap's entry law, while the
/// block's modelled hole stays as each guard draws it, so the core laws
/// judge the tap as before. The drill ahead cuts the same wall where the
/// block's hole is narrower than Ø5, so the warnings read are the tap's
/// own ("Op1"), and the program sim pins the whole program.
fn drilled_tap_world(half_width: f64, bottom: Option<f64>) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let stock_at = Location { pos: Point3::new(0.0, 0.0, BOTTOM), ..Location::default() };
    let stock = SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP - BOTTOM }, stock_at);
    history.execute(&world, stock.expect("box stock"));
    let tap = catalog().into_iter().find(|(n, _)| *n == TAP).map(|(_, t)| t).expect("catalog tap");
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0500").map(|(_, t)| t).expect("catalog drill");
    let drill = Tool { flute_len: 25.0, ..drill };
    history.execute(&world, AddTool::new(&world, TAP, tap).expect("tap"));
    history.execute(&world, AddTool::new(&world, "DR-0500", drill).expect("drill"));
    history.execute(&world, ImportModel::from_mesh("block", block_with_hole(half_width)));
    let floor = bottom.unwrap_or(HOLE_FLOOR) - 3.0;
    let mut drill_params = tap_params(2.5, Some(floor));
    if let OpParams::Drill { cycle, .. } = &mut drill_params {
        *cycle = CycleChoice::Drill;
    }
    let ahead = CreateOperation::new(&world, "Drill0", "DR-0500", SrcRef::Entity("block".into()), drill_params);
    history.execute(&world, ahead.expect("create drill"));
    history.execute(&world, GenerateOperation::new(&world, "Drill0").expect("generate drill"));
    let op = CreateOperation::new(&world, "Op1", TAP, SrcRef::Entity("block".into()), tap_params(half_width, bottom));
    history.execute(&world, op.expect("create tap"));
    // #6125: the tap on its axis pairs the drill ahead (an input of its
    // stamp), so the drill is generated again before the program is read.
    history.execute(&world, GenerateOperation::new(&world, "Drill0").expect("regenerate the paired drill"));
    history.execute(&world, GenerateOperation::new(&world, "Op1").expect("the drilled tap generates"));
    (world, history)
}

/// #5180: the words of the generate refusal of the catalog M6 tap in a
/// hole of `half_width`, cut to `bottom` when stated.
fn tap_refusal(half_width: f64, bottom: Option<f64>) -> String {
    let tool = catalog().into_iter().find(|(n, _)| *n == TAP).map(|(_, t)| t).expect("catalog tap");
    let (world, _history) = world_ready(half_width, TAP, tool, tap_params(half_width, bottom));
    GenerateOperation::new(&world, "Op1").err().map(|e| e.to_string()).expect("the tap is refused at generate")
}

/// The Tap cycle's params in a hole of `half_width`, cut to `bottom`
/// when stated (a tap deeper than its hole when below `HOLE_FLOOR`).
fn tap_params(half_width: f64, bottom: Option<f64>) -> OpParams {
    let hole = match bottom {
        Some(b) => Hole { floor_z: b, ..hole(half_width) },
        None => hole(half_width),
    };
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 10.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: bottom.map(Height::fixed),
        cycle: CycleChoice::Tap,
        peck: 0.0,
        dwell: 0.0,
        feed: 600.0,
        plunge_feed: 600.0,
        holes: vec![hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    }
}

#[test]
fn a_tap_in_a_hole_modelled_at_tap_drill_size_is_not_a_gouge() {
    // #266: a Ø5 hole (M6 x 1's tap drill) under an M6 tap. The sim's
    // full Ø6 disc read the thread band as a 12 mm gouge down the hole
    // wall, which blocks the post; the Ø4.917 core fits the hole.
    let (world, _history) = tapped_world(2.5);
    let sim = simulate_document(&world).expect("a fresh tap program simulates");
    assert_eq!(
        sim.dev.gouge_cells, 0,
        "a tap riding a tap-drill-size hole cuts only its thread: worst {:.3} mm at {:?}",
        sim.dev.max_gouge, sim.dev.max_gouge_at
    );
}

#[test]
fn a_tap_wider_than_its_hole_is_still_a_gouge() {
    // Guards the other side of #266: sweeping the core must not let a
    // tap into metal it cannot enter. A Ø3 hole under the M6 tap: the
    // Ø4.917 core would cut the wall. #5180 (by design): the tap is now
    // refused at generate, before a path exists for the post.
    let msg = tap_refusal(1.5, None);
    assert!(msg.contains("the hole at (0.000, 0.000) is not drilled yet") && msg.contains("stands at z 20.000"), "{msg}");
    // Drilled ahead, the core laws still convict the tap (#266).
    let (world, _history) = drilled_tap_world(1.5, None);
    assert!(!blocking_warnings(&world).is_empty(), "the generator still convicts the tap");
    let sim = simulate_document(&world).expect("a fresh tap program simulates");
    assert!(sim.dev.gouge_cells > 0, "the tap's core cuts below the model around a Ø3 hole");
    assert!(sim.dev.max_gouge > 1.0, "the gouge runs down the hole wall: {:.3} mm", sim.dev.max_gouge);
}


#[test]
fn a_tap_in_a_tap_drill_hole_carries_no_blocking_warning() {
    // #266, the generator's half: its cutting laws judged the M6 tap's
    // feed in and out at the full Ø6 against a Ø5 hole wall
    // ("move 1/2 cuts past the finish surface"), which blocked the post
    // after the sim had been fixed. At the Ø4.917 core they are clean.
    let (world, _history) = tapped_world(2.5);
    assert_eq!(blocking_warnings(&world), Vec::<String>::new(), "a tap on its tap-drill hole posts");
}

#[test]
fn a_tap_in_a_hole_under_its_minor_diameter_is_still_convicted() {
    // Ø4.6: under M6 x 1's basic minor diameter (Ø4.917) by more than
    // the gouge tolerance. The tap cannot cut its own pilot. #5180 (by
    // design): refused at generate, with the minor diameter to drill.
    let msg = tap_refusal(2.3, None);
    assert!(msg.contains("not drilled yet") && msg.contains("stands at z 20.000"), "{msg}");
    assert!(msg.contains("at least the 4.917 mm minor diameter"), "{msg}");
    let (world, _history) = drilled_tap_world(2.3, None);
    let warns = blocking_warnings(&world);
    assert!(warns.iter().any(|w| w.contains("cuts past the finish surface")), "convicted: {warns:?}");
    let sim = simulate_document(&world).expect("a fresh tap program simulates");
    assert!(sim.dev.gouge_cells > 0, "the core cuts the undersized wall");
}

#[test]
fn a_tap_deeper_than_its_hole_is_still_convicted() {
    // The Ø5 hole stops at z 8; the tap goes on to z 5, into solid
    // metal under the floor. #5180 (by design): refused at generate,
    // naming the floor that stands in the tap's way.
    let msg = tap_refusal(2.5, Some(HOLE_FLOOR - 3.0));
    assert!(msg.contains("not drilled yet") && msg.contains("stands at z 8.000") && msg.contains("lowest point at z 5.000"), "{msg}");
    let (world, _history) = drilled_tap_world(2.5, Some(HOLE_FLOOR - 3.0));
    let warns = blocking_warnings(&world);
    assert!(warns.iter().any(|w| w.contains("cuts past the finish surface")), "a tap past the hole's floor is convicted: {warns:?}");
    let sim = simulate_document(&world).expect("a fresh tap program simulates");
    assert!(sim.dev.gouge_cells > 0, "the tap cuts below the hole's floor");
}

#[test]
fn a_tap_with_no_hole_under_it_is_still_convicted() {
    // A hole record over solid metal (the model's hole is elsewhere,
    // here: a 0.5 mm slit): the tap would have to cut its own pilot.
    // #5180 (by design): refused at generate.
    let msg = tap_refusal(0.25, None);
    assert!(msg.contains("not drilled yet") && msg.contains("stands at z 20.000"), "a tap into solid metal is refused: {msg}");
    let (world, _history) = drilled_tap_world(0.25, None);
    let warns = blocking_warnings(&world);
    assert!(warns.iter().any(|w| w.contains("cuts past the finish surface")), "a tap into solid metal is convicted: {warns:?}");
}

#[test]
fn a_tap_whose_shank_rides_into_the_hole_is_still_convicted() {
    // #1289 review: an M6 tap with a Ø6 shank and a 4 mm thread length
    // (DIN 371 style) fed 12 mm into the Ø5 hole. The hole record says
    // Ø6 (the thread's nominal), so the reach law's shank check passes
    // it; the full-diameter run reports each feed move as a `Gouge`,
    // which hides its shank verdict. The core re-read drops the
    // `Gouge` and must carry the shank rubbing the thread crests in.
    let tap = catalog().into_iter().find(|(n, _)| *n == TAP).map(|(_, t)| t).expect("catalog tap");
    let tool = Tool { flute_len: 4.0, shank_d: 6.0, ..tap };
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 10.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: None,
        cycle: CycleChoice::Tap,
        peck: 0.0,
        dwell: 0.0,
        feed: 600.0,
        plunge_feed: 600.0,
        holes: vec![hole(3.0)],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    let (world, _history) = world_with_op(2.5, "TAP-M6-SHANK", tool, params);
    let warns = blocking_warnings(&world);
    assert!(warns.iter().any(|w| w.contains("shank/holder at move")), "a shank rubbing the thread crests blocks the post: {warns:?}");
}

#[test]
fn a_drill_at_its_own_diameter_keeps_the_full_verdict() {
    // The re-read is the Tap kind's only: a Ø6 drill in the same Ø5
    // hole is a real gouge and stays convicted.
    let tap = catalog().into_iter().find(|(n, _)| *n == TAP).map(|(_, t)| t).expect("catalog tap");
    let tool = Tool { kind: ToolKind::Drill, diameter: 6.0, pitch: 0.0, tip_angle: 118.0, ..tap };
    drill_case("DRILL-6", tool);
}

fn drill_case(name: &str, tool: Tool) {
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 10.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 600.0,
        plunge_feed: 600.0,
        holes: vec![hole(2.5)],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    let (world, _history) = world_with_op(2.5, name, tool, params);
    let warns = blocking_warnings(&world);
    assert!(warns.iter().any(|w| w.contains("cuts past the finish surface")), "a Ø6 drill in a Ø5 hole gouges: {warns:?}");
}
