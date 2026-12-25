//! #2658: a whole-model 2D Contour starts the ring of an outline that grows
//! below Top Z at the first level where the stock stands in its reach, not
//! at Top Z. The part is a 20 x 20 boss (Z 5..15) on a 60 x 60 base
//! (Z 0..5); a near-net casting stands 2 mm round it (a 24 x 24 boss over a
//! 64 x 64 base up to Z 7). Before the fix the base ring cut from Z 12 down
//! (#2597's rule: material outside the part stands to Top Z), in air above
//! the casting's base. With a box stock over the whole part the material
//! does stand to Top Z, and the base ring keeps those levels.
//!
//! Gate map (#2658): covers app::operation (generate, the whole-model
//! Contour arm's stock solid, stock_top_law), motion::machining2d
//! (contour_whole_reach, contour_stock_start), sim::verify (plunge_stock_top).
//!
//! Provenance: our own stepped fixtures (`common::solid_part`); the 2.5D
//! Z-level rule of published machining practice. No vendor material.

use super::common::solid_part::{P2, cap, rect, walls};

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, SetStockSourceOnly};
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0600-4FL";
/// The Ø6 tool's radius.
const R: f64 = 3.0;
const TOP: f64 = 15.0;
/// The part's base half width; its ring line stands one radius off it.
const BASE: f64 = 30.0;

/// A boss of half width `boss` (from `step` up to `top`) on a base of half
/// width `base` (Z 0..`step`), centred at the origin, one closed shell.
fn stepped(base: f64, boss: f64, step: f64, top: f64) -> Mesh {
    let (o, b): (Vec<P2>, Vec<P2>) = (rect(-base, -base, base, base), rect(-boss, -boss, boss, boss));
    let mut f: Vec<Triangle> = Vec::new();
    walls(&o, 0.0, step, true, &mut f);
    cap(&o, None, 0.0, false, &mut f);
    cap(&o, Some(&b), step, true, &mut f);
    walls(&b, step, top, true, &mut f);
    cap(&b, None, top, true, &mut f);
    Mesh::from_facets(f)
}

fn contour_op() -> OpParams {
    OpParams::Contour {
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(TOP + 10.0),
        retract_z: Height::fixed(TOP + 5.0),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(0.0),
        stepdown: 3.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
        floor_stock: 0.0,
    }
}

/// A whole-part Contour over the stepped part in `stock`: the cached path
/// and the app's own verify warnings.
fn generate(stock: Option<Mesh>) -> (Toolpath, Vec<Warning>) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", stepped(BASE, 10.0, 5.0, TOP)));
    match stock {
        Some(casting) => {
            h.execute(&world, ImportModel::from_mesh("casting", casting));
            let shape = StockShape::FromModel { source: "casting".into() };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
            h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
        }
        None => {
            let shape = StockShape::Box { dx: 70.0, dy: 70.0, dz: TOP };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        }
    }
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let op = CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), contour_op());
    h.execute(&world, op.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let e = model::find_by_name(&world, "C1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    (tp.path.clone(), tp.warnings.clone())
}

/// The Z of each level feed pass on the base's ring (both ends one radius
/// off the base's square), descending.
fn base_ring_levels(path: &Toolpath) -> Vec<f64> {
    let on = |x: f64, y: f64| (x.abs().max(y.abs()) - (BASE + R)).abs() < 1e-3;
    let mut zs: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9)
        .filter(|m| on(m.from.x, m.from.y) && on(m.to.x, m.to.y))
        .map(|m| m.to.z)
        .collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    zs
}

#[test]
fn the_base_ring_starts_where_a_near_net_casting_stands_in_its_reach() {
    let (path, warns) = generate(Some(stepped(BASE + 2.0, 12.0, 7.0, TOP)));
    assert!(!path.moves.is_empty(), "{:?}", path.notes);
    // The casting's base stands to Z 7: the first level under it is Z 6,
    // one stepdown or less under the casting there. Over it only the
    // casting's boss stands, out of the base ring's reach.
    assert_eq!(base_ring_levels(&path), vec![6.0, 3.0, 0.0], "{:?}", path.notes);
    // The plunge to Z 6 bites 1 mm into the casting's base: the depth law
    // re-reads it against the casting under the tool, not its Z 15 top.
    assert_eq!(warns, Vec::new());
}

#[test]
fn a_box_stock_over_the_whole_part_keeps_the_base_ring_from_top_z() {
    let (path, warns) = generate(None);
    assert_eq!(base_ring_levels(&path), vec![12.0, 9.0, 6.0, 3.0, 0.0], "{:?}", path.notes);
    assert_eq!(warns, Vec::new());
}
