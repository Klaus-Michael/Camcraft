//! #6367 slice 1: a picked planar face as the Face finish plane - the
//! proposal, as data. Nothing here changes a height, a default or a path:
//! it answers "which plane does this pick name, and how much stock lies
//! over it" for the operation page, the viewport heights key and the
//! headless tools. A new Face finishes at the part top, with or without a
//! pick (#7910); a pick as the default is a later slice of #6367.
//!
//! The rule, per pick list (setup Z = the frame every height resolves in,
//! [`super::resolve_height`]):
//!
//! - only picked faces name a plane; an edge, a vertex, a curved wall and a
//!   sketch pick refuse, each by its own name;
//! - each face is planar, faces up along the tool axis (outward normal,
//!   from the body's winding) and holds one height within [`LEVEL_TOL`];
//!   a sloping or down-facing face refuses by name, and so does a face of
//!   a body whose winding tells no outside (open, inside-out, ...);
//! - every picked face stands at one level; several levels refuse and
//!   list them;
//! - with a stock: the face lies inside the stock's plan and between its
//!   bottom and top; the removal is stock top minus face Z. Without a
//!   stock the proposal stands, with no stock top and no removal;
//! - a tilted Face refuses: the plane is proposed along setup Z only.
//!
//! Provenance: our own design (issue #6367 and its audit comment); the
//! stock-top to model-top setup is public CAM practice, behavior only.

use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::memo::Kept;
use super::{FeatureSel, GeoSel, OpParams, SrcRef};
use crate::geometry::feature::FaceKind;
use crate::geometry::{Point3, transform_point};
use crate::model;
use crate::pick::winding::{BodyWinding, verdict_for, winding_of};

/// One height, in mm: a face whose own Z varies more than this slopes,
/// and two faces further apart than this are two levels. Below any
/// posting precision (0.001 mm is the finest a shipped post writes).
pub const LEVEL_TOL: f64 = 1e-4;

/// Refusals, quoted by the tests and the UI.
pub const NOT_A_FACE_OP: &str = "only a Face proposes a finish plane";
pub const TILTED: &str = "a tilted Face - the finish plane is proposed only along the setup's Z axis";
pub const NOT_PICKED: &str = "the Face machines its whole source - pick a planar face to propose a finish plane";
pub const EDGE_PICK: &str = "an edge pick names no finish plane - pick flat faces only";
pub const VERTEX_PICK: &str = "a vertex pick names no finish plane - pick flat faces only";
pub const CURVED_PICK: &str = "a curved face names no finish plane - pick flat faces only";
pub const SKETCH_PICK: &str = "a sketch pick names no finish plane - pick flat faces of a model";
pub const GONE: &str = "a picked face is no longer in the model - re-pick it";
pub const NOT_PLANAR: &str = "the picked face is not planar";
pub const SLOPING: &str = "the picked face slopes - it is not square to the tool axis";
pub const FACES_DOWN: &str = "the picked face faces down - the tool cannot reach it from above";
/// The bodies whose winding tells no outside, so "faces up" is not known.
pub const OPEN_BODY: &str =
    "the picked face is on an open body (its shell has holes), so its outside is not known - repair the mesh, or pick a face of a closed body";
pub const INSIDE_OUT_BODY: &str =
    "the picked face is on a body whose facets are inside-out - re-export the model, or pick a face of another body";
pub const NON_MANIFOLD_BODY: &str =
    "the picked face is on a non-manifold body (more than two facets share an edge), so its outside is not known - repair the mesh, or pick a face of another body";
pub const MIXED_BODY: &str =
    "the picked face is on a body whose facets are wound both ways, so its outside is not known - repair the mesh, or pick a face of another body";
pub const NO_VOLUME_BODY: &str =
    "the picked face is on a body with no volume, so its outside is not known - pick a face of a solid body";
pub const ABOVE_STOCK: &str = "the picked face is above the stock top - there is no stock to face down to it";
pub const BELOW_STOCK: &str = "the picked face is below the stock bottom";
pub const OUTSIDE_STOCK: &str = "the picked face lies outside the stock's plan";
/// The start of the several-levels refusal; the levels follow it.
pub const SEVERAL_LEVELS: &str = "the picked faces lie at several heights";

/// The proposal: the finish plane a pick names, with both references
/// resolved in setup Z and the stock between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinishPlane {
    /// The picked face's height: the proposed finish (Cut Z) plane.
    pub face_z: f64,
    /// The stock top, the surface the Face starts from; None without stock.
    pub stock_top: Option<f64>,
    /// Stock top minus face Z (never negative); None without stock.
    pub removal: Option<f64>,
}

/// The finish plane `src` names for the Face `params`, or the reason it
/// names none, by the rule in this module's header.
pub fn finish_plane(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Result<FinishPlane, String> {
    if !matches!(params, OpParams::Face { .. }) {
        return Err(NOT_A_FACE_OP.into());
    }
    if params.tilt().is_some_and(|t| t.a_deg != 0.0 || t.b_deg != 0.0) {
        return Err(TILTED.into());
    }
    let SrcRef::Selection(items) = src else { return Err(NOT_PICKED.into()) };
    if items.is_empty() {
        return Err(super::SELECTION_EMPTY.into());
    }
    let faces = flats(world, setup, items)?;
    let lo = faces.iter().map(|f| f[0]).fold(f64::INFINITY, f64::min);
    let hi = faces.iter().map(|f| f[0]).fold(f64::NEG_INFINITY, f64::max);
    if hi - lo > LEVEL_TOL {
        let mut levels: Vec<f64> = Vec::new();
        for f in faces.iter() {
            if levels.iter().all(|l| (l - f[0]).abs() > LEVEL_TOL) {
                levels.push(f[0]);
            }
        }
        levels.sort_by(f64::total_cmp);
        let list: Vec<String> = levels.iter().map(|z| format!("Z{z:.3}")).collect();
        return Err(format!("{SEVERAL_LEVELS} ({}) - pick faces at one height", list.join(", ")));
    }
    let face_z = hi;
    let Some(stock) = crate::setup_stock::effective_stock_aabb(world, setup) else {
        return Ok(FinishPlane { face_z, stock_top: None, removal: None });
    };
    if face_z > stock.max.z + LEVEL_TOL {
        return Err(ABOVE_STOCK.into());
    }
    if face_z < stock.min.z - LEVEL_TOL {
        return Err(BELOW_STOCK.into());
    }
    let outside = |f: &[f64; 5]| f[3] < stock.min.x || f[1] > stock.max.x || f[4] < stock.min.y || f[2] > stock.max.y;
    if faces.iter().any(outside) {
        return Err(OUTSIDE_STOCK.into());
    }
    let removal = (stock.max.z - face_z).max(0.0);
    Ok(FinishPlane { face_z, stock_top: Some(stock.max.z), removal: Some(removal) })
}

/// The picked flat faces, each (Z, min X, min Y, max X, max Y) in setup
/// coordinates, or the first refusal. Kept per exact picks, meshes and
/// poses (the #6629 memo), so a still frame that shows the proposal
/// derives nothing again.
fn flats(world: &World, setup: Option<&str>, items: &[GeoSel]) -> Result<Arc<[[f64; 5]]>, String> {
    let fresh = || items.iter().map(|g| one_face(world, setup, g)).collect::<Result<Arc<[_]>, String>>();
    let Some(bodies) = super::memo::bodies_of(world, setup, items) else { return fresh() };
    if let Some(Kept::Flats(kept)) = super::memo::find_kept(items, &bodies, true) {
        return kept;
    }
    let got = fresh();
    super::memo::keep_kept(items, bodies, Kept::Flats(got.clone()));
    got
}

/// One picked flat face: (Z, min X, min Y, max X, max Y), or the refusal.
fn one_face(world: &World, setup: Option<&str>, g: &GeoSel) -> Result<[f64; 5], String> {
    let fid = match g.feature {
        FeatureSel::Face(fid) => fid,
        FeatureSel::Chain(_) => return Err(EDGE_PICK.into()),
        FeatureSel::Vertex(_) => return Err(VERTEX_PICK.into()),
        FeatureSel::Patch(_) => return Err(CURVED_PICK.into()),
        FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => return Err(SKETCH_PICK.into()),
    };
    let gone = || GONE.to_owned();
    let e = model::find_by_name(world, &g.entity).ok_or_else(gone)?;
    let features = model::features_of(world, &e).ok_or_else(gone)?;
    let f = features.faces.iter().find(|f| f.id == fid).ok_or_else(gone)?;
    if f.kind != FaceKind::Planar {
        return Err(NOT_PLANAR.into());
    }
    let loc = crate::setup_align::pose_in(world, &e, setup).unwrap_or_default(); // #326
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for &v in f.loops.iter().flat_map(|l| l.verts.iter()) {
        let Some(p) = features.verts.get(v as usize) else { continue };
        let w = transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot);
        for (i, c) in [w.x, w.y, w.z].into_iter().enumerate() {
            lo[i] = lo[i].min(c);
            hi[i] = hi[i].max(c);
        }
    }
    if !lo.iter().chain(hi.iter()).all(|c| c.is_finite()) {
        return Err(NOT_PLANAR.into());
    }
    if hi[2] - lo[2] > LEVEL_TOL {
        return Err(SLOPING.into());
    }
    // The outward side from the body's winding, posed into the setup like
    // the vertices. A body that tells no outside is refused here, in words
    // for a Face pick: the helper's own words are for an alignment.
    let tris = model::facets_of(world, &e).ok_or_else(gone)?;
    if let Some(why) = body_refusal(verdict_for(&winding_of(&tris), &f.facets)) {
        return Err(why.into());
    }
    let n = crate::pick::align::outward_normal(world, g, |w, e| crate::setup_align::pose_in(w, e, setup))?
        .ok_or_else(|| NOT_PLANAR.to_owned())?;
    if n[2] <= 0.0 {
        return Err(FACES_DOWN.into());
    }
    Ok([(lo[2] + hi[2]) / 2.0, lo[0], lo[1], hi[0], hi[1]])
}

/// Why a face of a body with this winding names no plane; None when the
/// winding is the outside.
fn body_refusal(v: Option<BodyWinding>) -> Option<&'static str> {
    Some(match v {
        Some(BodyWinding::Outward) => return None,
        Some(BodyWinding::Open) => OPEN_BODY,
        Some(BodyWinding::InsideOut) => INSIDE_OUT_BODY,
        Some(BodyWinding::NonManifold) => NON_MANIFOLD_BODY,
        Some(BodyWinding::Mixed) => MIXED_BODY,
        Some(BodyWinding::Flat) => NO_VOLUME_BODY,
        None => NOT_PLANAR, // no readable facet
    })
}

#[cfg(test)]
#[path = "face_plane_tests.rs"]
mod tests;
