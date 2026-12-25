//! The 3D Finish's and the 3D Pocket's picked faces (#4734, #5184), read from the world: a face
//! selection names the faces the path keeps to - the tool centre stays
//! within a tool radius of their footprint along the tool axis - and a
//! pick that cannot limit the path is named in a note, never silently
//! read as the whole model. The drive mesh, the gouge laws and the
//! verify still read every facet of the picked model; only the cut is
//! kept to the picks (`finish_clip::clip_path`).
//!
//! Each face resolves to FACET INDICES of its model, the rotary picks'
//! own device (`rotary_picks`): a one-model selection's material is
//! that model's facets in order, so the indices name the same facets
//! in whatever frame the job carries the material into.
//!
//! Provenance: our own resolution over the feature layer's face and
//! patch ids; the footprint is the plain XY projection of a triangle
//! set, united (computational geometry textbook material). No vendor
//! material.

use flecs_ecs::prelude::World;

use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::feature;
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::model;
use crate::schema::Operation;

use super::types::{CornerStyle, FeatureSel, GeoSel, OpParams, SrcRef};

/// The label of the kind that a selection drives (its refusals and notes name it).
fn kind_of(params: &OpParams) -> &'static str {
    if matches!(params, OpParams::Pocket3D { .. }) { "3D Pocket" } else { "3D Finish" }
}
/// Below this (mm^2) a projected facet, or the whole footprint, is nothing.
const AREA_EPS: f64 = 1e-6;

/// What a 3D Finish selection resolved to.
pub(super) enum Picked {
    /// The picked faces' facets, as indices into the picked model's
    /// facet list, and the labels of the picks that are not faces.
    /// `open`: the footprint may grow past its open edges (#5181: a 3D
    /// Pocket whose Boundary settings are not edited, or whose one edit
    /// is a positive offset, #5678). `grow`: that offset and its corner
    /// style, by which the footprint itself grows. `shrink`: a negative
    /// offset (as a positive distance) and its corner style, by which the
    /// footprint shrinks (#5998). `unmoved`: the offset is set beside
    /// other Boundary controls, so it moves only the Boundary area the
    /// picks are cut to, not their footprint (#5998 case 2).
    Faces { facets: Vec<u32>, faces: usize, others: Vec<String>, open: bool, grow: Option<(f64, CornerStyle)>, shrink: Option<(f64, CornerStyle)>, unmoved: bool },
    /// The selection cannot limit the path; the reason, said by name.
    Unusable(String),
}

/// The picks of a 3D Finish whose source is a selection; None for every
/// other kind and source (the whole-model read, untouched).
pub(super) fn picks_of(world: &World, op: &Operation) -> Option<Result<Picked, GenError>> {
    let SrcRef::Selection(items) = &op.src else { return None };
    let pocket = matches!(op.params, OpParams::Pocket3D { .. });
    // #5678: a positive Boundary offset grows the picked footprint, and
    // never takes away the open-edge growth that no offset gives.
    let grow = if pocket { op.area.grows_selection() } else { None };
    let open = pocket && (grow.is_some() || !op.area.has_boundary_edits());
    // #5998: a negative offset under the same rule shrinks it; beside
    // other Boundary controls the offset moves only the Boundary area the
    // picks are cut to (the silhouette, or an open boundary's side), not
    // their footprint, and the operation says so.
    let shrink = if pocket { op.area.shrinks_selection() } else { None };
    let unmoved = pocket && op.area.offset.is_finite() && op.area.offset != 0.0 && grow.is_none() && shrink.is_none();
    let fit = Fit { open, grow, shrink, unmoved };
    matches!(op.params, OpParams::Finish3D { .. } | OpParams::Pocket3D { .. }).then(|| resolve(world, items, kind_of(&op.params), fit))
}

/// How the Boundary offset fits the picks' footprint (`Picked::Faces`).
struct Fit {
    open: bool,
    grow: Option<(f64, CornerStyle)>,
    shrink: Option<(f64, CornerStyle)>,
    unmoved: bool,
}

fn resolve(world: &World, items: &[GeoSel], kind: &str, fit: Fit) -> Result<Picked, GenError> {
    let Fit { open, grow, shrink, unmoved } = fit;
    let Some(first) = items.first() else {
        return Ok(Picked::Unusable("the selection is empty".into()));
    };
    if let Some(other) = items.iter().find(|g| g.entity != first.entity) {
        return Ok(Picked::Unusable(format!("the picks are on different models ('{}' and '{}')", first.entity, other.entity)));
    }
    let gone = |label: &str| GenError::Invalid(format!("{kind}: {label} is no longer in the model: re-pick it"));
    let name = first.entity.as_str();
    let mut facets: Vec<u32> = Vec::new();
    let mut faces = 0usize;
    let mut others = Vec::new();
    let mut features = None;
    for g in items {
        let label = crate::pick::geo_label(world, g);
        let fids = match g.feature {
            FeatureSel::Face(_) | FeatureSel::Patch(_) => {
                if features.is_none() {
                    features = model::find_by_name(world, name).and_then(|e| model::features_of(world, &e));
                }
                let fs = features.as_ref().ok_or_else(|| gone(&format!("'{name}'")))?;
                match g.feature {
                    FeatureSel::Patch(pid) => feature::patches(fs).into_iter().find(|p| p.id == pid).ok_or_else(|| gone(&label))?.faces,
                    FeatureSel::Face(fid) => vec![fid],
                    _ => Vec::new(),
                }
            }
            FeatureSel::Chain(_) | FeatureSel::Vertex(_) | FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => {
                others.push(label);
                continue;
            }
        };
        let Some(fs) = features.as_ref() else { continue };
        for fid in fids {
            let face = fs.faces.iter().find(|f| f.id == fid).ok_or_else(|| gone(&label))?;
            facets.extend(face.facets.iter().copied());
        }
        faces += 1;
    }
    if faces == 0 {
        return Ok(Picked::Unusable(format!("{} is not a face", list(&others))));
    }
    Ok(Picked::Faces { facets, faces, others, open, grow, shrink, unmoved })
}

fn list(labels: &[String]) -> String {
    match labels {
        [one] => one.clone(),
        [first, rest @ ..] => format!("{first} and {} more", rest.len()),
        [] => "the selection".into(),
    }
}

/// How the picks limit the path: the footprint the tool centre keeps
/// near (None is the whole model), and the note that names what the
/// picks could not do.
pub(super) struct Limit {
    pub(super) footprint: Option<Region>,
    pub(super) note: Option<String>,
    /// #5181: the lowest Z of the picked faces, where the footprint may
    /// grow past its open edges (`open_edge::past_open_picks`); None
    /// where it stays as picked.
    pub(super) open_floor: Option<f64>,
    /// #5678: the positive Boundary offset (mm) and its corner style by
    /// which the footprint grows (`open_edge::grown_by_offset`); None
    /// where the offset is not the selection's own.
    pub(super) grow: Option<(f64, CornerStyle)>,
}

/// A selection that cannot limit the path. The 3D Finish says so in a
/// note and machines the whole model; the 3D Pocket REFUSES by name
/// (#5184): it would clear more than the user picked.
fn whole(kind: &str, reason: &str, refuse: bool) -> Result<Limit, GenError> {
    if refuse {
        return Err(GenError::Invalid(format!(
            "{kind} cannot keep to the selection: {reason} - pick the floor of the pocket (a face the tool sees from above), or pick the whole model"
        )));
    }
    Ok(Limit {
        footprint: None,
        note: Some(format!(
            "{kind} machines the whole model: {reason}, so the selection cannot limit the path - pick faces the tool sees from above, or set a machining boundary"
        )),
        open_floor: None,
        grow: None,
    })
}

/// The picks read against `material` (the picked model's facets, in the
/// job's own frame, +Z the tool axis). No selection limits nothing and
/// says nothing.
pub(super) fn limit(picks: Option<Result<Picked, GenError>>, material: &[Triangle], kind: &str, refuse: bool) -> Result<Limit, GenError> {
    let Some(picks) = picks else { return Ok(Limit { footprint: None, note: None, open_floor: None, grow: None }) };
    let (facets, faces, others, open, grow, shrink, unmoved) = match picks? {
        Picked::Unusable(reason) => return whole(kind, &reason, refuse),
        Picked::Faces { facets, faces, others, open, grow, shrink, unmoved } => (facets, faces, others, open, grow, shrink, unmoved),
    };
    let mut loops = Vec::with_capacity(facets.len());
    let mut floor = f64::INFINITY;
    for i in facets {
        let Some(t) = material.get(i as usize) else {
            return Err(GenError::Invalid(format!("{kind}: a picked face is no longer in the model: re-pick it")));
        };
        let (a, b, c) = (Point2::new(t.a.x, t.a.y), Point2::new(t.b.x, t.b.y), Point2::new(t.c.x, t.c.y));
        let twice = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if !twice.is_finite() || twice.abs() < 2.0 * AREA_EPS {
            continue; // seen edge-on along the tool axis, or degenerate
        }
        // The union wants material counter-clockwise, whichever way the face looks.
        let pts = if twice > 0.0 { vec![a, b, c] } else { vec![a, c, b] };
        if let Ok(l) = Loop::new(pts) {
            loops.push(l);
            floor = floor.min(t.a.z).min(t.b.z).min(t.c.z);
        }
    }
    if loops.is_empty() {
        let what = if faces == 1 { "the picked face stands" } else { "the picked faces stand" };
        return whole(kind, &format!("{what} along the tool axis and bound no area"), refuse);
    }
    let footprint = Region::union_all(loops)?;
    if footprint.area().abs() < AREA_EPS {
        return whole(kind, "the picked faces bound no area", refuse);
    }
    // #5998: a negative Boundary offset shrinks the footprint itself; one
    // that leaves nothing is refused by name, never read as the silhouette.
    let mut gone = 0;
    let footprint = match shrink {
        Some((d, corner)) => {
            let shrunk = super::boundary::grow(&footprint, -d, corner)?;
            if shrunk.area().abs() < AREA_EPS {
                return Err(GenError::Empty(format!(
                    "{kind}: the negative Boundary offset leaves nothing of the picked faces - make the offset smaller, or re-pick"
                )));
            }
            gone = parts(&footprint).saturating_sub(parts(&shrunk));
            shrunk
        }
        None => footprint,
    };
    let picks_note = (!others.is_empty()).then(|| format!("{kind} keeps to the picked faces; {} is not a face and does not limit the path", list(&others)));
    let offset_note = unmoved.then(|| {
        format!("{kind}: the Boundary offset does not move the footprint of the picked faces beside the other Boundary settings; it moves only the Boundary area that the picks are cut to")
    });
    // #7657: a pick the shrink removes while others stay is not cut: say so.
    let gone_note = (gone > 0).then(|| match gone {
        1 => format!("{kind}: the negative Boundary offset leaves nothing of one picked face; it is not cut"),
        n => format!("{kind}: the negative Boundary offset leaves nothing of {n} picked faces; they are not cut"),
    });
    let note = [picks_note, offset_note, gone_note].into_iter().flatten().reduce(|a, b| format!("{a}. {b}"));
    let open_floor = (open && floor.is_finite()).then_some(floor);
    Ok(Limit { footprint: Some(footprint), note, open_floor, grow })
}

/// The separate pieces of a region (its outer loops, holes not counted).
fn parts(r: &Region) -> usize {
    r.loops().iter().filter(|l| l.area() > 0.0).count()
}

/// The 3D Pocket's region kept to the picked faces (#5184): the model's
/// silhouette cut down to the footprint of the picks. An empty answer
/// is refused by name - the picks lie outside the machining area.
pub(super) fn keep_region(region: Region, footprint: &Region) -> Result<Region, GenError> {
    let both = region.intersect(footprint)?;
    if both.area().abs() < AREA_EPS {
        return Err(GenError::Empty(
            "3D Pocket: none of the picked faces lies inside the machining area - relax the Boundary settings, or re-pick".into(),
        ));
    }
    Ok(both)
}
