//! #3915: the name follow keeps its own facet order. A mesh with the same
//! triangles in another order, seen earlier on this thread, must not give
//! its facet indexes to the new mesh: the record names facets by index, so
//! the follow would name the wrong faces. #8488: the caches hold that law
//! for each reader of features and of the pick graph.
//! Provenance: our own fixtures (`source_names`).

use camcraft_app::commands::History;
use camcraft_app::geometry::feature;
use camcraft_app::model;
use camcraft_app::operation::FeatureSel;

use super::area_support::{AreaControls, op, pocket, sel};
use super::source_names::*;

const OP: &str = "op1";

/// The id of cube face `k` of `width`, read from the facets themselves
/// (never through a cache, never through a record).
fn face_of(width: f64, k: usize) -> FeatureSel {
    let f = feature::features_of_facets(&block(width).facets);
    FeatureSel::Face(f.faces[f.facet_face[2 * k] as usize].id)
}

#[test]
fn a_cached_facet_order_of_the_same_triangles_does_not_move_a_pick() {
    let world = part_world(Some(plain(&block(40.0))));
    land_op(
        &world,
        OP,
        op(
            sel(PART, face(&world, FRONT)),
            pocket(10.0, 5.0),
            AreaControls::default(),
        ),
    );
    let mut h = History::default();

    // The new mesh's triangles in the reversed order, seen first: its
    // features enter the cache under the digest that the new mesh shares.
    let mut seen = block(50.0).facets.to_vec();
    seen.reverse();
    let _ = model::features_of_local(&seen);

    let (report, _) = reimport(
        &world,
        &mut h,
        block(50.0),
        Some(reversed(&block(50.0), None)),
    );
    let (front, back) = (face_of(50.0, FRONT), face_of(50.0, BACK));
    assert_ne!(front, back);
    assert_eq!(
        src_of(&world, OP),
        vec![on_part(front)],
        "the front pick follows the front face, not the face whose facets \
         the cached order puts at the front's indexes ({:?})",
        on_part(back)
    );
    assert_eq!(report.followed.len(), 1, "{:?}", report.lost);
    assert_eq!(report.followed[0].names, vec!["front".to_owned()]);
}

/// The same solid, its facets in the reversed order.
fn turned_round(width: f64) -> Vec<camcraft_app::geometry::Triangle> {
    let mut t = block(width).facets.to_vec();
    t.reverse();
    t
}

#[test]
fn the_same_triangles_in_another_order_get_their_own_face_map() {
    let first = block(37.0).facets.to_vec();
    let second = turned_round(37.0);
    assert_eq!(feature::digest_of(&first), feature::digest_of(&second), "the same content, in another order");
    for tris in [&first, &second, &first] {
        let (kept, fresh) = (model::features_of_local(tris), feature::features_of_facets(tris));
        assert_eq!(kept.facet_face, fresh.facet_face, "facet to face");
        assert_eq!(kept.facet_patch, fresh.facet_patch, "facet to surface");
        for (k, f) in kept.faces.iter().zip(&fresh.faces) {
            assert_eq!((k.id, &k.facets), (f.id, &f.facets), "face to facets");
        }
    }
    // The ids stay free of the order: a stored pick still names its face.
    let ids = |t: &[_]| {
        let mut v: Vec<_> = model::features_of_local(t).faces.iter().map(|f| f.id).collect();
        v.sort_unstable();
        v
    };
    assert_eq!(ids(&first), ids(&second));
}

#[test]
fn the_pick_graph_belongs_to_the_facet_order_of_its_mesh() {
    use camcraft_app::pick::feature_graph_cached;
    let first = block(38.0).facets.to_vec();
    let second = turned_round(38.0);
    let _ = feature_graph_cached(&first);
    let g = feature_graph_cached(&second);
    // A click names the face at the facet that it hit: that facet must lie
    // in the plane of the face, and so must each facet of its welded face.
    let off = |f: &feature::Face, t: usize| {
        [second[t].a, second[t].b, second[t].c].iter().any(|p| (f.normal[0] * p.x + f.normal[1] * p.y + f.normal[2] * p.z - f.offset).abs() > 1e-9)
    };
    for t in 0..second.len() {
        let face = &g.features.faces[g.features.facet_face[t] as usize];
        assert!(!off(face, t), "facet {t} is given to a face of another plane");
        for u in (0..second.len()).filter(|u| g.face_of_facet[*u] == g.face_of_facet[t]) {
            assert!(!off(face, u), "facets {t} and {u} are welded, and lie in two planes");
        }
    }
}
