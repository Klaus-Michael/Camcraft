//! Detect holes: the hole, boss and radial-hole lists of a source, read
//! from the same world-transformed facets generation machines (`material_of`),
//! split out of `material` along the domain seam (400-line law).
//!
//! Provenance: our own domain model - specced from public documentation of
//! commercial CAM workflows; no vendor source was consulted.

use super::*;

#[path = "hole_brep.rs"]
mod hole_brep;
#[cfg(test)]
#[path = "hole_brep_tests.rs"]
mod hole_brep_tests;
pub use hole_brep::{HoleCentreSource, MATCH_MM as BREP_HOLE_MATCH_MM, refine_hole_centres};

/// #6594 S2: the B-rep faces answer the centres of the holes found on one
/// model; any other source keeps the mesh fit of each hole.
fn brep_centres(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    holes: &mut [crate::drilling::Hole],
    facets: &[camcraft_geometry::geometry::Triangle],
) -> Vec<HoleCentreSource> {
    match src {
        SrcRef::Entity(name) => hole_brep::brep_hole_centres(world, setup, name, holes, facets),
        _ => holes.iter().map(|_| HoleCentreSource::MeshFit { why: "the source is not one model".to_owned() }).collect(),
    }
}

/// The source of the centre of each hole of `holes` (found on `src`), for a
/// readout (#6594 S2). A hole whose faces answer, but whose centre or radius
/// is not theirs (a list kept from before), reads as the mesh fit. It
/// changes nothing.
pub fn hole_centre_sources(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    holes: &[crate::drilling::Hole],
) -> Result<Vec<HoleCentreSource>, GenError> {
    let m = material_of(world, setup, src)?;
    let mut copy = holes.to_vec();
    let sources = brep_centres(world, setup, src, &mut copy, &m.facets);
    let same = |a: &crate::drilling::Hole, b: &crate::drilling::Hole| {
        (a.xy.x - b.xy.x).hypot(a.xy.y - b.xy.y) <= 1e-9 && (a.radius - b.radius).abs() <= 1e-9
    };
    Ok(sources
        .into_iter()
        .zip(holes.iter().zip(&copy))
        .map(|(s, (was, brep))| match s {
            HoleCentreSource::Brep { .. } if !same(was, brep) => HoleCentreSource::MeshFit {
                why: "the stored centre is the mesh fit; detect the holes again to take the faces' centre".to_owned(),
            },
            other => other,
        })
        .collect())
}

/// The hole list of one source, for the panel's Detect holes button:
/// the SAME world-transformed facets generation machines, so what is
/// detected is what will be drilled - a local-frame list would drift
/// from a moved part. A pure read; the caller (the UI, through a
/// command) decides what to do with the list.
pub fn holes_of(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
) -> Result<Vec<crate::drilling::Hole>, GenError> {
    let m = material_of(world, setup, src)?;
    let mut holes = crate::drilling::recognize(&m.facets);
    brep_centres(world, setup, src, &mut holes, &m.facets);
    Ok(holes)
}

/// The counterbore rings of one source, read from the same facets as
/// [`holes_of`] (#6535): the wide wall that recognition folds away.
pub fn counterbores_of(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
) -> Result<Vec<crate::drilling::Counterbore>, GenError> {
    let m = material_of(world, setup, src)?;
    Ok(crate::drilling::recognize_counterbores(&m.facets))
}

/// The boss list of one source (#985): the same world-transformed
/// facets, read for upright convex cylinders - what an external Thread
/// operation mills its thread on.
pub fn bosses_of(world: &World, setup: Option<&str>, src: &SrcRef) -> Result<Vec<crate::drilling::Hole>, GenError> {
    let m = material_of(world, setup, src)?;
    Ok(crate::drilling::recognize_bosses(&m.facets))
}

/// The radial hole list of one source, for Detect holes on a document
/// that holds a turret (M5.2 F2): the same world-transformed facets,
/// read a second way - closed cylindrical walls whose AXIS runs at
/// the spindle, found by the same weld law the Z pass runs.
pub fn cross_holes_of(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
) -> Result<Vec<crate::drilling::CrossHole>, GenError> {
    let m = material_of(world, setup, src)?;
    Ok(crate::drilling::recognize_cross(&m.facets))
}

/// Detect holes (M2.4 C; shared with the MCP server by #312): `params`
/// with its source's holes, read NOW, written into whichever hole list
/// the kind has - the drill, the boring ride and the thread mill store
/// the same `holes` shape - plus the drill's radial list when the
/// mesh has directed holes and the machine has a turret. On a mill
/// (#3448) no radial hole is stored: each one is named in
/// [`DetectedHoles::skipped`]. `name` words the refusals. The caller
/// commits the result as one undoable `EditOperationParams`, so the
/// app's Detect holes button and the MCP `detect_holes` tool store the
/// same list. A Bore op keeps only the holes its tool's one ring clears
/// (#1556); each one left out is named in [`DetectedHoles::skipped`].
pub fn detect_holes(
    world: &World,
    name: &str,
    params: &OpParams,
    setup: Option<&str>,
    src: &SrcRef,
) -> Result<DetectedHoles, String> {
    detect_holes_inner(world, name, params, setup, src, &super::HoleFilter::default(), false)
}

/// Detect holes for the desktop app (#7641): same recognition and rules as
/// [`detect_holes`], but stock-source refusals name the Source control instead
/// of the MCP `source: "..."` syntax.
pub fn detect_holes_for_ui(
    world: &World,
    name: &str,
    params: &OpParams,
    setup: Option<&str>,
    src: &SrcRef,
) -> Result<DetectedHoles, String> {
    detect_holes_inner(world, name, params, setup, src, &super::HoleFilter::default(), true)
}

/// Detect holes with an optional diameter/type filter (#6131).
pub fn detect_holes_filtered(
    world: &World,
    name: &str,
    params: &OpParams,
    setup: Option<&str>,
    src: &SrcRef,
    filter: &super::HoleFilter,
) -> Result<DetectedHoles, String> {
    detect_holes_inner(world, name, params, setup, src, filter, false)
}

fn detect_holes_inner(
    world: &World,
    name: &str,
    params: &OpParams,
    setup: Option<&str>,
    src: &SrcRef,
    filter: &super::HoleFilter,
    for_ui: bool,
) -> Result<DetectedHoles, String> {
    let mut params = params.clone();
    // #985: an external Thread operation lists bosses, read the same way.
    if let OpParams::Thread { external: true, holes, .. } = &mut params {
        if filter.hole_type.is_some() {
            return Err("hole_type filter does not apply to external thread bosses".into());
        }
        let mut found = bosses_of(world, setup, src).map_err(|e| e.to_string())?;
        if !filter.is_empty() {
            found.retain(|h| filter.matches_diameter(2.0 * h.radius));
        }
        if found.is_empty() {
            let place = super::detect_source::searched(src);
            let hint = if for_ui {
                super::detect_source::stock_hint_ui(world, name, src)
            } else {
                super::detect_source::stock_hint(world, name, src)
            };
            return Err(format!("no upright round bosses found in {place} - an external thread is milled on one{hint}"));
        }
        *holes = found;
        return Ok(DetectedHoles { params, skipped: Vec::new(), undersize: Vec::new(), counterbores: Vec::new() });
    }
    let is_drill = matches!(params, OpParams::Drill { .. });
    let holes: &mut Vec<_> = match &mut params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes,
        _ => return Err(format!("'{name}' is not a drilling operation")),
    };
    let mat = material_of(world, setup, src).map_err(|e| e.to_string())?;
    let ((mut axial, mut found_cross, mut rings), misfits) = crate::drilling::analyze_noted(&mat.facets);
    // #6594 S2: before the filter, so it reads the B-rep diameter. The
    // counterbore rings follow their holes, so a Bore still finds each ring.
    let before = axial.clone();
    brep_centres(world, setup, src, &mut axial, &mat.facets);
    if let SrcRef::Entity(name) = src {
        hole_brep::brep_ring_centres(world, setup, name, &mut rings, &before, &axial, &mat.facets);
    }
    if !filter.is_empty() {
        let tap_dias = super::document_tap_diameters(world);
        axial.retain(|h| filter.matches(h, &tap_dias));
        found_cross.retain(|h| filter.matches_cross(h));
    }
    // #2601: directed mouths are read on every machine. #6780: a bore
    // whose mouth is a hole in the bottom face is named, never stored
    // as a top hole. A side hole turned mouth-down has no such face
    // and stays in the radial list. #3448: a mill has no turret, so
    // each other one is named in `skipped`. Only a Drill stores it.
    // #7012: a wall that missed its fit is named, never stored.
    let mut bottom_notes: Vec<String> = misfits.iter().map(crate::drilling::Unfitted::note).collect();
    found_cross.retain(|h| match crate::drilling::bottom_opening_note(&mat.facets, h) {
        Some(note) => {
            bottom_notes.push(note);
            false
        }
        None => true,
    });
    let radial = if is_drill { found_cross } else { Vec::new() };
    let (radial, side) = super::cross_reach::keep_reachable(world, setup, radial);
    if axial.is_empty() && radial.is_empty() {
        if !bottom_notes.is_empty() || !side.is_empty() {
            let mut notes = bottom_notes.clone();
            notes.extend(side.iter().cloned());
            let lead = if is_drill {
                "no hole this Drill op can make along Z"
            } else {
                "no Z-axis hole this op can make"
            };
            return Err(format!("{lead}: {}", notes.join("; ")));
        }
        let place = super::detect_source::searched(src);
        let hint = if for_ui {
            super::detect_source::stock_hint_ui(world, name, src)
        } else {
            super::detect_source::stock_hint(world, name, src)
        };
        let what = if is_drill { "drilled holes" } else { "Z-axis holes" };
        let note = if is_drill { "Z or radial" } else { "this ride reads only those" };
        return Err(format!("no {what} found in {place} - {note}{hint}"));
    }
    *holes = axial;
    crate::thread_callout_ops::take_thread_radii(world, src, setup, &mut params); // #6374
    // #6535: a Bore op bores the counterbore ring that opens at the
    // mouth; a ring it cannot reach is named, never stored.
    let mut ring_notes = Vec::new();
    let mut skipped_rings = Vec::new();
    if let OpParams::Bore { holes, .. } = &mut params {
        (ring_notes, skipped_rings) = super::bore_rings::take_rings(holes, &rings);
        if holes.is_empty() {
            let mut why = skipped_rings;
            why.extend(bottom_notes.iter().cloned());
            return Err(format!("no hole this Bore op can make: {}", why.join("; ")));
        }
    }
    // #1556: a Bore op's ride is one ring; a hole wider than that ring
    // clears would leave a core - left out here, named, never stored.
    let mut skipped = super::bore_reach::skip_unborable(world, name, &mut params)?;
    skipped.extend(skipped_rings);
    skipped.extend(bottom_notes);
    skipped.extend(side);
    if let OpParams::Drill { cross, .. } = &mut params {
        *cross = radial;
    }
    // #2496: a hole wider than the drill stays (a pilot), named by size.
    let undersize = super::drill_size::detect_notes(world, name, &params);
    Ok(DetectedHoles { params, skipped, undersize, counterbores: ring_notes })
}
