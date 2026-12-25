//! #8488: "Do not touch" protects the picked face after the model comes in
//! again with its triangles in another order. Provenance: the steps of the
//! issue, our own test; no vendor material.

use super::collect_items;
use crate::commands::{History, ImportModel, UpdateModel};
use crate::geometry::{Mesh, Point3, Triangle, cube};
use crate::model;
use crate::operation::{DoNotTouch, FeatureSel, GeoSel};
use crate::world::new_world;

const TOP: f64 = 10.0;

fn block() -> Mesh {
    cube(Point3::new(0.0, 0.0, 0.0), Point3::new(30.0, 20.0, TOP))
}

fn on_top(t: &Triangle) -> bool {
    [t.a, t.b, t.c].iter().all(|p| p.z == TOP)
}

#[test]
fn a_protected_top_face_stays_the_top_face_after_an_import_in_another_order() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", block()));
    let e = model::find_by_name(&world, "part").expect("the part");
    let top = {
        let (f, tris) = (model::features_of(&world, &e).expect("features"), model::facets_of(&world, &e).expect("facets"));
        let t = tris.iter().position(on_top).expect("a top facet");
        f.faces[f.facet_face[t] as usize].id
    };
    let protect = |feature| DoNotTouch { clearance: 1.0, picks: vec![GeoSel { entity: "part".into(), feature }] };
    let check = |when: &str| {
        let items = collect_items(&world, None, &protect(FeatureSel::Face(top)), None).expect("the face is there");
        let tris: Vec<&Triangle> = items.iter().flat_map(|i| &i.tris).collect();
        assert_eq!(tris.len(), 2, "{when}: the two facets of the top");
        assert!(tris.iter().all(|t| on_top(t)), "{when}: other facets are protected than the picked face: {tris:?}");
    };
    check("as imported");
    let mut turned = block().facets.to_vec();
    turned.reverse();
    let again = UpdateModel::new(&world, "part", Mesh { facets: turned.into(), ..block() }).expect("an update");
    h.execute(&world, again);
    check("imported again, in another order");
}
