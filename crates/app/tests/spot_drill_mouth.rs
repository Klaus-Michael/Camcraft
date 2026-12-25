//! Provenance: issue #7188 and machine-tool handbook cone geometry on an original synthetic stepped ring.
//! A spot into a through hole whose mouth stands below the model top: the cone is read up to the
//! highest part face within the tool's reach of the hole, not up to the part's highest point.
//! Gate map: covers app::operation::generate, app::operation::rim_top, sim::verify::section::radius.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

/// The hole of the report: Ø6.045 through a 10 mm plate.
const HOLE: f64 = 6.045 / 2.0;
/// The plate face around the hole (the hole's mouth).
const MOUTH: f64 = 10.0;
/// The model top: a raised collar.
const TOP: f64 = 15.0;
const SEGS: usize = 128;

/// Revolve a closed (r, z) meridian, counter-clockwise, into a solid ring.
fn revolve(meridian: &[(f64, f64)]) -> Mesh {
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

/// The through hole of radius `HOLE`, its mouth on the plate face at Z 10. A
/// collar stands to Z 15 from radius `collar` outwards.
fn stepped_ring(collar: f64) -> Mesh {
    revolve(&[(HOLE, 0.0), (30.0, 0.0), (30.0, TOP), (collar, TOP), (collar, MOUTH), (HOLE, MOUTH), (HOLE, 0.0)])
}

/// The report's spot: a Ø6.35 90-degree drill fed from its R plane `r_plane` to `floor`.
fn spot_warnings(part: Mesh, r_plane: f64, floor: f64) -> Vec<Warning> {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("ring", part));
    let mut tool = catalog().into_iter().find(|(name, _)| *name == "DR-0600").map(|(_, tool)| tool).expect("catalog drill");
    tool.diameter = 6.35;
    tool.tip_angle = 90.0;
    history.execute(&world, AddTool::new(&world, "Spot", tool).expect("spot tool"));
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: None,
        top_z: Height::fixed(r_plane),
        bottom_z: Some(Height::fixed(floor)),
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: HOLE, entry_z: MOUTH, floor_z: 0.0, through: true, stepped: false }],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    history.execute(
        &world,
        CreateOperation::new(&world, "Spot1", "Spot", SrcRef::Entity("ring".into()), params).expect("create spot"),
    );
    history.execute(&world, GenerateOperation::new(&world, "Spot1").expect("generate spot"));
    let entity = model::find_by_name(&world, "Spot1").expect("spot entity");
    let cached = model::toolpath_of(&world, &entity).expect("spot toolpath");
    assert!((cached.path.cycles[0].bottom_z - floor).abs() < 1e-9, "the spot ends at Z {floor}");
    cached.warnings.clone()
}

fn gouges(warnings: &[Warning]) -> bool {
    warnings.iter().any(|w| matches!(w, Warning::Gouge { .. }))
}

#[test]
fn spot_inside_a_hole_mouth_below_the_model_top_passes() {
    // 1.5 mm deep, the 90-degree cone is 3.0 mm across at the mouth: inside the Ø6.045 hole.
    // The collar 20 mm away stands to Z 15, out of the Ø6.35 tool's reach.
    let warnings = spot_warnings(stepped_ring(20.0), TOP + 2.0, MOUTH - 1.5);
    assert!(!gouges(&warnings), "the cone stays inside the hole at its mouth: {warnings:?}");
}

#[test]
fn spot_that_cuts_the_wall_at_a_low_mouth_is_still_held() {
    // 3.1 mm deep, the cone is 6.2 mm across at the mouth: wider than the Ø6.045 hole.
    let warnings = spot_warnings(stepped_ring(20.0), TOP + 2.0, MOUTH - 3.1);
    assert!(gouges(&warnings), "the cone cuts the hole wall at its mouth: {warnings:?}");
}

#[test]
fn spot_under_a_higher_wall_in_the_tool_reach_is_still_held() {
    // A Ø6.2 counterbore wall stands from the mouth to Z 15 inside the Ø6.35 tool's reach: the
    // full tool radius above Z 11.6 cuts it, so the mouth alone cannot clear the spot.
    let warnings = spot_warnings(stepped_ring(3.1), TOP + 2.0, MOUTH - 1.5);
    assert!(gouges(&warnings), "the full tool radius cuts the higher wall: {warnings:?}");
}
