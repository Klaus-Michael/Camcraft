//! #5445 (review of PR #5631): a 3D Pocket plunge that skips the plunge
//! law - a level entered from the air, a ring led in from the side - is
//! proved clear of the stock's convex hull, never of the stock's sliced
//! footprint alone. The slices miss a feature that stands between two of
//! them (a thin flange), and a face mill went down through it there.
//!
//! Gate map (#5445): covers app::operation (generate's Pocket3D arm,
//! pass_start_stock), motion::machining3d (ladder, level_side, hsm).
//! #7072: also cl::path::notes (an entry note is not lost coverage).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{cube, Mesh, Point3};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{PassStart, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

/// The suite's 10 mm end mill, marked not centre-cutting: a face mill.
const TOOL: &str = "EM-1000-4FL";
const FM: &str = "FM";
const R: f64 = 5.0;
/// The part and the stock body are 40 x 40 about the origin; the part
/// stands to Z 20 and the stock to Z 60.
const HALF: f64 = 20.0;
const TOP: f64 = 20.0;
const STOCK_TOP: f64 = 60.0;
/// The flange: 1 mm of stock at Z 30..31, out to Y -35 on the -Y side only
/// (the side where the plan starts each level). No slice of the 16-slice
/// footprint lands in it.
const FLANGE: (f64, f64, f64) = (-35.0, 30.0, 31.0);

/// The part under a stock copied from a body with the flange (`flanged`)
/// or without it, and the face mill.
fn world(flanged: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-HALF, -HALF, 0.0), Point3::new(HALF, HALF, TOP))));
    let mut f = cube(Point3::new(-HALF, -HALF, 0.0), Point3::new(HALF, HALF, STOCK_TOP)).facets.to_vec();
    if flanged {
        let (y, z0, z1) = FLANGE;
        f.extend(cube(Point3::new(-HALF, y, z0), Point3::new(HALF, HALF, z1)).facets.iter().cloned());
    }
    h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(f)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, FM, Tool { center_cutting: false, ..t }).expect("tool"));
    (world, h)
}

/// Rings started Outside from the stock top down to the part top, in four
/// levels: Z 50, 40, 30 and 20. The last two go down past the flange top.
fn rough(strategy: PocketStrategy) -> OpParams {
    OpParams::Pocket3D {
        pass_start: PassStart::Outside,
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(STOCK_TOP + 20.0),
        retract_z: None,
        top_z: Height::fixed(STOCK_TOP),
        bottom_z: Height::fixed(TOP),
        stepdown: 10.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

fn generated(world: &World, h: &mut History, params: OpParams) -> Result<Toolpath, String> {
    h.execute(world, CreateOperation::new(world, "Rough", FM, SrcRef::Entity("part".into()), params).expect("op"));
    let g = GenerateOperation::new(world, "Rough").map_err(|e| e.to_string())?;
    h.execute(world, g);
    let e = model::find_by_name(world, "Rough").expect("op");
    Ok(model::toolpath_of(world, &e).expect("cached path").path.clone())
}

/// The axial descents (a rapid or a plunge straight down) that end under
/// the flange top with the tool's disc over the flange: each one goes down
/// through the flange's metal.
fn descents_through_the_flange(path: &Toolpath) -> Vec<(f64, f64, f64)> {
    let (y0, _, z1) = FLANGE;
    path.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Feed && m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y)
        .filter(|m| m.to.z < m.from.z - 1e-6 && m.to.z < z1 - 1e-6)
        .filter(|m| {
            let dx = (m.to.x.abs() - HALF).max(0.0);
            let dy = (y0 - m.to.y).max(m.to.y + HALF).max(0.0);
            dx.hypot(dy) < R - 1e-6
        })
        .map(|m| (m.to.x, m.to.y, m.to.z))
        .collect()
}

/// How many axial plunges go down in the air beside the stock body.
fn air_plunges(path: &Toolpath) -> usize {
    path.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < STOCK_TOP - 1e-6)
        .filter(|m| (m.to.x.abs() - HALF).max(0.0).hypot((m.to.y.abs() - HALF).max(0.0)) >= R)
        .count()
}

/// The flange is in the stock's hull and in none of its footprint's
/// slices, on the side where each level starts. No level is entered
/// through it by a plunge that skips the plunge law: the start is not
/// proved clear of the hull, so the face mill takes its own entry law
/// there (the ramp, named) - or the operation is refused by name. It never
/// goes straight down onto the flange, and the path does not say that the
/// level is entered from the air.
#[test]
fn a_face_mill_never_goes_down_through_a_flange_between_two_slices() {
    for strategy in [PocketStrategy::OffsetRings, PocketStrategy::Waterline] {
        let (w, mut h) = world(true);
        match generated(&w, &mut h, rough(strategy)) {
            Ok(path) => {
                let hits = descents_through_the_flange(&path);
                assert!(hits.is_empty(), "{strategy:?}: descents through the flange at {hits:?}; notes {:?}", path.notes);
                assert_eq!(air_plunges(&path), 0, "{strategy:?}: no plunge beside the stock body on the flange's side: {:?}", path.notes);
                assert!(!path.notes.iter().any(|n| n == camcraft_app::machining3d::AIR_ENTRY), "{strategy:?}: {:?}", path.notes);
                assert!(path.notes.iter().any(|n| n.contains("may not plunge into solid")), "{strategy:?}: the plunge law answers: {:?}", path.notes);
            }
            Err(why) => assert!(why.contains(camcraft_motion::approach::CENTER_CUT_REFUSAL), "{strategy:?}: refused, but not by the plunge law: {why}"),
        }
    }
}

/// The contrast: the same stock with no flange is its own hull, and each
/// level is entered from the air as before - the hull costs a prismatic
/// stock nothing.
#[test]
fn a_plain_stock_body_keeps_its_entries_from_the_air() {
    for strategy in [PocketStrategy::OffsetRings, PocketStrategy::Waterline] {
        let (w, mut h) = world(false);
        let path = generated(&w, &mut h, rough(strategy)).unwrap_or_else(|e| panic!("{strategy:?}: {e}"));
        assert!(path.notes.iter().any(|n| n == camcraft_app::machining3d::AIR_ENTRY), "{strategy:?}: {:?}", path.notes);
        // #7072: an entry note is information; it leaves no material, so the
        // path has no lost-coverage note and does not read incomplete.
        assert!(path.lost.is_empty() && !path.lost_coverage(), "{strategy:?}: {:?} lost {:?}", path.notes, path.lost);
        assert!(air_plunges(&path) >= 4, "{strategy:?}: one entry from the air for each of the four levels");
        for n in &path.notes {
            assert!(!n.contains("may not plunge into solid"), "{strategy:?}: {n}");
        }
    }
}
