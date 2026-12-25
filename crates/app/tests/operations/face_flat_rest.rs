//! #8271: a Face says what the flat at its tool's tip leaves above Cut Z, as
//! lost coverage: beside an edge that the flat does not reach, for one row
//! as for many, and beside a bridged hole. A limit in a refusal is a value
//! that is accepted.
//!
//! Provenance: the issue's own cases (plain cutter geometry); no vendor
//! material.
//!
//! Gate map (#8271): covers app::operation::face_beside,
//! motion::machining2d::face_flat, app::commands::face_to_size.

use super::face_stepover::{FACE_MILL, face, indexable_job, mill};
use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, FaceToSize, FaceToSizeSpec, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind};
use flecs_ecs::prelude::World;

/// A bull-nose of `d` mm with the corner radius `r`.
fn bull(d: f64, r: f64) -> Tool {
    Tool { kind: ToolKind::BullNose, diameter: d, corner_r: r, ..mill("EM-1000-4FL") }
}

/// Generate `op` and take its cached path.
fn path_of(world: &World, h: &mut History, op: &str) -> Toolpath {
    h.execute(world, GenerateOperation::new(world, op).expect("generates"));
    let e = model::find_by_name(world, op).expect("op");
    model::toolpath_of(world, &e).expect("cached path").path.clone()
}

/// A 40 mm long stock, `width` wide (Y 0 to `width`), faced to Z 10 at a
/// 2 mm stepover, with a wall along its high Y edge when `walled`.
fn faced(tool: Tool, width: f64, walled: bool) -> Toolpath {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    if walled {
        let wall = cube(Point3::new(-10.0, width, 0.0), Point3::new(50.0, width + 5.0, 14.0));
        h.execute(&world, ImportModel::from_mesh("wall", wall));
    }
    let at = Location { pos: Point3::new(20.0, width * 0.5, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: width, dz: 12.0 }, at).expect("stock"));
    h.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "F", "T", SrcRef::Stock, face(Some(2.0))).expect("create"));
    path_of(&world, &mut h, "F")
}

fn says(path: &Toolpath, words: &str) -> bool {
    path.lost.iter().any(|n| n.contains(words)) && path.notes.iter().any(|n| n.contains(words))
}

#[test]
fn one_row_of_a_bull_nose_with_no_flat_says_the_ridge_it_leaves() {
    // R5 on 9 mm: 5 - sqrt(25 - 4.5^2) = 2.821 mm at each edge.
    let path = faced(bull(10.0, 5.0), 9.0, false);
    assert!(says(&path, "a ridge up to 2.821 mm high and 4.50 mm wide stays above Cut Z"), "{:?} {:?}", path.lost, path.notes);
}

#[test]
fn a_bull_nose_row_held_at_a_wall_says_its_corner_ridge() {
    // One row and many: the flat stops one corner radius short of the wall.
    for width in [9.0, 30.0] {
        let path = faced(bull(10.0, 1.0), width, true);
        assert!(says(&path, "stays above Cut Z along an edge of the face"), "{width}: {:?} {:?}", path.lost, path.notes);
    }
}

#[test]
fn a_flat_that_reaches_every_edge_says_nothing() {
    for (tool, width, walled) in [
        (bull(10.0, 1.0), 30.0, false),
        (bull(10.0, 1.0), 8.0, false),
        (mill("EM-1000-4FL"), 30.0, true),
        (mill("EM-1000-4FL"), 9.0, true),
    ] {
        let (kind, r) = (tool.kind, tool.corner_r);
        let path = faced(tool, width, walled);
        assert!(!path.lost_coverage(), "{kind:?} R{r} on {width}: {:?}", path.lost);
    }
}

/// A 200 x 160 x 16 plate about the origin with a 40 x 40 hole through it.
fn plate() -> Mesh {
    let bar = |x0: f64, y0: f64, x1: f64, y1: f64| cube(Point3::new(x0, y0, 0.0), Point3::new(x1, y1, 16.0)).facets.to_vec();
    Mesh::from_facets(
        [
            bar(-100.0, -80.0, 100.0, -20.0),
            bar(-100.0, 20.0, 100.0, 80.0),
            bar(-100.0, -20.0, -20.0, 20.0),
            bar(20.0, -20.0, 100.0, 20.0),
        ]
        .concat(),
    )
}

/// The plate faced to its top with `tool`, 4 mm deep in one level.
fn plate_faced(tool: Tool, step: f64) -> Toolpath {
    let (world, mut h) = indexable_job(FACE_MILL[0], FACE_MILL[1], 40.0, 4.0, Some(plate()));
    h.execute(&world, AddTool::new(&world, "C", tool).expect("tool"));
    let mut p = face(Some(step));
    if let OpParams::Face { cut_z, top_z, stepdown, .. } = &mut p {
        (*cut_z, *top_z, *stepdown) = (Height::fixed(16.0), Some(Height::fixed(20.0)), Some(4.0));
    }
    h.execute(&world, CreateOperation::new(&world, "G", "C", SrcRef::Entity("wall".into()), p).expect("create"));
    let path = path_of(&world, &mut h, "G");
    assert!(path.notes.iter().any(|n| n.contains("lifted over the region's holes")), "the hole is bridged: {:?}", path.notes);
    path
}

#[test]
fn a_tool_with_a_narrow_flat_says_the_strip_it_leaves_beside_a_bridged_hole() {
    // The lead-angle mill is 60 mm wide at the top of its cut and 48.4 mm
    // flat: the rows stop 30 mm from the hole and the flat 5.8 mm short of
    // it. It is marked centre-cutting, for it plunges beside the hole.
    let (world, _h) = indexable_job(FACE_MILL[0], FACE_MILL[1], 40.0, 4.0, None);
    let mill45 = model::find_by_name(&world, "T").and_then(|e| model::tool_of(&world, &e)).expect("mill");
    let lead = Tool { center_cutting: true, ..mill45 };
    for (tool, step, why) in [(lead, 40.0, "its lead angle"), (bull(10.0, 1.0), 8.0, "its corner radius")] {
        let path = plate_faced(tool, step);
        assert!(says(&path, "beside the bridged holes stays above Cut Z"), "{:?} {:?}", path.lost, path.notes);
        assert!(says(&path, why), "{why}: {:?}", path.lost);
    }
    assert!(!plate_faced(mill("EM-1000-4FL"), 5.0).lost_coverage(), "a square end mill is tangent to this hole");
}

#[test]
fn the_stepover_limit_that_face_to_size_names_is_accepted() {
    // The flat is 6 - 2 * 0.2221 = 5.5558 mm: the text says 5.555, not 5.556.
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "T", bull(6.0, 0.2221)).expect("tool"));
    let ask = |stepover: f64| {
        let s = FaceToSizeSpec::new(None, "T".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, stepover, true, 900.0, 250.0);
        FaceToSize::new(&world, &s).map(|_| ()).map_err(|e| e.to_string())
    };
    let why = ask(5.6).expect_err("wider than the flat");
    let named = why.split_once("in one row (").and_then(|(_, t)| t.split_once(" mm)")).map(|(v, _)| v.to_owned()).expect("a limit");
    assert_eq!(named, "5.555", "{why}");
    let limit: f64 = named.parse().expect("a number");
    assert_eq!(ask(limit), Ok(()), "the named limit is accepted");
}
