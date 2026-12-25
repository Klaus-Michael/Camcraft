//! #5158 (closed as a duplicate of #5189): a Drill or a Bore down a
//! round hole that has a SMALLER through hole inside its own rim (a
//! counterbore over a bolt hole, a pocket over an oil hole) was convicted
//! at every cutting move, however far above the step it stopped. The
//! region of a containment kind is the part's silhouette plus a rim loop
//! per declared hole; the smaller hole runs through the part, so the
//! silhouette shows its loop inside the declared rim, and the gouge law
//! read that loop's edge as a wall on the axis of the hole the tool cuts.
//!
//! The #5189 rule (`hole_openings::opens_under`) leaves out a loop that
//! lies inside the declared circle when nothing of the part stands in
//! the hole between its floor and its mouth. These pin it on the #5158
//! shapes: the smaller hole is air; a core standing in a trepanned ring
//! is material and stays; and the solid law still reads the step under
//! the hole.
//!
//! Gate map (#5158): covers app::operation::material_source (the rim
//! loops of a containment region), app::operation::generate (the
//! containment verify), sim::verify (law (b), the solid law).
//! Lane shape (M4.4): runs in seconds.
//!
//! Provenance: our own fixtures (the `solid_part` harness) over our own
//! law; no vendor material.

use crate::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::{Point2, Region};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const C: (f64, f64) = (20.0, 20.0);
const N: usize = 96;
/// The pocket's floor: the step down to the smaller hole.
const STEP: f64 = 14.0;

/// What stands under the pocket's floor.
#[derive(Clone, Copy)]
enum Below {
    /// Nothing: a plain blind pocket.
    Solid,
    /// A through hole of this radius about this centre, inside the pocket's rim.
    Hole(f64, (f64, f64)),
}

/// A 40 x 40 block, z 0..20, with a round pocket (corners on `r`) from
/// the top down to z [`STEP`], and `below` under its floor.
fn block(r: f64, below: Below) -> Mesh {
    let o = rect(0.0, 0.0, 40.0, 40.0);
    let big = circle(C, r, N);
    let mut f: Vec<Triangle> = Vec::new();
    walls(&o, 0.0, 20.0, true, &mut f);
    cap(&o, Some(&big[..]), 20.0, true, &mut f);
    walls(&big, STEP, 20.0, false, &mut f);
    match below {
        Below::Solid => {
            cap(&big, None, STEP, true, &mut f);
            cap(&o, None, 0.0, false, &mut f);
        }
        Below::Hole(rs, at) => {
            let s = circle(at, rs, N);
            cap(&big, Some(&s[..]), STEP, true, &mut f);
            walls(&s, 0.0, STEP, false, &mut f);
            cap(&o, Some(&s[..]), 0.0, false, &mut f);
        }
    }
    Mesh::from_facets(f)
}

/// The block with a THROUGH hole of radius `r` and a loose core of
/// radius `core` standing in it on the same axis: a trepanned ring. The
/// core is material inside the declared hole.
fn trepanned(r: f64, core: f64) -> Mesh {
    let o = rect(0.0, 0.0, 40.0, 40.0);
    let (big, c) = (circle(C, r, N), circle(C, core, N));
    let mut f: Vec<Triangle> = Vec::new();
    walls(&o, 0.0, 20.0, true, &mut f);
    cap(&o, Some(&big[..]), 20.0, true, &mut f);
    walls(&big, 0.0, 20.0, false, &mut f);
    cap(&o, Some(&big[..]), 0.0, false, &mut f);
    walls(&c, 0.0, 20.0, true, &mut f);
    cap(&c, None, 20.0, true, &mut f);
    cap(&c, None, 0.0, false, &mut f);
    Mesh::from_facets(f)
}

fn hole(radius: f64) -> Hole {
    Hole { xy: Point2::new(C.0, C.1), radius, entry_z: 20.0, floor_z: STEP + 0.2, through: false, stepped: false }
}

/// A drill cycle down the pocket, its tip at `bottom`.
fn drill(radius: f64, bottom: f64) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(22.0),
        bottom_z: Some(Height::fixed(bottom)),
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 130.0,
        plunge_feed: 100.0,
        holes: vec![hole(radius)],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    }
}

/// A boring ride down the pocket to its declared floor.
fn bore(radius: f64) -> OpParams {
    OpParams::Bore {
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        pass_start: camcraft_app::machining2d::PassStart::Auto,
        break_through: None,
        strategy: Default::default(),
        links: camcraft_app::links::Links::PLANAR,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: None,
        stock_to_leave: 0.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 150.0,
        climb: true,
        tolerance: 0.01,
        holes: vec![hole(radius)],
        picks: Default::default(),
    }
}

fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

/// A 6 mm drill, long enough for the pocket.
fn drill_6() -> Tool {
    let mut d = catalog_tool("DR-0600");
    d.flute_len = 30.0;
    d
}

/// The world with `part` in its stock.
fn world_of(part: Mesh) -> (flecs_ecs::prelude::World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part));
    let loc = Location { pos: Point3::new(C.0, C.1, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, loc).expect("stock"));
    (world, h)
}

/// The blocking warnings of `params` run by `tool` on `part`.
fn verdict(part: Mesh, tool: Tool, params: OpParams) -> Vec<Warning> {
    let (world, mut h) = world_of(part);
    h.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "OP", "T", SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = model::find_by_name(&world, "OP").expect("op");
    model::toolpath_of(&world, &e).expect("cached").warnings.into_iter().filter(Warning::blocks_post).collect()
}

/// The region law (b) reads for `params` on `part` (the preview's outline).
fn region(part: Mesh, params: OpParams) -> Region {
    let (world, _h) = world_of(part);
    let op = camcraft_app::schema::Operation {
        tool: "T".into(),
        src: SrcRef::Entity("part".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false, spindle_rpm: None,
    };
    camcraft_app::operation::region_of(&world, &op).expect("the hole kind's region")
}

fn gouged(w: &[Warning]) -> bool {
    w.iter().any(|w| matches!(w, Warning::Gouge { .. }))
}

#[test]
fn a_matched_drill_and_a_matched_bore_in_a_plain_pocket_are_clean() {
    assert_eq!(verdict(block(3.0, Below::Solid), drill_6(), drill(3.0, STEP + 1.0)), Vec::new());
    assert_eq!(verdict(block(5.0, Below::Solid), catalog_tool("EM-0600-4FL"), bore(5.0)), Vec::new());
}

#[test]
fn a_matched_drill_over_a_smaller_coaxial_through_hole_is_clean() {
    // The pocket is D6 down to the step; a D3.6 hole runs on through the
    // part below it. The drill's tip stops a millimetre above the step.
    assert_eq!(verdict(block(3.0, Below::Hole(1.8, C)), drill_6(), drill(3.0, STEP + 1.0)), Vec::new());
}

#[test]
fn a_matched_drill_over_an_off_axis_through_hole_in_its_floor_is_clean() {
    // An oil hole through the pocket's floor, off the axis, inside the rim.
    let oil = Below::Hole(0.8, (C.0 + 1.5, C.1));
    assert_eq!(verdict(block(3.0, oil), drill_6(), drill(3.0, STEP + 1.0)), Vec::new());
}

#[test]
fn a_matched_bore_over_a_smaller_coaxial_through_hole_is_clean() {
    // A 6 mm end mill rides at 2 in a D10 pocket over a D6 through hole.
    assert_eq!(verdict(block(5.0, Below::Hole(3.0, C)), catalog_tool("EM-0600-4FL"), bore(5.0)), Vec::new());
}

#[test]
fn a_drill_into_the_step_still_convicts() {
    // The tip 2.5 mm under the step: the point's cone is 1.4 mm into the
    // ring of floor between the two holes at the smaller hole's rim.
    let w = verdict(block(3.0, Below::Hole(1.8, C)), drill_6(), drill(3.0, STEP - 2.5));
    assert!(gouged(&w), "a drill into the step's floor convicts: {w:?}");
}

#[test]
fn an_oversize_drill_in_the_stepped_hole_still_convicts() {
    // A 6 mm drill in a pocket modelled and declared at D5.6.
    let w = verdict(block(2.8, Below::Hole(1.8, C)), drill_6(), drill(2.8, STEP + 1.0));
    assert!(gouged(&w), "an oversize drill convicts: {w:?}");
}

#[test]
fn the_region_reads_a_through_hole_inside_the_rim_as_air_and_a_core_as_material() {
    let axis = Point2::new(C.0, C.1);
    let stepped = region(block(3.0, Below::Hole(1.8, C)), drill(3.0, STEP + 1.0));
    assert!(!stepped.contains(axis), "the smaller hole is air inside the declared hole, not an island");
    // A trepanned ring: the D10.2 hole is through and a D4 core stands in
    // it. The core's loop is an island of material: it stays.
    let core = region(trepanned(5.1, 2.0), drill(5.1, 5.0));
    assert!(core.contains(axis), "a core standing in the declared hole stays material");
}
