//! #6629: `cam.load` (and MCP `open_project`, which runs the same verb)
//! leaves no kept answer that names the replaced document's meshes.
//! Provenance: our own regression pin over our own memos.

use std::sync::{Arc, Weak};

use serde_json::json;

use super::{Env, api};
use crate::commands::ImportModel;
use crate::geometry::{Point3, Triangle, cube};
use crate::model;
use crate::operation::{self, FeatureSel, GeoSel, SrcRef};

/// A run whose model mesh both the selection span and the setup bounds keep.
fn kept_run(name: &str) -> (Env, Weak<[Triangle]>) {
    let mut env = Env::fresh();
    env.session.execute(ImportModel::from_mesh(name, cube(Point3::ZERO, Point3::new(3.0, 2.0, 4.0))));
    let e = model::find_by_name(env.session.world(), name).expect("the model");
    let fid = model::features_of(env.session.world(), &e).expect("features").faces.first().expect("a face").id;
    let picks = SrcRef::Selection(vec![GeoSel { entity: name.into(), feature: FeatureSel::Face(fid) }]);
    assert!(operation::selection_z_range(env.session.world(), None, &picks).is_ok(), "the span resolves");
    assert!(crate::setup_align::entity_aabb_in(env.session.world(), &e, None).is_some(), "the bounds resolve");
    let _ = crate::seat_check::findings(env.session.world());
    let weak = Arc::downgrade(&model::facets_of(env.session.world(), &e).expect("facets"));
    assert!(crate::world::holds_kept_mesh(&weak) && crate::seat_check::keeps(&weak), "the answers are kept");
    (env, weak)
}

/// A new document lets the findings of the closed one go, on the thread that asked
/// for them.
#[test]
fn a_new_document_frees_the_closed_documents_kept_findings() {
    let (env, weak) = kept_run("new8461");
    drop(env);
    assert!(crate::seat_check::keeps(&weak), "kept until the next document");
    let _blank = crate::world::blank_document();
    assert!(!crate::seat_check::keeps(&weak) && weak.strong_count() == 0, "the mesh of the closed document is let go");
}

#[test]
fn loading_a_project_frees_the_replaced_documents_kept_meshes() {
    let path = std::env::temp_dir().join(format!("camcraft-6629-load-{}.camproj", std::process::id()));
    let mut blank = Env::fresh();
    api::v_save(&mut blank, vec![json!(path.display().to_string())]).expect("the blank saves");
    drop(blank);
    let (mut env, weak) = kept_run("load6629");
    let loaded = api::v_load(&mut env, vec![json!(path.display().to_string())]);
    let _ = std::fs::remove_file(&path);
    loaded.expect("the blank loads");
    assert_eq!(weak.strong_count(), 0, "the old world and history let go of the mesh");
    assert!(!crate::world::holds_kept_mesh(&weak), "no kept answer holds the replaced document's allocation");
}
