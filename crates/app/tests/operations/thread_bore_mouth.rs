//! #5260 (PR #5267 review finding 3): a valid internal thread verifies and
//! posts against the smooth-bore solid itself, at a round blind bore whose
//! top face carries triangles in the crest's path with no rim vertex, and
//! at a blind bore that a side slot opens over its upper 6 mm. The three
//! negative controls the issue names still hold the post: a helix past the
//! model's major circle, a cut below the blind floor, and a cut into
//! adjacent material at the mouth.
//!
//! Bounds the grant allows, recorded and asserted below: radially, the
//! cutter's reach (tip radius from the axis plus the tool radius) stays
//! within the major circle, minor 5 + 0.5413 x pitch 1 = 5.5413 mm;
//! axially, the tip stays between the programmed floor (Z 12, 2 mm above
//! the blind floor at Z 10) and the clearance plane.
//!
//! Gate map (#5260): covers app::operation::generate (the Thread verify),
//! app::operation::thread_rims (thread_bores), app::posting
//! (verification_gate, post_setup_unwritten), sim::verify::solid,
//! sim::verify::thread_bore, sim::verify::thread_opening.
//! Lane shape (M4.4): runs in seconds.
//!
//! Provenance: our own synthetic solids over our own laws; the 0.5413 x
//! pitch radial depth is ISO 724's, as the generator cites it.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const TOP: f64 = 20.0;
/// The bore's blind floor, and the programmed thread floor 2 mm above it.
const BORE_FLOOR: f64 = 10.0;
const THREAD_FLOOR: f64 = 12.0;
/// The slot's floor: it opens the bore over its upper 6 mm.
const SLOT_FLOOR: f64 = 14.0;
/// The bore's (minor) radius, and the thread's major circle at pitch 1.
const MINOR: f64 = 5.0;
const MAJOR: f64 = MINOR + 0.5413;
/// A ring of top-face vertices between the minor and major circles.
const RING: f64 = 5.25;
pub(super) const SIDES: usize = 96;
/// The rim vertex the slot's +Y wall starts at (30 degrees): the slot is
/// 2 x MINOR x sin 30 = 5 mm wide, its walls on rim vertices.
const SLOT_K: usize = 8;
const HALF: f64 = 20.0;

/// Facets wound by their wanted outward normal.
pub(super) struct Shell(pub(super) Vec<Triangle>);

impl Shell {
    fn tri(&mut self, a: Point3, b: Point3, c: Point3, want: Point3) {
        let n = (b - a).cross(c - a);
        self.0.push(if n.dot(want) >= 0.0 { Triangle::new(a, b, c) } else { Triangle::new(a, c, b) });
    }

    pub(super) fn quad(&mut self, a: Point3, b: Point3, c: Point3, d: Point3, want: Point3) {
        self.tri(a, b, c, want);
        self.tri(a, c, d, want);
    }

    /// A planar simple polygon, given counter-clockwise in its own 2D
    /// coordinates, lifted to 3D by `lift`.
    fn polygon(&mut self, poly: &[(f64, f64)], lift: impl Fn((f64, f64)) -> Point3, want: Point3) {
        let ix = camcraft_app::vise::mesh::triangulate(poly).expect("a simple polygon");
        for [a, b, c] in ix {
            self.tri(lift(poly[a]), lift(poly[b]), lift(poly[c]), want);
        }
    }
}

fn ang(k: usize) -> f64 {
    std::f64::consts::TAU * (k % SIDES) as f64 / SIDES as f64
}

pub(super) fn rim(r: f64, k: usize, z: f64) -> Point3 {
    Point3::new(r * ang(k).cos(), r * ang(k).sin(), z)
}

/// The block's square boundary on the ray of rim vertex `k`.
pub(super) fn sq(k: usize, z: f64) -> Point3 {
    let (x, y) = (ang(k).cos(), ang(k).sin());
    let s = x.abs().max(y.abs());
    Point3::new(HALF * x / s, HALF * y / s, z)
}

pub(super) const UP: (f64, f64, f64) = (0.0, 0.0, 1.0);
pub(super) const DOWN: (f64, f64, f64) = (0.0, 0.0, -1.0);

pub(super) fn dir(d: (f64, f64, f64)) -> Point3 {
    Point3::new(d.0, d.1, d.2)
}

pub(super) fn inward(k: usize) -> Point3 {
    let mid = ang(k) + std::f64::consts::PI / SIDES as f64;
    Point3::new(-mid.cos(), -mid.sin(), 0.0)
}

/// A 40 x 40 x [0, 20] block with a round blind bore of radius MINOR to
/// Z 10. Its top face is meshed through a ring at RING, so the triangles
/// from that ring outward have no vertex on the rim. Closed, outward.
fn ringed_block() -> Mesh {
    let mut s = Shell(Vec::new());
    for k in 0..SIDES {
        let j = k + 1;
        let (a0, a1, b0, b1) = (rim(MINOR, k, TOP), rim(MINOR, j, TOP), rim(RING, k, TOP), rim(RING, j, TOP));
        s.quad(a0, a1, b1, b0, dir(UP));
        s.quad(b0, b1, sq(j, TOP), sq(k, TOP), dir(UP));
        s.quad(a0, a1, rim(MINOR, j, BORE_FLOOR), rim(MINOR, k, BORE_FLOOR), inward(k));
        s.tri(Point3::new(0.0, 0.0, BORE_FLOOR), rim(MINOR, k, BORE_FLOOR), rim(MINOR, j, BORE_FLOOR), dir(UP));
        let (q0, q1) = (sq(k, TOP), sq(j, TOP));
        s.quad(q0, q1, sq(j, 0.0), sq(k, 0.0), Point3::new(q0.x + q1.x, q0.y + q1.y, 0.0));
        s.tri(Point3::new(0.0, 0.0, 0.0), sq(k, 0.0), sq(j, 0.0), dir(DOWN));
    }
    Mesh::from_facets(s.0)
}

/// The same block and bore, with a 5 mm slot from the bore's axis out of
/// the block's +X side, Z 14..20: the bore is open into the slot over its
/// upper 6 mm and round below. Closed, outward, every edge shared by two
/// facets.
fn slotted_block() -> Mesh {
    let mut s = Shell(Vec::new());
    let (top_k, low_k) = (SLOT_K, SIDES - SLOT_K);
    let v = |k: usize| rim(MINOR, k, 0.0);
    let (y8, x8) = (v(top_k).y, v(top_k).x);
    let (yl, xl) = (v(low_k).y, v(low_k).x);
    let in_slot = |k: usize| !(top_k..low_k).contains(&k);
    // Bore wall, floor fan.
    for k in 0..SIDES {
        let j = k + 1;
        let (b0, b1) = (rim(MINOR, k, BORE_FLOOR), rim(MINOR, j, BORE_FLOOR));
        s.tri(Point3::new(0.0, 0.0, BORE_FLOOR), b0, b1, dir(UP));
        if in_slot(k) {
            s.quad(rim(MINOR, k, SLOT_FLOOR), rim(MINOR, j, SLOT_FLOOR), b1, b0, inward(k));
        } else if k == top_k {
            // The wall facet beside the slot's +Y wall, split at the slot
            // floor so its edge meets the slot wall's.
            let c = rim(MINOR, k, SLOT_FLOOR);
            s.tri(b0, b1, c, inward(k));
            s.tri(c, b1, rim(MINOR, j, TOP), inward(k));
            s.tri(c, rim(MINOR, j, TOP), rim(MINOR, k, TOP), inward(k));
        } else if j == low_k {
            let c = rim(MINOR, j, SLOT_FLOOR);
            s.tri(b0, b1, c, inward(k));
            s.tri(b0, c, rim(MINOR, j, TOP), inward(k));
            s.tri(b0, rim(MINOR, j, TOP), rim(MINOR, k, TOP), inward(k));
        } else {
            s.quad(rim(MINOR, k, TOP), rim(MINOR, j, TOP), b1, b0, inward(k));
        }
    }
    // Slot walls (facing into the slot) and floor.
    let p = Point3::new;
    s.quad(p(x8, y8, SLOT_FLOOR), p(HALF, y8, SLOT_FLOOR), p(HALF, y8, TOP), p(x8, y8, TOP), p(0.0, -1.0, 0.0));
    s.quad(p(xl, yl, SLOT_FLOOR), p(HALF, yl, SLOT_FLOOR), p(HALF, yl, TOP), p(xl, yl, TOP), p(0.0, 1.0, 0.0));
    let mut floor: Vec<(f64, f64)> = Vec::new();
    for k in (0..=top_k).rev() {
        floor.push((v(k).x, v(k).y));
    }
    for k in (low_k..SIDES).rev() {
        floor.push((v(k).x, v(k).y));
    }
    floor.push((HALF, yl));
    floor.push((HALF, y8));
    s.polygon(&floor, |(x, y)| p(x, y, SLOT_FLOOR), dir(UP));
    // Top face: the square less the bore and the slot, one simple polygon.
    let mut top = vec![(HALF, y8), (HALF, HALF), (-HALF, HALF), (-HALF, -HALF), (HALF, -HALF), (HALF, yl)];
    for k in (top_k..=low_k).rev() {
        top.push((v(k).x, v(k).y));
    }
    s.polygon(&top, |(x, y)| p(x, y, TOP), dir(UP));
    // Outer walls; the +X wall is notched by the slot, in (y, z).
    s.quad(p(HALF, HALF, 0.0), p(-HALF, HALF, 0.0), p(-HALF, HALF, TOP), p(HALF, HALF, TOP), p(0.0, 1.0, 0.0));
    s.quad(p(-HALF, HALF, 0.0), p(-HALF, -HALF, 0.0), p(-HALF, -HALF, TOP), p(-HALF, HALF, TOP), p(-1.0, 0.0, 0.0));
    s.quad(p(-HALF, -HALF, 0.0), p(HALF, -HALF, 0.0), p(HALF, -HALF, TOP), p(-HALF, -HALF, TOP), p(0.0, -1.0, 0.0));
    let side = [(-HALF, 0.0), (HALF, 0.0), (HALF, TOP), (y8, TOP), (y8, SLOT_FLOOR), (yl, SLOT_FLOOR), (yl, TOP), (-HALF, TOP)];
    s.polygon(&side, |(y, z)| p(HALF, y, z), p(1.0, 0.0, 0.0));
    s.polygon(&[(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)], |(x, y)| p(x, y, 0.0), dir(DOWN));
    Mesh::from_facets(s.0)
}

fn hole(radius: f64, floor_z: f64) -> Hole {
    Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: TOP, floor_z, through: false, stepped: false }
}

pub(super) fn thread(h: Hole) -> OpParams {
    OpParams::Thread {
        break_through: None, clearance_z: Height::fixed(h.entry_z + 10.0), retract_z: None,
        top_z: Height::fixed(h.entry_z), bottom_z: None, infeed: 0.1, feed: 300.0, plunge_feed: 150.0,
        climb: true, holes: vec![h], pitch: None, hand: camcraft_app::cl::ThreadHand::Right,
        external: false, passes: camcraft_app::machining2d::ThreadPasses::default(),
        insert: None,
        picks: Default::default(),
    }
}

/// A 6 mm single-pitch thread mill, pitch 1, long enough for the hole.
fn thread_mill() -> Tool {
    Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(6.0, 1.0, 0.0, 25.0) }
}

/// #992: a thread mill is not centre-cutting, so the hole is opened ahead
/// by a Bore of the same hole with a flat end mill (`thread_mill_rim.rs`).
pub(super) fn open_ahead(world: &World, h: &mut History, hole: &Hole) {
    let d = 1.2 * hole.radius;
    let em = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog end mill");
    h.execute(world, AddTool::new(world, "OPEN-T", Tool { diameter: d, shank_d: d, flute_len: 30.0, ..em }).expect("open tool"));
    let bore = OpParams::Bore {
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        pass_start: camcraft_app::machining2d::PassStart::Auto,
        break_through: None,
        strategy: Default::default(),
        links: camcraft_app::links::Links::PLANAR,
        clearance_z: Height::fixed(hole.entry_z + 10.0),
        retract_z: None,
        top_z: Height::fixed(hole.entry_z),
        bottom_z: None,
        stock_to_leave: 0.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 150.0,
        climb: true,
        tolerance: 0.01,
        holes: vec![*hole],
        picks: Default::default(),
    };
    h.execute(world, CreateOperation::new(world, "OPEN", "OPEN-T", SrcRef::Entity("part".into()), bore).expect("create bore"));
    h.execute(world, GenerateOperation::new(world, "OPEN").expect("generate bore"));
}

/// The document: `part` (and any `other` solid beside it) as finish
/// targets, the hole opened ahead, and the Thread op `OP` generated.
fn document(part: Mesh, other: Option<Mesh>, h_: Hole) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part));
    if let Some(m) = other {
        h.execute(&world, ImportModel::from_mesh("other", m));
    }
    let loc = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, loc).expect("stock"));
    open_ahead(&world, &mut h, &hole(MINOR, h_.floor_z));
    h.execute(&world, AddTool::new(&world, "T", thread_mill()).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "OP", "T", SrcRef::Entity("part".into()), thread(h_)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    world
}

pub(super) fn op_blocking(world: &World) -> Vec<Warning> {
    let e = model::find_by_name(world, "OP").expect("op");
    model::toolpath_of(world, &e).expect("cached").warnings.into_iter().filter(Warning::blocks_post).collect()
}

/// The valid thread: verifies with no blocking finding, passes the post's
/// verification gate and posts; its cut stays inside the recorded bounds.
fn assert_posts(part: Mesh) {
    let world = document(part, None, hole(MINOR, THREAD_FLOOR));
    assert_eq!(op_blocking(&world), Vec::new());
    assert_eq!(camcraft_app::posting::verification_gate(&world), Vec::<String>::new());
    let e = model::find_by_name(&world, "OP").expect("op");
    let path = model::toolpath_of(&world, &e).expect("cached").path;
    let cuts: Vec<_> = path.moves.iter().filter(|m| m.feed.is_some()).collect();
    assert!(!cuts.is_empty(), "the helix is generated");
    let reach = cuts.iter().flat_map(|m| [m.from, m.to]).map(|p| p.x.hypot(p.y) + 3.0).fold(0.0, f64::max);
    let low = cuts.iter().flat_map(|m| [m.from.z, m.to.z]).fold(f64::INFINITY, f64::min);
    assert!(reach <= MAJOR + 1e-6, "radial bound: reach {reach} within the major circle {MAJOR}");
    assert!(reach > MINOR + 0.5, "the helix cuts the thread depth past the minor wall: reach {reach}");
    assert!(low >= THREAD_FLOOR - 1e-6, "axial bound: the tip stays at or above Z {THREAD_FLOOR}: {low}");
    camcraft_app::posting::post_setup_unwritten(&world).expect("the thread posts");
}

/// A control that must hold the post: a blocking finding on the op and a
/// closed verification gate.
fn assert_held(part: Mesh, other: Option<Mesh>, h: Hole, why: &str) {
    let world = document(part, other, h);
    assert!(!op_blocking(&world).is_empty(), "{why}: expected a blocking finding");
    assert!(!camcraft_app::posting::verification_gate(&world).is_empty(), "{why}: the post must be held");
}

/// A block standing on the top face beside the mouth, inside the cutter's
/// reach above the entry (the edge runs past Z 20).
fn adjacent() -> Mesh {
    cube(Point3::new(-8.0, -1.0, TOP), Point3::new(-5.3, 1.0, TOP + 3.0))
}

#[test]
fn a_round_blind_bore_with_a_rimless_mouth_face_verifies_and_posts() {
    assert_posts(ringed_block());
}

#[test]
fn a_side_open_blind_bore_verifies_and_posts() {
    assert_posts(slotted_block());
}

#[test]
fn the_three_negative_controls_hold_the_post_at_both_bores() {
    for (name, part) in [("round", ringed_block as fn() -> Mesh), ("side-open", slotted_block)] {
        // A helix 0.1 mm past the model's major circle (the hole declared wider).
        assert_held(part(), None, hole(MINOR + 0.1, THREAD_FLOOR), &format!("{name}: oversized helix"));
        // A thread run below the blind floor.
        assert_held(part(), None, hole(MINOR, BORE_FLOOR - 1.0), &format!("{name}: below the blind floor"));
        // A cut into adjacent material at the mouth.
        assert_held(part(), Some(adjacent()), hole(MINOR, THREAD_FLOOR), &format!("{name}: adjacent material"));
    }
}
