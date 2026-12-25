//! Ray picking: nearest model along the ray, misses and degenerate rays
//! return None - never a panic. Includes rigid (rotated) placements.
//!
//! Gate map (M4.4): covers app::commands, app::geometry, app::schema, geometry::geometry::stock.

use camcraft_app::commands::{Command, ImportModel};
use camcraft_app::geometry::{cube, Mesh, Point3, quat_from_yaw};
use camcraft_app::schema::Location;
use camcraft_app::{model, pick, world::new_world};

fn cube_at(origin: Point3) -> Mesh {
    cube(origin, Point3::new(origin.x + 1.0, origin.y + 1.0, origin.z + 1.0))
}

#[test]
fn ray_hits_the_named_cube() {
    let world = new_world();
    ImportModel::from_mesh("a", cube_at(Point3::ZERO)).apply(&world);
    let found = pick::first_hit(&world, [0.5, 0.5, 10.0], [0.0, 0.0, -1.0]);
    assert_eq!(found.as_deref(), Some("a"));
}

#[test]
fn nearest_hit_wins() {
    let world = new_world();
    ImportModel::from_mesh("near", cube_at(Point3::ZERO)).apply(&world);
    ImportModel::from_mesh("far", cube_at(Point3::new(0.0, 0.0, -20.0))).apply(&world);
    let found = pick::first_hit(&world, [0.5, 0.5, 10.0], [0.0, 0.0, -1.0]);
    assert_eq!(found.as_deref(), Some("near"));
}

#[test]
fn miss_is_none() {
    let world = new_world();
    ImportModel::from_mesh("a", cube_at(Point3::ZERO)).apply(&world);
    let found = pick::first_hit(&world, [50.0, 50.0, 10.0], [0.0, 0.0, -1.0]);
    assert_eq!(found, None);
}

#[test]
fn non_finite_ray_is_none_not_crash() {
    let world = new_world();
    ImportModel::from_mesh("a", cube_at(Point3::ZERO)).apply(&world);
    let nan = f64::NAN;
    assert_eq!(pick::first_hit(&world, [nan, 0.0, 0.0], [0.0, 0.0, -1.0]), None);
    assert_eq!(pick::first_hit(&world, [0.0, 0.0, 0.0], [f64::INFINITY, 0.0, 0.0]), None);
}

#[test]
fn rotated_cube_picks_where_it_actually_is() {
    // Unit cube at origin, yawed 90 deg about Z, translated to x=5: it then
    // spans x in [4,5], y in [0,1]. The pre-rotation footprint (x in [5,6])
    // must miss.
    let world = new_world();
    ImportModel::from_mesh("a", cube_at(Point3::ZERO)).apply(&world);
    let e = model::find_by_name(&world, "a").expect("entity");
    model::set_transform(
        &world,
        &e,
        Location {
            pos: Point3::new(5.0, 0.0, 0.0),
            rot: quat_from_yaw(std::f64::consts::FRAC_PI_2),
        },
    );
    let found = pick::first_hit(&world, [4.5, 0.5, 10.0], [0.0, 0.0, -1.0]);
    assert_eq!(found.as_deref(), Some("a"));
    let miss = pick::first_hit(&world, [5.5, 0.5, 10.0], [0.0, 0.0, -1.0]);
    assert_eq!(miss, None, "rotation must move the geometry, not the ray");
}

#[test]
fn empty_world_picks_nothing() {
    let world = new_world();
    assert_eq!(
        pick::first_hit(&world, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0]),
        None
    );
    assert_eq!(model::named_entities(&world).len(), 0);
}

#[test]
fn first_hit_f_reports_facet_and_world_point() {
    let world = new_world();
    ImportModel::from_mesh("a", cube_at(Point3::ZERO)).apply(&world);
    let e = model::find_by_name(&world, "a").expect("entity");
    let n_facets = model::facets_of(&world, &e).map_or(0, |v| v.len());
    let hit = pick::first_hit_f(&world, [0.5, 0.5, 10.0], [0.0, 0.0, -1.0], |_| false);
    let Some((name, facet, xyz)) = hit else {
        panic!("the cube top is on the ray");
    };
    assert_eq!(name, "a");
    assert!(facet < n_facets, "the index must be into this entity's facets");
    let near = |v: f64, w: f64| (v - w).abs() < 1e-9;
    assert!(
        near(xyz[0], 0.5) && near(xyz[1], 0.5) && near(xyz[2], 1.0),
        "world hit point on the top face, got {xyz:?}"
    );
    // The wrapper agrees about who was hit.
    assert_eq!(pick::first_hit(&world, [0.5, 0.5, 10.0], [0.0, 0.0, -1.0]).as_deref(), Some("a"));
}

#[test]
fn first_hit_f_skip_lets_the_ray_through() {
    let world = new_world();
    ImportModel::from_mesh("near", cube_at(Point3::ZERO)).apply(&world);
    ImportModel::from_mesh("far", cube_at(Point3::new(0.0, 0.0, -20.0))).apply(&world);
    // Skipping the near cube: same ray, now the far cube's top (z = -19).
    let hit = pick::first_hit_f(&world, [0.5, 0.5, 10.0], [0.0, 0.0, -1.0], |n| n == "near");
    let Some((name, _, xyz)) = hit else {
        panic!("far cube is on the ray");
    };
    assert_eq!(name, "far");
    assert!((xyz[2] - -19.0).abs() < 1e-9);
    // Skipping everything is a miss, not a panic.
    assert_eq!(
        pick::first_hit_f(&world, [0.5, 0.5, 10.0], [0.0, 0.0, -1.0], |_| true),
        None
    );
}

#[test]
fn models_win_over_stock_and_stock_is_pickable() {
    use camcraft_app::commands::SetStock;
    use camcraft_app::stock::StockShape;

    let world = new_world();
    ImportModel::from_mesh("part", cube_at(Point3::ZERO)).apply(&world);
    SetStock::new(
        &world,
        StockShape::Box {
            dx: 10.0,
            dy: 10.0,
            dz: 10.0,
        },
        Location::default(),
    )
    .expect("sane box")
    .apply(&world);

    // Through the stock, at the model: the model wins at any depth.
    assert_eq!(
        pick::first_hit(&world, [0.5, 0.5, 20.0], [0.0, 0.0, -1.0]).as_deref(),
        Some("part")
    );
    // Stock with empty space behind it is still pickable.
    assert_eq!(
        pick::first_hit(&world, [4.0, 4.0, 20.0], [0.0, 0.0, -1.0]).as_deref(),
        Some("Stock")
    );
}

/// Gate map: covers app::pick and app::pick::feature_pick.
/// Provenance: CamCraft's ray, facet-order and hidden-edge rules.
mod indexed {
    use super::*;
    use camcraft_app::pick::{PickKinds, PickQuery, PickRay, PickTarget, Projection};

    // One allocation, with wide gaps between solids. Each group of 12
    // triangles has the same winding and diagonal order as the first.
    fn blocks(count: u32, offset: f64) -> Mesh {
        let mut facets = Vec::new();
        for i in 0..count {
            let x = offset + 40.0 * f64::from(i);
            let block = cube(Point3::new(x, 0.0, 0.0), Point3::new(x + 20.0, 20.0, 10.0));
            facets.extend_from_slice(&block.facets);
        }
        Mesh::from_facets(facets)
    }

    fn query(origin: [f64; 3], dir: [f64; 3]) -> PickQuery {
        PickQuery {
            ray: PickRay { origin, dir, projection: Projection::Ortho },
            radius: 0.2,
            radius_per_depth: 0.0,
            kinds: PickKinds::FACES,
            through: false,
        }
    }

    #[test]
    fn small_and_large_picks_match_the_linear_soup_including_shared_edges() {
        for count in [1, 24] {
            let world = new_world();
            let part = model::spawn(&world, "blocks");
            let mesh = blocks(count, 0.0);
            model::set_facets(&world, &part, mesh.facets.clone());
            let down = [0.0, 0.0, -1.0];
            // (10, 10) is on the common diagonal of top facets 2 and 3.
            let diagonal = pick::first_hit_f(&world, [10.0, 10.0, 15.0], down, |_| false);
            assert_eq!(diagonal.map(|hit| hit.1), Some(2), "first facet wins a tie");
            let last = 40.0 * f64::from(count - 1);
            for (origin, dir) in [
                ([0.0, 0.0, 15.0], down),
                ([10.0, 10.0, 15.0], down),
                ([-1e-10, 5.0, 15.0], down), // within the ray test's edge tolerance
                ([-1e-4, 5.0, 15.0], down),
                ([25.0, 10.0, 15.0], down), // between blocks
                ([last + 8.0, 6.0, -2.0], [0.0, 0.0, 1.0]),
                ([last + 10.0, 8.0, 5.0], [1.0, 0.0, 0.0]), // inside
                ([last + 25.0, 8.0, 5.0], [-1.0, 0.0, 0.0]),
                ([last + 6.0, -5.0, 2.0], [0.0, 1.0, 0.0]),
                ([last + 6.0, -5.0, 2.0], [0.0, -1.0, 0.0]),
                ([last + 6.0, -5.0, 8.0], [0.0, 0.8, -0.6]),
            ] {
                let linear = pick::soup_hit(&mesh.facets, origin, dir);
                let found = pick::first_hit_f(&world, origin, dir, |_| false);
                assert_eq!(found.map(|(_, i, p)| (i, p)), linear, "{origin:?}, {dir:?}");
                let feature = pick::pick_feature(&world, &query(origin, dir), |_| false);
                let face = feature.map(|p| {
                    let PickTarget::Face { facet, .. } = p.target else { panic!("expected face") };
                    facet
                });
                assert_eq!(face, linear.map(|(i, _)| i), "{origin:?}, {dir:?}");
            }
        }
    }

    #[test]
    fn replacing_an_equal_size_mesh_expires_the_old_index() {
        let world = new_world();
        let part = model::spawn(&world, "blocks");
        let before = blocks(24, 0.0);
        model::set_facets(&world, &part, before.facets.clone());
        let hit = |x| pick::first_hit(&world, [x, 7.0, 30.0], [0.0, 0.0, -1.0]).is_some();
        assert!(hit(8.0) && !hit(28.0));
        model::set_facets(&world, &part, blocks(24, 20.0).facets);
        assert!(!hit(8.0) && hit(28.0));
    }

    #[test]
    fn the_local_index_follows_a_new_pose() {
        let world = new_world();
        let part = model::spawn(&world, "blocks");
        model::set_facets(&world, &part, blocks(24, 0.0).facets);
        let hit = |x| pick::first_hit(&world, [x, 7.0, 30.0], [0.0, 0.0, -1.0]).is_some();
        assert!(hit(8.0) && !hit(-8.0));
        model::set_transform(&world, &part, Location { pos: Point3::ZERO, rot: quat_from_yaw(std::f64::consts::FRAC_PI_2) });
        assert!(!hit(8.0) && hit(-8.0));
    }

    #[test]
    fn the_far_edge_is_hidden_until_pick_through_is_enabled() {
        let world = new_world();
        let part = model::spawn(&world, "blocks");
        model::set_facets(&world, &part, blocks(24, 0.0).facets);
        for projection in [Projection::Ortho, Projection::Perspective] {
            // Pass through the near face at z=6 to reach the rear lower edge.
            let mut q = query([10.0, -80.0, 30.0], [0.0, 1.0, -0.3]);
            q.ray.projection = projection;
            q.kinds = PickKinds::EDGES;
            assert!(pick::pick_feature(&world, &q, |_| false).is_none());
            q.through = true;
            let edge = pick::pick_feature(&world, &q, |_| false).expect("edge behind front face");
            assert!(matches!(edge.target, PickTarget::Edge { .. }));
            assert!((edge.at[1] - 20.0).abs() < 1e-8 && edge.at[2].abs() < 1e-8);
        }
    }

    #[test]
    fn new_graph_on_the_same_facets_replaces_all_three_snap_indexes() {
        use camcraft_app::pick::{ArcCentre, PickBody, pick_bodies};
        use std::sync::Arc;

        // Two partitions of the same mesh. Keep the old graph alive. Both
        // have 12 blocks' features, but on opposite halves of the mesh.
        let body = PickBody::new("blocks", blocks(24, 0.0).facets, Location::default());
        let partition = |right: bool| {
            let mut shown = body.clone();
            let graph = Arc::make_mut(&mut shown.graph);
            let take = |x: f64| (x >= 480.0) == right;
            graph.edges.retain(|&edge| take(body.graph.edge_ends(edge).expect("edge").0[0]));
            graph.points.retain(|p| take(p.at[0]));
            // Explicit centre snaps so this tier is exercised above its
            // linear cutoff even on this straight-edged mesh.
            graph.arcs = graph.points.iter().map(|p| ArcCentre {
                centre: p.at,
                normal: [0.0, 0.0, 1.0],
                radius: 1.0,
                closed: true,
                edges: vec![],
            }).collect();
            assert!(graph.points.len() > 64 && graph.edges.len() > 64 && graph.arcs.len() > 64);
            shown
        };
        let (left, right) = (partition(false), partition(true));
        for (kinds, x) in [(PickKinds::POINTS, 0.0), (PickKinds::CENTRES, 0.0), (PickKinds::EDGES, 10.0)] {
            let hit = |body: &PickBody, at| {
                let mut q = query([at, 0.0, 30.0], [0.0, 0.0, -1.0]);
                q.kinds = kinds;
                q.through = true;
                pick_bodies(std::slice::from_ref(body), &q).is_some()
            };
            assert!(hit(&left, x) && !hit(&left, x + 480.0));
            assert!(hit(&right, x + 480.0) && !hit(&right, x));
            assert!(hit(&left, x));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn prepared_picks_reuse_the_graph_until_the_mesh_or_source_faces_change() {
        use camcraft_app::geometry::{Triangle, cylinder};
        use camcraft_app::pick::{EdgeUnit, PickBody, SourcePartition, pick_bodies, prepare_picks, selection_of};
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        assert!(!prepare_picks(&blocks(1, 0.0).facets, None), "small meshes need no worker");
        let mesh = |x| {
            let mut tris = blocks(342, x).facets.to_vec();
            tris.extend_from_slice(&cylinder(20.0, 10.0, 48).facets);
            Arc::<[Triangle]>::from(tris)
        };
        let ready = |tris: &Arc<[Triangle]>, source: Option<&SourcePartition>| {
            let start = Instant::now();
            assert!(prepare_picks(tris, source), "new large mesh or new partition must start work");
            while prepare_picks(tris, source) {
                assert!(start.elapsed() < Duration::from_secs(60), "pick worker did not land");
                std::thread::sleep(Duration::from_millis(2));
            }
            let digests = model::feature_digests();
            let _ = model::features_of_shared(tris);
            assert_eq!(digests, model::feature_digests());
            let body = PickBody::sourced("part", Arc::clone(tris), Location::default(), source);
            assert!(!prepare_picks(tris, source), "a still frame started a worker");
            assert!(Arc::ptr_eq(&body.graph, &pick::feature_graph_shared_in(tris, source)));
            body
        };
        let hit = |b: &PickBody, at, kinds| {
            let mut q = query(at, [0.0, 0.0, -1.0]);
            q.kinds = kinds;
            pick_bodies(std::slice::from_ref(b), &q)
        };
        let original = mesh(40.0);
        let a = ready(&original, None);
        let top = [50.0, 10.0, 20.0];
        let face = hit(&a, top, PickKinds::FACES).expect("top");
        assert!(matches!(face.target, PickTarget::Face { facet: 2, .. }), "first facet wins a tie");
        let edge = hit(&a, [50.0, 0.0, 20.0], PickKinds::EDGES).expect("top edge");
        assert!(matches!(edge.target, PickTarget::Edge { .. }));
        assert!(selection_of(&a.graph, &edge, EdgeUnit::Run).is_some());

        let shifted = mesh(60.0);
        assert_eq!(original.len(), shifted.len());
        let b = ready(&shifted, None);
        assert!(!Arc::ptr_eq(&a.graph, &b.graph));
        assert!(hit(&b, top, PickKinds::FACES).is_none());
        assert!(hit(&b, [70.0, 10.0, 20.0], PickKinds::FACES).is_some());

        // The same mesh picks one more edge on each side of the cylinder
        // when a source partition names its two half walls separately.
        let mut seam = query([20.0, 0.0, 5.0], [-1.0, 0.0, 0.0]);
        seam.kinds = PickKinds::EDGES;
        assert!(pick_bodies(std::slice::from_ref(&b), &seam).is_none());
        let faces: Vec<_> = shifted.iter().map(|t| u32::from(t.a.y + t.b.y + t.c.y < 0.0)).collect();
        let split = SourcePartition::of_tri_face(&faces);
        let c = ready(&shifted, Some(&split));
        assert!(!Arc::ptr_eq(&b.graph, &c.graph));
        assert_eq!(c.graph.edges.len(), b.graph.edges.len() + 2);
        let edge = pick_bodies(std::slice::from_ref(&c), &seam).expect("near seam");
        assert!(selection_of(&c.graph, &edge, EdgeUnit::Run).is_some());

        // Other source faces on the same mesh: the seam is gone again.
        let faces: Vec<_> = shifted.iter().map(|_| 0).collect();
        let d = ready(&shifted, Some(&SourcePartition::of_tri_face(&faces)));
        assert!(!Arc::ptr_eq(&c.graph, &d.graph));
        assert!(pick_bodies(std::slice::from_ref(&d), &seam).is_none());
    }
}
