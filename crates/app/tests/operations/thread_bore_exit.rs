//! #7131: a Thread op in a through hole, at the default break-through, is
//! not held at the part's bottom face when that face is split by a circle
//! between the minor and the major circle. The triangles outside that
//! circle have no vertex on the rim; before #7306 the exit grant read only
//! a facet with such a vertex, and the last radial passes were held as
//! "cuts past the finish surface" with 0 gouge cells in the stock sim.
//! The case is the issue's: 3/8-16 UNC in a plate 18.542 mm high.
//! Controls: a helix past the major circle, and a solid under the exit,
//! still hold the post.
//!
//! Gate map (#7131): covers app::operation::generate (the Thread verify),
//! app::operation::thread_rims (thread_bores), app::posting
//! (verification_gate, post_setup_unwritten), sim::verify::solid,
//! sim::verify::thread_bore, sim::verify::thread_opening.
//! Lane shape (M4.4): runs in seconds.
//!
//! Provenance: our own synthetic solid over our own laws, with the
//! readings of the issue.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Mesh, Point3};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::thread_bore_mouth::{dir, inward, op_blocking, open_ahead, rim, sq, thread, Shell, DOWN, SIDES, UP};

const TOP: f64 = 18.542;
const MINOR: f64 = 3.96875;
const PITCH: f64 = 1.5875;
/// The circle that splits the exit face: between the minor circle and the
/// major circle (minor + 0.5413 x pitch = minor + 0.859).
const RING: f64 = MINOR + 0.4;

/// A 40 x 40 x [0, TOP] block with a round through bore of radius MINOR.
/// Its bottom face is meshed through a ring at RING. Closed, outward.
fn through_block() -> Mesh {
    let mut s = Shell(Vec::new());
    for k in 0..SIDES {
        let j = k + 1;
        s.quad(rim(MINOR, k, TOP), rim(MINOR, j, TOP), sq(j, TOP), sq(k, TOP), dir(UP));
        s.quad(rim(MINOR, k, TOP), rim(MINOR, j, TOP), rim(MINOR, j, 0.0), rim(MINOR, k, 0.0), inward(k));
        s.quad(rim(MINOR, k, 0.0), rim(MINOR, j, 0.0), rim(RING, j, 0.0), rim(RING, k, 0.0), dir(DOWN));
        s.quad(rim(RING, k, 0.0), rim(RING, j, 0.0), sq(j, 0.0), sq(k, 0.0), dir(DOWN));
        let (q0, q1) = (sq(k, TOP), sq(j, TOP));
        s.quad(q0, q1, sq(j, 0.0), sq(k, 0.0), Point3::new(q0.x + q1.x, q0.y + q1.y, 0.0));
    }
    Mesh::from_facets(s.0)
}

/// The block (and any `other` solid) as finish targets, stock to the part's
/// bottom, the hole opened to 2.5 mm below it, and the Thread op `OP`
/// generated at `radius` with the default break-through.
fn document(other: Option<Mesh>, radius: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", through_block()));
    if let Some(m) = other {
        h.execute(&world, ImportModel::from_mesh("other", m));
    }
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let xy = Point2::new(0.0, 0.0);
    open_ahead(&world, &mut h, &Hole { xy, radius: MINOR, entry_z: TOP, floor_z: -2.5, through: false, stepped: false });
    let mill = Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(6.096, PITCH, PITCH, 25.0) };
    h.execute(&world, AddTool::new(&world, "T", mill).expect("tool"));
    let hole = Hole { xy, radius, entry_z: TOP, floor_z: 0.0, through: true, stepped: false };
    let mut params = thread(hole);
    if let OpParams::Thread { pitch, .. } = &mut params {
        // A single-form mill cuts the pitch that the operation states.
        *pitch = Some(PITCH);
    }
    h.execute(&world, CreateOperation::new(&world, "OP", "T", SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    world
}

#[test]
fn a_through_thread_with_a_split_exit_face_verifies_and_posts() {
    let world = document(None, MINOR);
    assert_eq!(op_blocking(&world), Vec::new());
    assert_eq!(camcraft_app::posting::verification_gate(&world), Vec::<String>::new());
    let e = model::find_by_name(&world, "OP").expect("op");
    let path = model::toolpath_of(&world, &e).expect("cached").path;
    let cuts = path.moves.iter().filter(|m| m.feed.is_some());
    let low = cuts.flat_map(|m| [m.from.z, m.to.z]).fold(f64::INFINITY, f64::min);
    assert!(low < -0.5, "the thread runs into the break-through below the part: {low}");
    camcraft_app::posting::post_setup_unwritten(&world).expect("the thread posts");
}

#[test]
fn a_split_exit_face_still_holds_a_real_overcut() {
    let plate = cube(Point3::new(-15.0, -15.0, -4.0), Point3::new(15.0, 15.0, 0.0));
    for (why, other, radius) in [("oversized helix", None, MINOR + 0.1), ("a solid under the exit", Some(plate), MINOR)] {
        let world = document(other, radius);
        assert!(!op_blocking(&world).is_empty(), "{why}: expected a blocking finding");
        assert!(!camcraft_app::posting::verification_gate(&world).is_empty(), "{why}: the post must be held");
    }
}
