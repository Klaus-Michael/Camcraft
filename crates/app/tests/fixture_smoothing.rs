//! #5773: a fixture inside the smoothing deviation of a path. With
//! smoothing on, the control may leave the nominal path by the deviation
//! that smoothing asks, so a clamp that close to the sweep blocks the post;
//! with smoothing off, or a clamp further off, it stays clear.
//! Provenance: our own design notes (#5773); general machining knowledge of
//! contour smoothing tolerances.
//!
//! Gate map (M4.4): covers app::fixture_struck, app::posting
//! (fixture_findings, post_setup), app::smoothing (deviation_of, #5773).

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, InsertVise, SetPostOptions, SetStock, TagFixture, VisePlacement};
use camcraft_app::fixture;
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A closed, outward box: 12 facets on 8 exact corners.
fn cube(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: usize| {
        p(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z })
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))])
        .collect()
}

/// #5773: a plate under a 0.20 mm finish contour (smoothing asks 0.10 mm of
/// deviation), with a tagged clamp whose face stands `gap` mm from the
/// nominal sweep of the cutter. Smoothing is on when `smooth` is set.
fn contour_beside_a_clamp(gap: f64, smooth: bool) -> World {
    use camcraft_app::geometry::cube as solid;
    use camcraft_app::links::Links;
    use camcraft_app::machining2d::{Lead, Side};
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 1.0 }, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("plate", solid(p(0.0, 0.0, 0.0), p(40.0, 30.0, 1.0))));
    let op = OpParams::Contour {
        tilt: None, floor_stock: 0.0, stock_to_leave: 0.0, clearance_z: Height::fixed(10.0), retract_z: Height::fixed(3.0),
        top_z: Height::fixed(1.0), bottom_z: Height::fixed(0.0), stepdown: 1.0, feed: 800.0, plunge_feed: 200.0,
        climb: true, side: Side::Auto, lead: Lead::Linear { length: 6.0 }, tolerance: 0.20, tab_count: 0,
        tab_width: 0.0, tab_height: 0.0, entry: camcraft_app::machining3d::Entry3D::Plunge, helix_radius: 1.0,
        blend_turns: false, blend_radius: None, links: Links::PLANAR, chain_overrides: Vec::new(), finish: None,
        finish_feed: None, picks: Default::default(),
    };
    history.execute(&world, CreateOperation::new(&world, "Contour1", "EM-0600-4FL", SrcRef::Entity("plate".into()), op).expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "Contour1").expect("generate"));
    // The cutter's outer edge on the left of the part, from the path itself.
    let e = model::find_by_name(&world, "Contour1").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    let edge = path.moves.iter().filter(|m| m.to.z <= 1.0 && m.from.z <= 1.0).flat_map(|m| [m.from.x, m.to.x]).fold(f64::INFINITY, f64::min) - 3.0;
    let clamp = model::spawn(&world, "Clamp");
    model::set_facets(&world, &clamp, cube(p(edge - gap - 30.0, 5.0, -10.0), p(edge - gap, 25.0, 2.0)).into());
    model::set_rev(&world, &clamp, 1);
    history.execute(&world, TagFixture::new(&world, "Clamp", None).expect("tagged"));
    if smooth {
        let on = camcraft_app::schema::PostOptions { smoothing: true, ..posting::post_options(&world) };
        history.execute(&world, SetPostOptions::new(&world, on).expect("options"));
    }
    world
}

#[test]
fn a_clamp_inside_the_smoothing_deviation_of_the_path_blocks_the_post() {
    // The finish ask is 0.10 mm; the clamp stands 0.05 mm off the nominal sweep.
    let world = contour_beside_a_clamp(0.05, true);
    let found = posting::fixture_findings(&world).expect("judged");
    assert!(found.hits.iter().any(|(n, _)| n == "Contour1"), "{found:?}");
    let out = std::env::temp_dir().join(format!("camcraft-5773-{}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &out);
    let _ = std::fs::remove_file(&out);
    assert!(posted.is_err(), "a clamp the control may cut into never posts");
}

#[test]
fn the_same_clamp_with_smoothing_off_or_further_than_the_deviation_stays_clear() {
    let off = contour_beside_a_clamp(0.05, false);
    let found = posting::fixture_findings(&off).expect("judged");
    assert!(found.hits.is_empty() && found.unjudged.is_empty(), "no smoothing, no deviation: {found:?}");
    let far = contour_beside_a_clamp(0.5, true);
    let found = posting::fixture_findings(&far).expect("judged");
    assert!(found.hits.is_empty() && found.unjudged.is_empty(), "0.5 mm clears the 0.10 mm deviation: {found:?}");
}

/// #5850 review: a 40x40x20 block in the built-in 80 mm self-centering
/// vise (one closed mesh whose box holds the stock), and a 2D Contour
/// round a 10 mm boss in its middle, from Z 20 down to Z 10: the cutter
/// stands about 9 mm from each jaw.
fn contour_in_the_vise(smooth: bool) -> World {
    use camcraft_app::geometry::cube as solid;
    use camcraft_app::machining2d::{Lead, Side};
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"));
    let row = vise::size("80 mm self-centering").map(vise::ViseSize::half_open).expect("the built-in vise");
    history.execute(&world, InsertVise::new(&world, &row, None, VisePlacement::FitStock).expect("fits"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("boss", solid(p(-5.0, -5.0, 0.0), p(5.0, 5.0, 20.0))));
    let mut op = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, tolerance, .. } = &mut op {
        (*clearance_z, *retract_z) = (Height::fixed(40.0), Height::fixed(25.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(20.0), Height::fixed(10.0), 5.0);
        (*side, *lead, *tolerance) = (Side::Outside, Lead::Arc { radius: 1.0 }, 0.20);
    }
    history.execute(&world, CreateOperation::new(&world, "Contour1", "EM-0600-4FL", SrcRef::Entity("boss".into()), op).expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "Contour1").expect("generate"));
    if smooth {
        let on = camcraft_app::schema::PostOptions { smoothing: true, ..posting::post_options(&world) };
        history.execute(&world, SetPostOptions::new(&world, on).expect("options"));
    }
    world
}

#[test]
fn a_cut_well_inside_the_jaws_of_a_meshed_vise_stays_clear_with_smoothing_on() {
    for smooth in [false, true] {
        let world = contour_in_the_vise(smooth);
        let meshed = fixture::meshes_for(&world, None);
        assert!(meshed.iter().any(|m| m.name == "Vise 80 mm self-centering"), "the vise is judged by its mesh: {:?}", meshed.iter().map(|m| &m.name).collect::<Vec<_>>());
        let found = posting::fixture_findings(&world).expect("judged");
        assert!(found.hits.is_empty() && found.unjudged.is_empty(), "smoothing {smooth}: no strike 9 mm from the jaws: {found:?}");
    }
}
