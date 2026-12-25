//! Heights measured from the operation's own selection (M11.3 A): the Z
//! span of the geometry an operation machines, read through the same
//! feature walk generation runs. Provenance: our own design notes and
//! the public CAM convention of a height "from the selection"; no
//! vendor material consulted.
//!
//! The rule, per source - the span is (lowest Z, highest Z) in WORLD
//! coordinates, through each entity's placement:
//!
//! - `SrcRef::Selection` - the union over every pick of:
//!   - a picked face: its boundary loops' vertices (a planar face's Z
//!     extent is its boundary's; a flat face's span is its own Z, twice);
//!   - a welded wall (patch): every strip face of the weld, same rule -
//!     so a dome's crown counts even where no rim runs over it;
//!   - an edge chain (closed loop or open run): its points.
//! - `SrcRef::Entity` - that entity's world bounding box.
//! - `SrcRef::Stock` - the setup's stock box. The stock IS the selection
//!   of a stock-sourced operation; resolving (not refusing) means a
//!   later source change can never strand a height that was legal when
//!   it was written - it re-resolves against the new source, the op goes
//!   Stale, and the panel echoes the new Z.
//!
//! Top / Clearance / Retract take the highest Z, Bottom the lowest (the
//! reference names its end: [`HeightReference::TopOfSelection`] /
//! [`HeightReference::BottomOfSelection`]); the offset adds as for every
//! other reference. A selection that yields no finite Z refuses by name
//! - never a silent 0.

use std::sync::Arc;

use super::*;
use crate::schema::Location;

/// The empty-pick-list refusal, quoted by the command door and by
/// generation alike.
pub const SELECTION_EMPTY: &str =
    "the selection is empty - pick faces or edges in the Geometry section";
/// Asked without the operation's source in hand (a context that only
/// knows the setup): never guessed.
pub const SELECTION_UNKNOWN: &str = "no operation selection in this context";

/// The (lowest, highest) world Z of an operation's own source geometry,
/// by the rule in this module's header. Err is the reason, phrased for a
/// diagnostic the user can act on.
pub fn selection_z_range(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
) -> Result<(f64, f64), &'static str> {
    // Fresh on the authoritative path; the frame memo only inside a
    // display scope (`sketch_memo::display_heights`).
    if let Some(sketch_span) = super::sketch_memo::sketch_z_for_heights(world, src) {
        return sketch_span;
    }
    let span = match src {
        SrcRef::Stock => crate::setup_stock::effective_stock_aabb(world, setup)
            .map(|b| (b.min.z, b.max.z))
            .ok_or("no stock yet - set it up in Setup > Stock")?,
        SrcRef::Entity(name) => {
            let e = model::find_by_name(world, name)
                .ok_or("the operation's source entity is gone")?;
            // #326: the source as its setup holds it.
            crate::setup_align::entity_aabb_in(world, &e, setup)
                .map(|b| (b.min.z, b.max.z))
                .ok_or("the operation's source entity carries no geometry")?
        }
        SrcRef::Selection(items) => picks_z_range(world, setup, items)?,
    };
    let (lo, hi) = span;
    if lo.is_finite() && hi.is_finite() && lo <= hi {
        Ok((lo, hi))
    } else {
        Err("the selection has no finite height")
    }
}

// #6367: a picked planar face as the Face finish plane (data only).
#[path = "face_plane.rs"]
pub mod face_plane;

#[path = "heights_sel_memo.rs"]
mod memo;
pub(crate) use memo::{holds as picks_z_memo_holds, prune as prune_picks_z_memo};

/// The picks' half of [`selection_z_range`], memoized by exact geometry pointer and pose.
fn picks_z_range(world: &World, setup: Option<&str>, items: &[GeoSel]) -> Result<(f64, f64), &'static str> {
    if items.is_empty() {
        return Err(SELECTION_EMPTY);
    }
    let Some(bodies) = memo::bodies_of(world, setup, items) else {
        return picks_z_range_fresh(world, setup, items);
    };
    if let Some(span) = memo::find(items, &bodies) {
        return Ok(span);
    }
    let span = picks_z_range_fresh(world, setup, items)?;
    memo::keep(items, bodies, span);
    Ok(span)
}

fn picks_z_range_fresh(world: &World, setup: Option<&str>, items: &[GeoSel]) -> Result<(f64, f64), &'static str> {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut per_entity: std::collections::HashMap<&str, (Arc<crate::geometry::feature::Features>, Location)> =
        std::collections::HashMap::new();
    for g in items {
        let (features_arc, loc) = match per_entity.entry(g.entity.as_str()) {
            std::collections::hash_map::Entry::Occupied(o) => o.into_mut(),
            std::collections::hash_map::Entry::Vacant(v) => {
                let entity = model::find_by_name(world, &g.entity)
                    .ok_or("a picked entity is gone - re-pick the selection")?;
                let features = model::features_of(world, &entity)
                    .ok_or("a picked entity carries no geometry - re-pick the selection")?;
                let loc = crate::setup_align::pose_in(world, &entity, setup).unwrap_or_default(); // #326
                v.insert((features, loc))
            }
        };
        let (features, loc) = (features_arc.as_ref(), *loc);
        let mut take = |vi: u32| {
            if let Some(p) = features.verts.get(vi as usize) {
                let w = transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot);
                lo = lo.min(w.z);
                hi = hi.max(w.z);
            }
        };
        let gone = "a picked feature is no longer in the model - re-pick it";
        match g.feature {
            FeatureSel::Face(fid) => {
                let f = features.faces.iter().find(|f| f.id == fid).ok_or(gone)?;
                f.loops.iter().flat_map(|l| l.verts.iter()).for_each(|&v| take(v));
            }
            FeatureSel::Patch(pid) => {
                let p = feature::patches(features)
                    .into_iter()
                    .find(|p| p.id == pid)
                    .ok_or(gone)?;
                for f in features.faces.iter().filter(|f| p.faces.contains(&f.id)) {
                    f.loops.iter().flat_map(|l| l.verts.iter()).for_each(|&v| take(v));
                }
            }
            FeatureSel::Vertex(vid) => {
                take(feature::resolve_vertex(features, vid).ok_or(gone)?);
            }
            FeatureSel::Chain(cid) => {
                let c = model::find_by_name(world, &g.entity).and_then(|e| crate::pick::resolve_chain_of(world, &e, features_arc, cid)).ok_or(gone)?;
                for p in feature::chain_points(features, &c) {
                    let w = transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot);
                    lo = lo.min(w.z);
                    hi = hi.max(w.z);
                }
            }
            FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => {
                return Err("sketch features require a DXF profile entity");
            }
        }
    }
    Ok((lo, hi))
}

/// The base Z of a selection reference: the span's end it names. `src`
/// None (a caller holding no operation) is unresolved, never a guess.
pub(super) fn selection_base(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    r: HeightReference,
) -> Option<f64> {
    let (lo, hi) = selection_z_range(world, setup, src?).ok()?;
    match r {
        HeightReference::BottomOfSelection => Some(lo),
        _ => Some(hi),
    }
}

/// The command door's question (M11.3 A): every height of `params` that
/// reads the selection must resolve against `src`, else the refusal
/// names the height's source and why - at creation, at a parameter
/// edit and at a source change, before any generator sees it.
pub fn selection_heights_sane(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Option<String> {
    let mut uses = false;
    params.for_each_height(|h| uses |= h.reference.is_selection());
    if !uses {
        return None;
    }
    selection_z_range(world, setup, src)
        .err()
        .map(|why| format!("a height is measured From: Selection, which does not resolve: {why}"))
}

/// Ordering sanity on resolved values: an operation whose top is not
/// above its bottom (or whose finished cut is not below its first stage)
/// is refused at command creation. A height that cannot resolve is not
/// here's business: generation refuses it by name. Read the checked tilt
/// frame so mixed reference heights use the same axis as generation.
#[must_use]
pub fn depth_sane(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    params: &OpParams,
) -> bool {
    if super::floor_stock_depth_refusal(world, setup, src, params).is_some() {
        return false;
    }
    let Ok(frame) = OpFrame::new(setup.map(str::to_owned), params.tilt()).checked_frame() else {
        return true; // an invalid tilt is refused by its own command door
    };
    let Ok(r) = resolve_params_folded(world, setup, src, params, frame.as_ref()) else {
        return true; // unresolved is refused elsewhere, never a false lie here
    };
    match params {
        OpParams::Face { .. } => match (r.face_top, r.bottom) {
            (Some(t), Some(c)) => t >= c,
            _ => true,
        },
        // #1409: a Facing whose top meets its facing plane is a part
        // already at length - legal to create, and its generate says
        // "nothing to face" by name, rather than this door calling a
        // level window an upward cut.
        OpParams::Facing { .. } => match (r.top, r.bottom) {
            (Some(t), Some(b)) => t >= b,
            _ => true,
        },
        _ => match (r.top, r.bottom) {
            (Some(t), Some(b)) => t > b,
            _ => true,
        },
    }
}

/// The microlift door (#774): a trochoidal slot's lifted return must
/// not rise above the clearance plane, read on the resolved heights
/// ([`OpParams::microlift_refusal`] holds the rule). An unresolved
/// height is refused elsewhere, by name.
#[must_use]
pub fn microlift_sane(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    params: &OpParams,
) -> Option<String> {
    let r = resolve_params(world, setup, src, params).ok()?;
    params.microlift_refusal(r.clearance, r.top?)
}

/// The tab door (#5978): a 2D Contour tab taller than the resolved cut
/// depth, in the generator's words
/// ([`crate::machining2d::tab_depth_refusal`]). An unresolved height is
/// refused elsewhere, by name.
#[must_use]
pub fn contour_tab_refusal(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Option<String> {
    let OpParams::Contour { tab_count, tab_height, .. } = params else {
        return None;
    };
    let frame = OpFrame::new(setup.map(str::to_owned), params.tilt()).checked_frame().ok()?;
    let heights = resolve_params_folded(world, setup, Some(src), params, frame.as_ref()).ok()?;
    crate::machining2d::tab_depth_refusal(*tab_count, *tab_height, heights.top?, heights.bottom?)
}

/// Refuse an enabled contour finish sequence whose resolved depth ladder
/// exceeds the motion planner's total pass bound, before a command exists.
#[must_use]
pub fn contour_finish_work_refusal(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Option<String> {
    let OpParams::Contour { finish: Some(finish), stepdown, links, .. } = params else {
        return None;
    };
    let opframe = OpFrame::new(setup.map(str::to_owned), params.tilt());
    let frame = opframe.checked_frame().ok()?;
    let heights = resolve_params_folded(world, setup, Some(src), params, frame.as_ref()).ok()?;
    let material = opframe.material_of(world, src).ok()?;
    let mut approach = links.approach;
    approach.stock_top = super::area::stock_top(world, setup, &material.facets, material.top, frame.as_ref());
    match crate::machining2d::cut_levels_for(heights.top?, &approach, heights.bottom?, *stepdown) {
        Ok(levels) => finish.work_refusal(levels.len()),
        Err(why) => Some(why.to_string()),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{History, ImportModel};
    use crate::geometry::cube;

    fn face(clearance_z: Height) -> OpParams {
        OpParams::Face { floor_stock: 0.0, holes: Default::default(),
            tilt: None,
            blend_turns: false, blend_radius: None,
            stepover: 8.0,
            clearance_z,
            cut_z: Height::fixed(-0.5),
            top_z: None,
            stepdown: None,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            picks: Default::default(),
        }
    }

    fn digest(world: &World, p: &OpParams, src: &SrcRef) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        p.stamp_with(world, None, Some(src), &mut h);
        h.finish()
    }

    /// The digest law of the appended tags: params that never read the
    /// selection digest identically whatever the source (no byte moves
    /// for any pre-M11.3 op), and a Selection height digests the Z it
    /// resolves to - so two sources with different spans differ.
    #[test]
    fn the_stamp_reads_the_selection_only_when_a_height_does() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let lo_mesh = cube(Point3::ZERO, Point3::new(1.0, 1.0, 2.0));
        let hi_mesh = cube(Point3::ZERO, Point3::new(1.0, 1.0, 7.0));
        h.execute(&world, ImportModel::from_mesh("lo", lo_mesh));
        h.execute(&world, ImportModel::from_mesh("hi", hi_mesh));
        let lo = SrcRef::Entity("lo".into());
        let hi = SrcRef::Entity("hi".into());
        let fixed = face(Height::fixed(25.0));
        assert_eq!(digest(&world, &fixed, &lo), digest(&world, &fixed, &hi));
        let sel = face(Height::of(HeightReference::TopOfSelection, 25.0));
        assert_ne!(digest(&world, &sel, &lo), digest(&world, &sel, &hi));
        assert_ne!(digest(&world, &sel, &lo), digest(&world, &fixed, &lo), "the tag is its own");
        let bot = face(Height::of(HeightReference::BottomOfSelection, 25.0));
        assert_ne!(digest(&world, &sel, &lo), digest(&world, &bot, &lo), "the two ends differ");
    }

    /// A document whose mesh a kept span names, on this thread or another.
    fn kept_span(name: &str) -> std::sync::Weak<[Triangle]> {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh(name, cube(Point3::ZERO, Point3::new(2.0, 2.0, 5.0))));
        let e = model::find_by_name(&world, name).expect("the model");
        let fid = model::features_of(&world, &e).expect("features").faces.first().expect("a face").id;
        let picks = SrcRef::Selection(vec![GeoSel { entity: name.into(), feature: FeatureSel::Face(fid) }]);
        assert!(selection_z_range(&world, None, &picks).is_ok());
        let w = Arc::downgrade(&model::facets_of(&world, &e).expect("facets"));
        assert!(memo::holds(&w), "the span is kept");
        drop((h, world));
        w
    }

    /// #6629: a closed document leaves the kept spans, without a later
    /// span lookup, also when another thread kept the span.
    #[test]
    fn a_closed_document_frees_its_kept_selection_spans() {
        let here = kept_span("closed_here");
        let there = std::thread::spawn(|| kept_span("closed_there")).join().expect("the worker");
        for w in [&here, &there] {
            assert_eq!(w.strong_count(), 0, "the document let go of the mesh");
        }
        crate::world::forget_closed_document();
        assert!(!memo::holds(&here), "no kept span holds this thread's allocation");
        assert!(!memo::holds(&there), "nor the worker's");
    }

    /// #6629: a new document prunes the kept spans too.
    #[test]
    fn a_new_document_frees_the_kept_selection_spans() {
        let gone = kept_span("replaced");
        assert_eq!(gone.strong_count(), 0);
        let _empty = crate::world::new_world();
        assert!(!memo::holds(&gone), "no kept span holds the old allocation");
    }
}
