//! #8220: one 3D Pocket with `rest_rough` and a helix entry on a plain
//! pyramid. The coarse leg and the rest leg each enter by helix; where two
//! of those helices pass over one another in XY they are 0.04 to 1.4 mm
//! apart in Z, so nothing is cut twice at one depth. Verify held the
//! program for 19 to 22 `crossing` findings all the same: law (a) read the
//! two arcs by their whole Z bands, not by their depths where they meet.
//! The pass must come out with no finding at all.
//!
//! Gate map (#8220): covers camcraft_app::operation (generate),
//! camcraft_motion::machining3d (rest leg, helix entry),
//! camcraft_sim::verify (crossing).
//!
//! Provenance: the issue's own made-up pyramid (an 80 mm square height
//! field, 2 mm grid) and cutter, built here. No vendor material.

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, ToolKind};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

/// Grid points per side and their spacing, mm.
const N: usize = 41;
const S: f64 = 2.0;

/// The pyramid's height at grid point (i, j): Z7 at the rim, rising to a
/// flat top at Z24 in the middle.
fn h(i: usize, j: usize) -> f64 {
    let m = (i as f64 / 20.0 - 1.0).abs().max((j as f64 / 20.0 - 1.0).abs());
    4.0 + 20.0 * (1.15 - m).clamp(0.0, 1.0)
}

/// The grid point (i, j) on top (`top`) or on the floor Z0, centred on
/// the origin.
fn p(i: usize, j: usize, top: bool) -> Point3 {
    Point3::new(i as f64 * S - 40.0, j as f64 * S - 40.0, if top { h(i, j) } else { 0.0 })
}

/// A closed solid: the height-field top, a flat floor and four walls.
fn pyramid() -> Mesh {
    let mut f = Vec::new();
    for j in 0..N - 1 {
        for i in 0..N - 1 {
            let (a, b, c, d) = ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1));
            let t = |q: (usize, usize), top| p(q.0, q.1, top);
            f.push(Triangle::new(t(a, true), t(b, true), t(c, true)));
            f.push(Triangle::new(t(a, true), t(c, true), t(d, true)));
            f.push(Triangle::new(t(a, false), t(c, false), t(b, false)));
            f.push(Triangle::new(t(a, false), t(d, false), t(c, false)));
        }
    }
    for k in 0..N - 1 {
        let n = N - 1;
        for (a, b) in [((k, 0), (k + 1, 0)), ((n, k), (n, k + 1)), ((k + 1, n), (k, n)), ((0, k + 1), (0, k))] {
            f.push(Triangle::new(p(a.0, a.1, false), p(b.0, b.1, false), p(b.0, b.1, true)));
            f.push(Triangle::new(p(a.0, a.1, false), p(b.0, b.1, true), p(a.0, a.1, true)));
        }
    }
    Mesh::from_facets(f)
}

/// The issue's flat end mill: D6.35, 25 mm of flute.
fn flat() -> camcraft_app::tools::Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog entry");
    t.kind = ToolKind::EndMill;
    t.diameter = 6.35;
    t.corner_r = 0.0;
    t.flute_len = 25.0;
    t.shank_d = 6.35;
    t.shank_len = 10.0;
    t
}

/// The issue's 3D Pocket: the seeded one with `strategy`, a helix entry,
/// `rest_rough` on, stepdown 6, stock to leave 0.5 and feed 800; its path
/// and verdict.
fn run(strategy: PocketStrategy) -> (Toolpath, Vec<Warning>) {
    let world = new_world();
    let mut h = History::default();
    let tool = flat();
    h.execute(&world, AddTool::new(&world, "flat", tool.clone()).expect("tool"));
    // The issue's fitted stock: 4 mm round the sides, 1 mm over the top.
    let stock = SetStock::new(&world, StockShape::Box { dx: 88.0, dy: 88.0, dz: 25.0 }, Location::default());
    h.execute(&world, stock.expect("box stock"));
    h.execute(&world, ImportModel::from_mesh("pyr", pyramid()));
    let mut params = operation::seed_params(OpType::Pocket3D.ordinal());
    operation::seed_for_tool(&world, &mut params, &tool);
    let OpParams::Pocket3D { strategy: s, entry, rest_rough, stepdown, stock_to_leave, feed, .. } = &mut params else {
        panic!("not a 3D Pocket: {params:?}");
    };
    (*s, *entry, *rest_rough, *stepdown, *stock_to_leave, *feed) = (strategy, Entry3D::Helix, true, 6.0, 0.5, 800.0);
    let cmd = CreateOperation::new(&world, "R", "flat", SrcRef::Entity("pyr".into()), params);
    h.execute(&world, cmd.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "R").expect("generate"));
    let e = model::find_by_name(&world, "R").expect("the pocket");
    let tp = model::toolpath_of(&world, &e).expect("its toolpath");
    (tp.path.clone(), tp.warnings.clone())
}

fn rest_pass_is_not_held(strategy: PocketStrategy) {
    let (path, warns) = run(strategy);
    let helices = path.moves.iter().filter(|m| m.arc.is_some() && m.from.z != m.to.z).count();
    assert!(helices > 0, "{strategy:?}: the pass enters by helix ({} moves)", path.moves.len());
    // Verify no longer holds the pass: no finding of any kind, crossing
    // or other.
    assert!(
        warns.is_empty(),
        "{strategy:?}: {} findings on {} moves ({} crossing), first {:?}",
        warns.len(),
        path.moves.len(),
        warns.iter().filter(|w| matches!(w, Warning::Crossing { .. })).count(),
        warns.iter().take(5).collect::<Vec<_>>()
    );
}

#[test]
fn zigzag_rest_helices_on_the_pyramid_are_not_held_for_crossing() {
    rest_pass_is_not_held(PocketStrategy::Zigzag);
}

#[test]
fn offset_rings_rest_helices_on_the_pyramid_are_not_held_for_crossing() {
    rest_pass_is_not_held(PocketStrategy::OffsetRings);
}
