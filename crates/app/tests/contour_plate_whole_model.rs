//! #6534: a whole-model outside 2D Contour of the public plate (about 117k facets, 15k distinct
//! vertex heights from its modelled threads) used to spin for over half an hour in the depth
//! ladder. It now generates; the plane-read bound itself is pinned in camcraft-motion
//! (`contour_depth_budget_tests`). The wall-clock limit here is a loose backstop only.
//!
//! Gate map: covers app::commands (GenerateOperation) over camcraft_motion::machining2d::contour_whole.
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-1200-2FL";

#[test]
fn plate_outside_contour_whole_model_generates() {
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
    let p = OpParams::Contour {
        stock_to_leave: 0.0,
        floor_stock: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 20.5),
        retract_z: Height::of(HeightReference::TopOfStock, 13.5),
        top_z: Height::of(HeightReference::TopOfModel, 0.0),
        bottom_z: Height::of(HeightReference::BottomOfModel, -0.5),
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
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        picks: Default::default(),
        finish: None,
        finish_feed: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Entity(name), p).expect("create"));
    let t = std::time::Instant::now();
    let g = GenerateOperation::new(&world, "Op1").expect("the whole-model outside contour of the plate generates");
    h.execute(&world, g);
    eprintln!("plate generate: {:?}", t.elapsed());
    let e = camcraft_app::model::find_by_name(&world, "Op1").expect("op");
    let path = &camcraft_app::model::toolpath_of(&world, &e).expect("a cached path: a named refusal fails here").path;
    assert!(path.moves.iter().any(|m| m.kind == camcraft_app::cl::MoveKind::Feed), "the contour cuts");
    assert!(t.elapsed().as_secs() < 120, "generate took {:?}", t.elapsed());
}

/// #7026: the issue's outside contour (2 mm steps from the model top to 8 mm below it,
/// plunge entry) with a linear 8 mm and an arc 3 mm lead. The seam of every level sits on
/// the corner arc about the model's sharp corner (44, 0): one chord of that arc stayed a
/// line before the fix and came 0.0050 mm inside the cutter radius at each level where the
/// wall stands - the four "cuts past the finish surface" warnings. Every feed near that
/// corner now keeps the full 6 mm radius off it, and no Gouge stays.
#[test]
fn plate_outside_contour_keeps_the_radius_at_its_seam_corner() {
    let corner = (44.0_f64, 0.0_f64);
    for (label, lead) in [("linear 8", Lead::Linear { length: 8.0 }), ("arc 3", Lead::Arc { radius: 3.0 })] {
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
        let p = OpParams::Contour {
            stock_to_leave: 0.0,
            floor_stock: 0.0,
            clearance_z: Height::of(HeightReference::TopOfStock, 20.5),
            retract_z: Height::of(HeightReference::TopOfStock, 13.5),
            top_z: Height::of(HeightReference::TopOfModel, 0.0),
            bottom_z: Height::of(HeightReference::TopOfModel, -8.0),
            stepdown: 2.0,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            side: Side::Outside,
            lead,
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 5.0,
            tab_height: 1.0,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            links: Links::PLANAR,
            chain_overrides: Vec::new(),
            picks: Default::default(),
            finish: None,
            finish_feed: None,
        };
        h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Entity(name), p).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate"));
        let e = camcraft_app::model::find_by_name(&world, "Op1").expect("op");
        let tp = camcraft_app::model::toolpath_of(&world, &e).expect("path");
        let gouges: Vec<_> = tp.warnings.iter().filter(|w| matches!(w, camcraft_app::verify::Warning::Gouge { .. })).collect();
        assert!(gouges.is_empty(), "{label}: {gouges:?}");
        // Each wall level's seam: the feed that starts the ring on the corner arc.
        let mut seams = 0;
        let mut worst = 0.0_f64;
        for m in &tp.path.moves {
            if m.kind != camcraft_app::cl::MoveKind::Feed || m.from.z > 13.0 + 1e-9 || (m.from.z - m.to.z).abs() > 1e-9 {
                continue;
            }
            let sink = match &m.arc {
                // An arc about the corner (its centre on the 1 nm lattice): its nearest
                // approach to the corner is its radius less the centre's offset.
                Some(a) if (a.center.x - corner.0).hypot(a.center.y - corner.1) < 1e-5 => {
                    let off = (a.center.x - corner.0).hypot(a.center.y - corner.1);
                    6.0 - ((m.from.x - a.center.x).hypot(m.from.y - a.center.y) - off)
                }
                Some(_) => continue,
                None => {
                    let (ax, ay, dx, dy) = (m.from.x, m.from.y, m.to.x - m.from.x, m.to.y - m.from.y);
                    let dd = dx * dx + dy * dy;
                    let t = if dd > 0.0 { (((corner.0 - ax) * dx + (corner.1 - ay) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
                    6.0 - (corner.0 - ax - dx * t).hypot(corner.1 - ay - dy * t)
                }
            };
            if (m.from.x - 44.4894).hypot(m.from.y + 5.9800) < 1e-3 && m.arc.is_some() {
                seams += 1;
            }
            worst = worst.max(sink);
        }
        assert_eq!(seams, 4, "{label}: the seam piece of each wall level (z 13, 11, 9, 7) is an arc");
        assert!(worst < 1e-5, "{label}: a feed comes {worst:.6} mm inside the cutter radius at the corner");
    }
}
