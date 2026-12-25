//! #6548: the public plate (`interface_plate_y.step`), a Face and then the outside 2D Contour as
//! a user makes them: no level cuts only air, and the closed ring steps down without a rapid
//! to the clearance plane between its levels.
//! Provenance: the public plate in testdata and the issue's own settings; original test.
//! Gate map: covers app::operation (generate, top_stock), motion::machining2d (contour_whole, levels).

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::links::{Link, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-1200-2FL";
const TOOL_R: f64 = 6.0;
/// The stock box of the plate job: centre (22, 89.5), 48 x 183, Z -1 to 16.
const STOCK_X: (f64, f64) = (22.0 - 24.0, 22.0 + 24.0);
const STOCK_Y: (f64, f64) = (89.5 - 91.5, 89.5 + 91.5);
const STOCK_TOP: f64 = 16.0;

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 8.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 20.5),
        cut_z: Height::of(HeightReference::TopOfModel, 0.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// The outside Contour as the plate job states it; the level link is the new default, Auto.
fn contour() -> OpParams {
    OpParams::Contour {
        stock_to_leave: 0.0,
        floor_stock: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 20.5),
        retract_z: Height::of(HeightReference::TopOfStock, 13.5),
        top_z: Height::of(HeightReference::TopOfModel, 0.0),
        bottom_z: Height::of(HeightReference::TopOfModel, -8.0),
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 8.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::default(),
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: Links { level: Link::Auto, ..Links::PLANAR },
        chain_overrides: Vec::new(),
        picks: Default::default(),
        finish: None,
        finish_feed: None,
    }
}

fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}

#[test]
fn the_plate_contour_after_a_face_cuts_no_air_level_and_never_retracts_between_levels() {
    let world = new_world();
    let mut h = History::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    let imp = ImportModel::new(&path).expect("plate imports");
    let name = imp.name().to_string();
    h.execute(&world, imp);
    let loc = Location { pos: Point3::new(22.0, 89.5, -1.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 48.0, dy: 183.0, dz: 17.0 }, loc).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "Face", TOOL, SrcRef::Stock, face()).expect("face"));
    h.execute(&world, GenerateOperation::new(&world, "Face").expect("face generates"));
    h.execute(&world, CreateOperation::new(&world, "Contour", TOOL, SrcRef::Entity(name), contour()).expect("contour"));
    h.execute(&world, GenerateOperation::new(&world, "Contour").expect("the outside contour generates"));
    let read = |n: &str| {
        let e = camcraft_app::model::find_by_name(&world, n).expect("op");
        camcraft_app::model::toolpath_of(&world, &e).expect("a cached path").path
    };
    let (face_path, path) = (read("Face"), read("Contour"));

    // The Face's cut: every feed of it at or below the faced top clears the stock above it.
    let cuts: Vec<_> = face_path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    let cut_z = cuts.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    eprintln!("face cut z {cut_z}, {} feeds", cuts.len());
    // The stock the Face leaves, read on a 1 mm grid: the faced top where its cut reached, the
    // stock top where it did not.
    let top_at = |x: f64, y: f64| -> f64 {
        if x < STOCK_X.0 || x > STOCK_X.1 || y < STOCK_Y.0 || y > STOCK_Y.1 {
            return f64::NEG_INFINITY;
        }
        let cleared = cuts.iter().any(|m| seg_dist((x, y), (m.from.x, m.from.y), (m.to.x, m.to.y)) <= TOOL_R + 1e-3);
        if cleared { cut_z } else { STOCK_TOP }
    };
    // The cutter at (x, y) engages stock above `z` when a grid point of the stock within its
    // radius (less 0.05 mm, so the tangent wall of the part is not counted) stands higher.
    let engages = |x: f64, y: f64, z: f64| -> bool {
        (-6..=6).any(|i| {
            (-6..=6).any(|j| {
                let (gx, gy) = ((x + f64::from(i)).round(), (y + f64::from(j)).round());
                (gx - x).hypot(gy - y) < TOOL_R - 0.05 && top_at(gx, gy) > z + 1e-6
            })
        })
    };

    let feeds: Vec<_> = path.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Feed).collect();
    let (first, last) = (feeds.first().expect("cuts").0, feeds.last().expect("cuts").0);
    // Each level of the ring: some point of its horizontal feeds stands in stock.
    let mut levels: Vec<f64> = feeds.iter().filter(|(_, m)| (m.from.z - m.to.z).abs() < 1e-8).map(|(_, m)| m.to.z).collect();
    levels.sort_by(|a, b| b.total_cmp(a));
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    eprintln!("levels {levels:?}");
    assert!(!levels.is_empty(), "the contour cuts levels");
    for z in &levels {
        let in_stock = feeds
            .iter()
            .filter(|(_, m)| (m.to.z - z).abs() < 1e-6 && (m.from.z - z).abs() < 1e-6)
            .any(|(_, m)| engages(m.from.x, m.from.y, *z) || engages(m.to.x, m.to.y, *z));
        assert!(in_stock, "the level at Z{z} meets no stock after the Face (it cuts air)");
    }
    // The closed ring steps down in place: no rapid between the first and the last cut.
    let rapids: Vec<_> = path.moves[first..=last].iter().filter(|m| m.kind == MoveKind::Rapid).collect();
    eprintln!("rapids between cuts: {}", rapids.len());
    assert!(rapids.iter().all(|m| m.from.z.max(m.to.z) < STOCK_TOP + 1.0), "a rapid between levels lifts over the stock: {rapids:?}");
}
