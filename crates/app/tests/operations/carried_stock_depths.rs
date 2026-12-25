//! #5641: cutting levels use the stock left by prior operations.
//! Provenance: original synthetic blocks and the public issue's depth readings.
//! Gate map: covers app::operation (generate, top_stock), motion::machining2d
//! (levels, contour_whole, contour_whole_reach, pocket_emit).

use super::*;
use camcraft_app::cl::{MoveKind, Toolpath as ClPath};
use camcraft_app::geometry::{Triangle, feature};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{CARRIED_STOCK_NOTE, FeatureSel, GeoSel, TOP_STOCK_WARNING};

#[path = "contour_plate_after_face.rs"]
mod contour_plate_after_face;

const TOOL: &str = "EM-0600-4FL";

/// A 60 mm block with a narrower boss: the shoulder is at Z36, the top at Z46.
pub(super) fn stepped_block() -> Mesh {
    let mut facets = Vec::new();
    let block = cube(
        Point3::new(-30.0, -30.0, 0.0),
        Point3::new(30.0, 30.0, 36.0),
    );
    facets.extend(block.facets[0..2].iter().cloned());
    facets.extend(block.facets[4..12].iter().cloned());
    let outer = [(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)];
    let inner = [(-12.0, -12.0), (12.0, -12.0), (12.0, 12.0), (-12.0, 12.0)];
    let at = |(x, y)| Point3::new(x, y, 36.0);
    for k in 0..4 {
        let n = (k + 1) % 4;
        facets.push(Triangle::new(at(outer[k]), at(outer[n]), at(inner[n])));
        facets.push(Triangle::new(at(outer[k]), at(inner[n]), at(inner[k])));
    }
    let boss = cube(
        Point3::new(-12.0, -12.0, 36.0),
        Point3::new(12.0, 12.0, 46.0),
    );
    facets.extend(boss.facets[2..12].iter().cloned());
    Mesh::from_facets(facets)
}

pub(super) fn faced(mesh: Mesh, faced_top: f64) -> (World, History) {
    prepared(mesh, Some(faced_top))
}

pub(super) fn prepared(mesh: Mesh, faced_top: Option<f64>) -> (World, History) {
    prepared_at(mesh, faced_top, Location::default())
}

pub(super) fn prepared_at(mesh: Mesh, faced_top: Option<f64>, location: Location) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", mesh));
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 64.0,
                dy: 64.0,
                dz: 47.0,
            },
            location,
        )
        .expect("stock"),
    );
    history.execute(
        &world,
        AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"),
    );
    let Some(faced_top) = faced_top else {
        return (world, history);
    };
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(faced_top),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    run(&world, &mut history, "Face", SrcRef::Stock, params);
    (world, history)
}

pub(super) fn run(
    world: &World,
    history: &mut History,
    name: &str,
    source: SrcRef,
    params: OpParams,
) -> ClPath {
    history.execute(
        world,
        CreateOperation::new(world, name, TOOL, source, params).expect("operation"),
    );
    history.execute(
        world,
        GenerateOperation::new(world, name).expect("generate"),
    );
    let entity = model::find_by_name(world, name).expect("operation entity");
    assert_eq!(operation::status_of(world, &entity), OpStatus::Ok, "{name}");
    model::toolpath_of(world, &entity).expect("path").path
}

pub(super) fn levels(path: &ClPath) -> Vec<f64> {
    let mut levels: Vec<_> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-8)
        .filter(|m| (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1.0)
        .map(|m| m.to.z)
        .collect();
    levels.sort_by(|a, b| b.total_cmp(a));
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    levels
}

pub(super) fn contour() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: Height::fixed(52.0),
        top_z: Height::fixed(46.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 12.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

#[test]
fn contour_after_facing_uses_one_depth_ladder() {
    let (world, mut history) = faced(stepped_block(), 46.0);
    let path = run(
        &world,
        &mut history,
        "Contour",
        SrcRef::Entity("part".into()),
        contour(),
    );
    let levels = levels(&path);
    assert!(
        !levels.iter().any(|z| (*z - 35.0).abs() < 1e-6),
        "raw-stock Z35 duplicates the Z34 ladder: {levels:?}"
    );
    assert!(
        !levels.iter().any(|z| (*z - 46.0).abs() < 1e-6),
        "the faced top is an air pass: {levels:?}"
    );
    assert!(
        levels.iter().any(|z| (*z - 34.0).abs() < 1e-6),
        "the Top-based ladder remains: {levels:?}"
    );
}

fn pocket_source(world: &World) -> SrcRef {
    let entity = model::find_by_name(world, "part").expect("part");
    let features = model::features_of(world, &entity).expect("features");
    let face = features
        .faces
        .iter()
        .filter(|face| face.normal[2] > 0.99)
        .find(|face| {
            face.loops
                .iter()
                .filter(|ring| ring.kind == feature::LoopKind::Outer)
                .any(|ring| {
                    ring.verts
                        .iter()
                        .filter_map(|&v| features.verts.get(v as usize))
                        .all(|p| (p[2] - 36.0).abs() < 1e-8)
                })
        })
        .expect("top face");
    SrcRef::Selection(vec![GeoSel {
        entity: "part".into(),
        feature: FeatureSel::Face(face.id),
    }])
}

fn pocket() -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: Some(Height::fixed(52.0)),
        top_z: Height::fixed(36.5),
        bottom_z: Height::fixed(36.0),
        stepdown: 6.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        tilt: None,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

#[test]
fn pocket_after_facing_omits_the_cleared_top_level() {
    let mesh = cube(
        Point3::new(-30.0, -30.0, 0.0),
        Point3::new(30.0, 30.0, 36.0),
    );
    let (world, mut history) = faced(mesh, 36.5);
    let source = pocket_source(&world);
    let path = run(&world, &mut history, "Pocket", source, pocket());
    assert_eq!(
        levels(&path),
        vec![36.0],
        "the preceding Face already cleared Z36.5"
    );
    assert!(
        path.notes
            .iter()
            .all(|note| !note.starts_with(TOP_STOCK_WARNING)),
        "{:?}",
        path.notes
    );
}

#[test]
fn pocket_without_a_prior_cut_keeps_the_top_level() {
    let mesh = cube(
        Point3::new(-30.0, -30.0, 0.0),
        Point3::new(30.0, 30.0, 36.0),
    );
    let (world, mut history) = prepared(mesh, None);
    let source = pocket_source(&world);
    let path = run(&world, &mut history, "Pocket", source, pocket());
    assert_eq!(
        levels(&path),
        vec![36.5, 36.0],
        "uncut stock above Top must retain the first level"
    );
    assert!(
        path.notes
            .iter()
            .any(|note| note.starts_with(CARRIED_STOCK_NOTE) && note.contains("Z47.000")),
        "{:?}",
        path.notes
    );
}

/// #6548: the closed ring steps down in place between levels - no lift over
/// the faced top between the first and the last cut.
#[test]
fn contour_after_facing_steps_down_in_place_between_levels() {
    let block = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 36.0));
    let (world, mut history) = faced(block, 36.0);
    let mut params = contour();
    // A 12 mm cut in 4 mm levels: the flutes cover it, so Auto stays down.
    if let OpParams::Contour { top_z, bottom_z, stepdown, links, .. } = &mut params {
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(36.0), Height::fixed(24.0), 4.0);
        links.level = camcraft_app::links::Link::Auto;
    }
    let path = run(&world, &mut history, "Contour", SrcRef::Entity("part".into()), params);
    assert_eq!(levels(&path), vec![32.0, 28.0, 24.0], "the faced top is no level");
    let first = path.moves.iter().position(|m| m.kind == MoveKind::Feed).expect("a cut");
    let last = path.moves.iter().rposition(|m| m.kind == MoveKind::Feed).expect("a cut");
    let lifts = path.moves[first..last].iter().filter(|m| m.to.z > 36.0 + 1e-6).count();
    assert_eq!(lifts, 0, "no retract over the faced top between levels: {:?}", &path.moves[first..last]);
}

#[path = "stock_at_start_levels.rs"]
mod stock_at_start_levels;
