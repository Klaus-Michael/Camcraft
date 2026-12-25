//! Provenance: issue #7129 - machine-tool handbook point geometry of an 82 degree countersink drill on an original synthetic countersunk plate.
//! Gate map: covers app::operation::generate, sim::verify::section.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

/// The plate: 20 x 20, Z 0 to [`TOP`], a through bore of [`BORE`] and a
/// countersink of half angle [`HALF`] opening to [`CS_R`] at the top.
const TOP: f64 = 18.0;
const BORE: f64 = 2.5;
const CS_R: f64 = 3.8;
const HALF: f64 = 41.0;
const SEGS: usize = 64;
const OUTER: f64 = 10.0;

/// The cone's slope: radius per mm of height above its apex.
fn k() -> f64 {
    HALF.to_radians().tan()
}

/// Z where the countersink cone meets the bore.
fn junction_z() -> f64 {
    TOP - (CS_R - BORE) / k()
}

/// Z of the cone's apex: the plunge depth the issue's Done means names.
fn apex_z() -> f64 {
    junction_z() - BORE / k()
}

/// Revolve the closed meridian of the countersunk plate into one shell.
fn countersunk_plate() -> Mesh {
    let j = junction_z();
    let meridian = [
        (OUTER, 0.0),
        (OUTER, TOP),
        (CS_R, TOP),
        (BORE, j),
        (BORE, 0.0),
        (OUTER, 0.0),
    ];
    let point = |j: usize, radius: f64, z: f64| {
        let angle = std::f64::consts::TAU * j as f64 / SEGS as f64;
        Point3::new(radius * angle.cos(), radius * angle.sin(), z)
    };
    let mut facets = Vec::new();
    for segment in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (segment[0], segment[1]);
        for j in 0..SEGS {
            let (a1, a2, b1, b2) = (point(j, ra, za), point(j + 1, ra, za), point(j, rb, zb), point(j + 1, rb, zb));
            facets.push(Triangle::new(a1, a2, b2));
            facets.push(Triangle::new(a1, b2, b1));
        }
    }
    Mesh::from_facets(facets)
}

/// The issue's tool: a 12.7 drill whose point is exactly the countersink's
/// (82 degrees included, flute length the whole cone).
fn countersink_tool() -> camcraft_app::tools::Tool {
    let mut tool = catalog().into_iter().find(|(name, _)| *name == "DR-0600").map(|(_, tool)| tool).expect("catalog drill");
    tool.diameter = 12.7;
    tool.tip_angle = 2.0 * HALF;
    tool.flute_len = 6.35 / k();
    tool
}

/// A Drill-cycle op over the one hole, plunging from the part top to
/// `bottom`.
fn countersink_op(bottom: f64) -> (World, Vec<Warning>) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("plate", countersunk_plate()));
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: TOP }, Location::default()).expect("stock"),
    );
    history.execute(&world, AddTool::new(&world, "CSK82", countersink_tool()).expect("countersink tool"));
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: Some(Height::fixed(bottom)),
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: CS_R, entry_z: TOP, floor_z: apex_z(), through: false, stepped: false }],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    history.execute(
        &world,
        CreateOperation::new(&world, "CSK", "CSK82", SrcRef::Entity("plate".into()), params).expect("create countersink op"),
    );
    history.execute(&world, GenerateOperation::new(&world, "CSK").expect("generate countersink op"));
    let entity = model::find_by_name(&world, "CSK").expect("countersink entity");
    let cached = model::toolpath_of(&world, &entity).expect("countersink toolpath");
    (world, cached.warnings.clone())
}

#[test]
fn countersink_plunge_to_the_modelled_apex_passes_verify() {
    // The 82 degree cone of the tool, tipped at the modelled apex, IS the
    // modelled countersink: it touches the cone face and stays inside the
    // bore, so no move cuts past the finish surface.
    let (_world, warnings) = countersink_op(apex_z());
    assert!(
        !warnings.iter().any(|w| matches!(w, Warning::Gouge { .. })),
        "a plunge inside the modelled countersink is no gouge: {warnings:?}"
    );
}

#[test]
fn countersink_plunge_one_tenth_deeper_is_still_flagged() {
    // 0.1 mm past the apex the cone stands 0.087 mm wider than the bore at
    // the junction: real material beyond the cone, still convicted.
    let (_world, warnings) = countersink_op(apex_z() - 0.1);
    assert!(
        warnings.iter().any(|w| matches!(w, Warning::Gouge { .. })),
        "the cone past the apex cuts the bore wall and must be flagged: {warnings:?}"
    );
}