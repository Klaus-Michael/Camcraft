//! #1449: the setup sheet tells the operator to drill the entry holes of
//! an operation with pre-drilled entry first. It names each position the
//! current toolpath plunges down, the level reached there, and the
//! drilling operation and drill diameter behind the hole. A toolpath
//! that is not current gives no position; a toolpath that goes down no
//! drilled hole says so. An operation without the flag prints nothing.
//!
//! The block, drill and pocket fixtures are those of
//! `tests/predrilled_entry.rs` (cross-test-file imports are not the idiom
//! here). Provenance: our own fixtures; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::links::{Approach, Links};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_sheet;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

const TOP: f64 = 20.0;
/// The pocket's floor (a 20 x 20 closed pocket, 8 mm deep).
const FLOOR: f64 = 12.0;
/// Under the pocket's centre the part has a 6.2 mm square relief down to
/// here, so a drill tip below the pocket floor cuts only air of the part.
const RELIEF_FLOOR: f64 = 2.0;

fn flip(t: &Triangle) -> Triangle {
    Triangle::new(t.a, t.c, t.b)
}

/// The flat ring at `z` between the squares of half widths `outer` and
/// `inner`, facing up.
fn ring(outer: f64, inner: f64, z: f64, f: &mut Vec<Triangle>) {
    let sq = |h: f64| [(-h, -h), (h, -h), (h, h), (-h, h)];
    let (o, i) = (sq(outer), sq(inner));
    let p = |(x, y): (f64, f64)| Point3::new(x, y, z);
    for k in 0..4 {
        let n = (k + 1) % 4;
        f.push(Triangle::new(p(o[k]), p(o[n]), p(i[n])));
        f.push(Triangle::new(p(o[k]), p(i[n]), p(i[k])));
    }
}

/// A 40 x 40 x [-10, 20] block with the closed pocket and its relief.
fn block() -> Mesh {
    let mut f = Vec::new();
    let outer = cube(Point3::new(-20.0, -20.0, -10.0), Point3::new(20.0, 20.0, TOP));
    f.extend(outer.facets[4..12].iter().cloned());
    f.extend(outer.facets[0..2].iter().cloned());
    let walls = |lo: f64, hi: f64, half: f64, f: &mut Vec<Triangle>| {
        let c = cube(Point3::new(-half, -half, lo), Point3::new(half, half, hi));
        f.extend(c.facets[4..12].iter().map(flip));
    };
    let relief = 3.1;
    ring(20.0, 10.0, TOP, &mut f);
    walls(FLOOR, TOP, 10.0, &mut f);
    ring(10.0, relief, FLOOR, &mut f);
    walls(RELIEF_FLOOR, FLOOR, relief, &mut f);
    let c = cube(Point3::new(-relief, -relief, RELIEF_FLOOR), Point3::new(relief, relief, RELIEF_FLOOR + 1.0));
    f.extend(c.facets[0..2].iter().map(flip));
    Mesh::from_facets(f)
}

fn world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", block()));
    let at = Location { pos: Point3::new(0.0, 0.0, -10.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 30.0 }, at).expect("stock"));
    for name in ["DR-0400", "DR-0600", "EM-0400-2FL"] {
        h.execute(&world, AddTool::new(&world, name, super::catalog_tool(name)).expect("tool"));
    }
    (world, h)
}

/// One hole at the pocket's centre, tip at `tip`.
fn drill(tip: f64, radius: f64) -> OpParams {
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: TOP, floor_z: tip, through: false, stepped: false };
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    }
}

fn pocket(predrilled: bool) -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        stepover: 1.6,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: Some(Height::fixed(TOP + 2.0)),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(FLOOR),
        stepdown: 4.0,
        feed: 900.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        tilt: None,
        links: Links { approach: Approach { predrilled, ..Approach::DEFAULT }, ..Links::PLANAR },
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

fn create(world: &World, h: &mut History, name: &str, tool: &str, p: OpParams, generate: bool) {
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("block".into()), p).expect("create"));
    if generate {
        h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    }
}

/// The drill `D1` (tip Z, hole radius, tool) and then the pocket `P1`.
fn sheet(drill_op: (f64, f64, &str), predrilled: bool, generate_pocket: bool) -> String {
    let (world, mut h) = world();
    let (tip, r, tool) = drill_op;
    create(&world, &mut h, "D1", tool, drill(tip, r), true);
    create(&world, &mut h, "P1", "EM-0400-2FL", pocket(predrilled), generate_pocket);
    let text = setup_sheet::render(&world, None).expect("sheet");
    assert_eq!(text, setup_sheet::render(&world, None).expect("sheet"), "the sheet is deterministic");
    assert!(super::plain_floats_only(&text), "no scientific notation:\n{text}");
    text
}

/// The lines of the sheet between the row of `P1` and the next section.
fn under_pocket(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|l| !l.contains(" P1 "))
        .skip(1)
        .take_while(|l| l.starts_with("      "))
        .collect()
}

#[test]
fn a_pocket_down_a_drilled_hole_tells_the_operator_to_drill_it_first() {
    // DR-0600 to Z 5: the 4 mm tool has its 0.1 mm a side, and the hole
    // is open under the pocket floor - the pocket plunges down it.
    let text = sheet((5.0, 3.0, "DR-0600"), true, true);
    let lines = under_pocket(&text);
    assert_eq!(
        lines,
        vec![
            "      PRE-DRILLED ENTRY: drill these holes before this operation runs - the tool plunges down them",
            "      entry  1  X 0.000  Y 0.000  to Z 12.000  hole D 6.000 by D1 (DR-0600)",
        ],
        "{text}"
    );
    // The drill's own row comes before the pocket's row: program order.
    let at = |s: &str| text.find(s).unwrap_or(usize::MAX);
    assert!(at(" D1 ") < at(" P1 ") && at(" P1 ") < at("PRE-DRILLED ENTRY"), "{text}");
}

#[test]
fn a_pocket_without_the_flag_prints_no_pre_drilled_line() {
    let text = sheet((5.0, 3.0, "DR-0600"), false, true);
    assert!(!text.contains("PRE-DRILLED") && !text.contains("entry "), "{text}");
}

#[test]
fn a_hole_the_tool_does_not_fit_gives_no_entry_position() {
    // DR-0400 is no wider than the 4 mm tool: the generator keeps the
    // helix, so the sheet must not send the operator to drill for it.
    // Tip at Z 10: under the pocket floor, inside the drill's flute.
    let text = sheet((10.0, 2.0, "DR-0400"), true, true);
    assert_eq!(
        under_pocket(&text),
        vec!["      PRE-DRILLED ENTRY: asked, but the toolpath goes down no drilled hole - the entry of the operation stands"],
        "{text}"
    );
}

#[test]
fn a_toolpath_that_is_not_current_gives_no_entry_position() {
    let text = sheet((5.0, 3.0, "DR-0600"), true, false);
    assert_eq!(
        under_pocket(&text),
        vec![
            "      PRE-DRILLED ENTRY: drill the entry holes before this operation runs",
            "      ! the entry positions are not known - the toolpath is not current; generate the operation",
        ],
        "{text}"
    );
}

/// #8885: when the drill that made the entry hole is suppressed, the
/// entry line stays (the pocket still plunges there) and says that the
/// drill is suppressed and not in the program.
#[test]
fn a_suppressed_drill_says_it_is_suppressed_and_not_in_the_program() {
    let (world, mut h) = world();
    create(&world, &mut h, "D1", "DR-0600", drill(5.0, 3.0), true);
    create(&world, &mut h, "P1", "EM-0400-2FL", pocket(true), true);
    h.execute(&world, EditOperationParams::with_suppressed(&world, "D1", true).expect("suppress D1"));

    let text = setup_sheet::render(&world, None).expect("sheet");
    assert_eq!(text, setup_sheet::render(&world, None).expect("sheet"), "the sheet is deterministic");
    assert!(super::plain_floats_only(&text), "no scientific notation:\n{text}");
    assert_eq!(
        under_pocket(&text),
        vec![
            "      PRE-DRILLED ENTRY: drill these holes before this operation runs - the tool plunges down them",
            "      entry  1  X 0.000  Y 0.000  to Z 12.000  hole D 6.000 by D1 (DR-0600) - suppressed, not in the program",
        ],
        "{text}"
    );
}

/// #8885: with two drills at the same place and one of them suppressed,
/// the entry line names the unsuppressed drill in either program order.
#[test]
fn with_two_drills_at_one_place_the_entry_line_names_the_active_one() {
    for (suppressed, active) in [("D1", "D2"), ("D2", "D1")] {
        let (world, mut h) = world();
        create(&world, &mut h, "D1", "DR-0600", drill(5.0, 3.0), true);
        create(&world, &mut h, "D2", "DR-0600", drill(5.0, 3.0), true);
        create(&world, &mut h, "P1", "EM-0400-2FL", pocket(true), true);
        h.execute(
            &world,
            EditOperationParams::with_suppressed(&world, suppressed, true).expect("suppress drill"),
        );

        let text = setup_sheet::render(&world, None).expect("sheet");
        assert_eq!(
            under_pocket(&text),
            vec![
                "      PRE-DRILLED ENTRY: drill these holes before this operation runs - the tool plunges down them",
                &format!("      entry  1  X 0.000  Y 0.000  to Z 12.000  hole D 6.000 by {active} (DR-0600)"),
            ],
            "suppressed={suppressed} active={active}:\n{text}"
        );
    }
}
