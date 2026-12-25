//! Selection staleness lookup helpers for [`super::stale_reason`].
//! Provenance: our own lookup over our own feature ids; no HSMWorks material.

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use super::{FeatureSel, GeoSel, SrcRef};
use crate::geometry::{feature, feature::Features, revision};
use crate::model;

/// Lazily sorted per-entity feature ID lists reused across all picked items
/// targeting the same entity in one `stale_reason` check.
struct EntityIds {
    features: Arc<Features>,
    /// The source sides of the entity's pick graph (#6930): its chain ids.
    sides: Option<Arc<[feature::SourceSides]>>,
    faces: Option<Vec<u64>>,
    patches: Option<Vec<u64>>,
    chains: Option<Vec<u64>>,
    vertices: Option<Vec<u64>>,
}

impl EntityIds {
    fn new(features: Arc<Features>, sides: Option<Arc<[feature::SourceSides]>>) -> Self {
        Self {
            features,
            sides,
            faces: None,
            patches: None,
            chains: None,
            vertices: None,
        }
    }

    fn contains(&mut self, sel: &FeatureSel) -> (bool, &'static str) {
        match *sel {
            FeatureSel::Face(id) => {
                let ids = self.faces.get_or_insert_with(|| revision::face_ids(&self.features));
                (ids.binary_search(&id).is_ok(), "face")
            }
            FeatureSel::Patch(id) => {
                let ids = self.patches.get_or_insert_with(|| revision::patch_ids(&self.features));
                (ids.binary_search(&id).is_ok(), "welded face")
            }
            FeatureSel::Chain(id) => {
                let ids = self.chains.get_or_insert_with(|| revision::chain_ids_in(&self.features, self.sides.as_deref()));
                // A tangent chain id is in the sorted list. A Run pick or
                // an Alt (segment) pick is not: ask the resolver the
                // generator asks (#6962), memoized per feature set, with
                // the pick graph's source sides (#6930).
                let present = ids.binary_search(&id).is_ok()
                    || crate::model::resolve_chain_in(&self.features, self.sides.as_ref(), id).is_some();
                (present, "edge chain")
            }
            FeatureSel::Vertex(id) => {
                let ids = self.vertices.get_or_insert_with(|| feature::vertex_ids(&self.features));
                (ids.binary_search(&id).is_ok(), "vertex")
            }
            FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => (false, "sketch feature"),
        }
    }
}

/// The source question of [`super::stale_reason`] (#6387: one copy, also
/// read by the edit state): is the stock, the source body or each picked
/// feature still there. None when the source stands.
pub(super) fn source_stale_reason(world: &World, setup: Option<&str>, src: &SrcRef) -> Option<String> {
    match src {
        SrcRef::Stock => {
            let missing = if crate::setup_stock::uses_carried_stock(world, setup) {
                crate::setup_stock::carried_origin_stock(world, setup).is_none()
            } else {
                let stock_name = crate::setup::stock_entity_name(world, setup);
                model::find_by_name(world, &stock_name).is_none()
            };
            missing.then(|| "the stock no longer exists - set it up again".into())
        }
        SrcRef::Entity(name) => model::find_by_name(world, name)
            .is_none()
            .then(|| format!("its geometry source '{name}' was deleted")),
        SrcRef::Selection(items) => selection_stale_reason(world, items),
    }
}

/// Check picked geometry items for deleted bodies or vanished features using the
/// shared `model::features_of` cache and per-entity sorted ID lists.
pub(super) fn selection_stale_reason(world: &World, items: &[GeoSel]) -> Option<String> {
    let mut cache: HashMap<Entity, EntityIds> = HashMap::new();
    for g in items {
        let Some(e) = model::find_by_name(world, &g.entity) else {
            return Some(format!("'{}' was deleted", g.entity));
        };
        if let Some(sketch) = crate::sketch::sketch_of(world, &e) {
            let ok = match &g.feature {
                FeatureSel::SketchChain(id) => sketch.data.chains().find(*id).is_some(),
                FeatureSel::SketchLayer(layer) => sketch.data.layers().iter().any(|l| l == layer),
                _ => false,
            };
            if !ok {
                return Some(format!(
                    "the picked feature of '{}' no longer exists in the DXF profile",
                    g.entity
                ));
            }
            continue;
        }
        let ids = match cache.entry(e) {
            Entry::Occupied(o) => o.into_mut(),
            Entry::Vacant(v) => {
                let Some(features) = model::features_of(world, &e) else {
                    return Some(format!("'{}' no longer carries geometry", g.entity));
                };
                let sides = crate::pick::chain_sides(world, &e, &features);
                v.insert(EntityIds::new(features, sides))
            }
        };
        let (present, what) = ids.contains(&g.feature);
        if !present {
            return Some(format!(
                "the picked {what} of '{}' no longer exists - the geometry moved",
                g.entity
            ));
        }
    }
    None
}

// #6387: the edit state reads the selection question above.
#[path = "edit_state.rs"]
pub(super) mod edit_state;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Point3, Triangle};

    #[test]
    fn selection_stale_reason_reuses_shared_features_across_many_chains() {
        let world = crate::world::new_world();
        let tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| Triangle {
            a: Point3::new(a[0], a[1], a[2]),
            b: Point3::new(b[0], b[1], b[2]),
            c: Point3::new(c[0], c[1], c[2]),
        };
        let mut tris = Vec::new();
        let n = 64usize;
        for i in 0..n {
            let a0 = std::f64::consts::TAU * (i as f64) / (n as f64);
            let a1 = std::f64::consts::TAU * ((i + 1) as f64) / (n as f64);
            let r0 = if i % 2 == 0 { 22.0 } else { 20.0 };
            let r1 = if (i + 1) % 2 == 0 { 22.0 } else { 20.0 };
            let (x0, y0) = (r0 * a0.cos(), r0 * a0.sin());
            let (x1, y1) = (r1 * a1.cos(), r1 * a1.sin());
            tris.push(tri([0.0, 0.0, 5.0], [x0, y0, 5.0], [x1, y1, 5.0]));
            tris.push(tri([0.0, 0.0, 0.0], [x1, y1, 0.0], [x0, y0, 0.0]));
            tris.push(tri([x0, y0, 0.0], [x1, y1, 0.0], [x1, y1, 5.0]));
            tris.push(tri([x0, y0, 0.0], [x1, y1, 5.0], [x0, y0, 5.0]));
        }
        let ent = model::spawn(&world, "plate");
        model::set_facets(&world, &ent, Arc::from(tris));
        let feats = model::features_of(&world, &ent).expect("features");
        let chains: Vec<GeoSel> = feature::chains(&feats)
            .iter()
            .map(|c| GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(c.id) })
            .collect();
        assert!(!chains.is_empty());

        let d0 = model::feature_digests();
        assert_eq!(selection_stale_reason(&world, &chains), None);
        assert_eq!(model::feature_digests() - d0, 0, "selection check must hit shared features_of");

        let mut with_missing = chains;
        with_missing.push(GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(u64::MAX) });
        let reason = selection_stale_reason(&world, &with_missing).expect("missing chain reported");
        assert!(reason.contains("edge chain"), "unexpected reason: {reason}");
    }

    /// #6930: a pick of a shallow source-face line (its pieces joined on
    /// the pick graph's source sides) is still there for the stale check.
    #[test]
    fn a_joined_source_line_pick_is_not_reported_gone() {
        use crate::commands::{History, ImportModel};
        use crate::geometry::Mesh;
        use crate::geometry::source_faces::{FaceName, SourceFaces};
        let tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| Triangle {
            a: Point3::new(a[0], a[1], a[2]),
            b: Point3::new(b[0], b[1], b[2]),
            c: Point3::new(c[0], c[1], c[2]),
        };
        // A wall (z 0..5) under a strip that rises 3 mm over 1 mm in, along
        // a quarter circle of 12 chords: an 18.4 degree bend, one patch.
        let (n, r) = (12usize, 20.0);
        let at = |i: usize, rad: f64, z: f64| {
            let t = (i as f64) * std::f64::consts::FRAC_PI_2 / (n as f64);
            [rad * t.cos(), rad * t.sin(), z]
        };
        let (mut tris, mut faces) = (Vec::new(), Vec::new());
        for i in 0..n {
            let (a0, a1, b0, b1) = (at(i, r, 0.0), at(i + 1, r, 0.0), at(i, r, 5.0), at(i + 1, r, 5.0));
            let (c0, c1) = (at(i, r - 1.0, 8.0), at(i + 1, r - 1.0, 8.0));
            tris.extend([tri(a0, a1, b1), tri(a0, b1, b0), tri(b0, b1, c1), tri(b0, c1, c0)]);
            faces.extend([0, 0, 1, 1]);
        }
        let names = (0..2).map(|f| FaceName { name: format!("F{f}"), verified: true, former: None }).collect();
        let record = SourceFaces::from_tri_face(&faces, names).expect("named");
        let cmd = ImportModel::from_mesh("band", Mesh { facets: tris.into(), solids: Arc::from(Vec::new()) })
            .with_source_faces(Some(Arc::new(record)));
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, cmd);
        let g = crate::pick::graph_of(&world, "band").expect("graph");
        let at_5 = |e: &u32| {
            let te = g.features.edges[*e as usize];
            [te.a, te.b].iter().all(|&v| (g.features.verts[v as usize][2] - 5.0).abs() < 1e-9)
        };
        let joined = crate::pick::feature_chains(&g).into_iter().find(|c| c.edges.iter().all(at_5)).expect("the source line");
        assert_eq!(joined.edges.len(), n, "the source line is one chain");
        let pick = GeoSel { entity: "band".into(), feature: FeatureSel::Chain(joined.id) };
        assert_eq!(selection_stale_reason(&world, &[pick]), None);
    }
}
