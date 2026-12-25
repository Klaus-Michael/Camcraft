//! Side Auto of a picked Contour (#1933): the heights the picked rings
//! stand at and the material they belong to, read from the world and
//! handed to the level law (`machining2d::auto_side`). Provenance: our
//! own design notes on 2.5D profiling; no vendor material consulted.

use super::*;

/// The Z span of the picks that spell `loops`: every closed chain, every
/// open run the stitcher closed into a ring (`stitched`), every closed
/// face loop and every closed patch ring - in the setup frame, or along
/// the tilted frame's axis. `None` when no pick carries a point.
fn pick_span(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    stitched: &HashMap<usize, usize>,
    frame: Option<&crate::cl::TiltedFrame>,
) -> Option<(f64, f64)> {
    let opframe = OpFrame::new(setup.map(str::to_owned), None);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (gi, g) in items.iter().enumerate() {
        let Some(entity) = model::find_by_name(world, &g.entity) else { continue };
        let Some(features) = model::features_of(world, &entity) else { continue };
        let loc = opframe.pose_in_setup(world, &entity).unwrap_or_default();
        let verts: Vec<[f64; 3]> = match &g.feature {
            FeatureSel::Chain(cid) => match crate::pick::resolve_chain_of(world, &entity, &features, *cid) {
                Some(c) if c.closed || stitched.contains_key(&gi) => feature::chain_points(&features, &c),
                _ => Vec::new(),
            },
            FeatureSel::Face(fid) => features
                .faces
                .iter()
                .filter(|f| f.id == *fid)
                .flat_map(|f| f.loops.iter().filter(|l| !matches!(l.kind, LoopKind::Open)))
                .flat_map(|l| l.verts.iter().filter_map(|&vi| features.verts.get(vi as usize).copied()))
                .collect(),
            FeatureSel::Patch(pid) => feature::patch_rings(&features, *pid)
                .unwrap_or_default()
                .iter()
                .filter(|r| r.closed)
                .flat_map(|r| r.verts.iter().filter_map(|&vi| features.verts.get(vi as usize).copied()))
                .collect(),
            FeatureSel::Vertex(_)
            | FeatureSel::SketchChain(_)
            | FeatureSel::SketchLayer(_) => Vec::new(),
        };
        for p in verts {
            let w = transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot);
            let z = frame.map_or(w.z, |f| f.z_local(w));
            if z.is_finite() {
                (lo, hi) = (lo.min(z), hi.max(z));
            }
        }
    }
    (lo <= hi).then_some((lo, hi))
}

/// Side Auto for the rings `loops` that the picks `items` spell. No
/// readable material, or no pick height, keeps the old answer: Outside.
/// The part's XY outline rides along for rings with no material at
/// their level (a sheet part): there the outline decides, as before.
pub(super) fn auto_side_of_picks(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    loops: &[Loop],
    stitched: &HashMap<usize, usize>,
    frame: Option<&crate::cl::TiltedFrame>,
    per_ring: bool,
) -> Result<machining2d::AutoSide, GenError> {
    let Some((lo, hi)) = pick_span(world, setup, items, stitched, frame) else {
        return Ok(machining2d::AutoSide::Outside);
    };
    let Ok(m) = material_of(world, setup, &SrcRef::Selection(items.to_vec())) else {
        return Ok(machining2d::AutoSide::Outside);
    };
    let facets = match frame {
        Some(f) => f.local_facets(&m.facets),
        None => m.facets,
    };
    let rings = Region::new(loops.to_vec())?;
    if !per_ring {
        return machining2d::auto_side(&rings, &facets, &m.bodies, || silhouette(&facets), lo, hi);
    }
    // #6382: one answer for the union of the rings lets an island rim and
    // a larger bore rim share the bore's side - the island would be cut
    // from inside its own metal. Each piece reads the law on its own; a
    // selection whose pieces need different sides is refused by name.
    let read = |r: &Region| machining2d::auto_side(r, &facets, &m.bodies, || silhouette(&facets), lo, hi);
    let mut seen: Option<machining2d::AutoSide> = None;
    for piece in pieces(&rings)? {
        let side = piece_side(&piece, &read)?;
        match &seen {
            _ if matches!(side, machining2d::AutoSide::Undecided(_)) => return Ok(side),
            Some(s) if *s != side => return Ok(machining2d::AutoSide::Undecided(MIXED_SIDES.into())),
            _ => seen = Some(side),
        }
    }
    Ok(seen.unwrap_or(machining2d::AutoSide::Outside))
}

/// The refusal when the picked pieces resolve to different sides (#6382).
const MIXED_SIDES: &str = "Side Auto: the picked edges need different sides; pick them in separate operations";

/// The side of one piece, held against EVERY ring of it. A ring is a
/// hole of its piece by nesting, not by material, and the piece's own
/// reading mixes the bands of all its rings: an island picked with the
/// outline but without its pocket rim is a hole of the outline piece,
/// and a pocket floor rim picked with bores whose rims outweigh it
/// reads Outside. So each ring's own disc reads the law too: the outer
/// ring must take the piece's side, each hole the other side (a bore's
/// disc bounds air: Inside, under an Outside piece). A ring that
/// disagrees makes the piece mixed, and an undecided ring refuses.
fn piece_side(
    piece: &Region,
    read: &dyn Fn(&Region) -> Result<machining2d::AutoSide, GenError>,
) -> Result<machining2d::AutoSide, GenError> {
    let side = read(piece)?;
    // A piece of one ring is that ring's own disc: already read.
    if matches!(side, machining2d::AutoSide::Undecided(_)) || piece.loops().len() < 2 {
        return Ok(side);
    }
    for ring in piece.loops() {
        let hole = ring.area() < 0.0;
        match read(&Region::new(vec![ring.clone()])?)? {
            own @ machining2d::AutoSide::Undecided(_) => return Ok(own),
            own if (own == side) == hole => return Ok(machining2d::AutoSide::Undecided(MIXED_SIDES.into())),
            _ => {}
        }
    }
    Ok(side)
}

/// The rings' connected pieces: each outer ring with its own holes, less
/// any island that stands inside one of those holes (that island is a
/// piece of its own). A bore in an outline stays one piece with it, so
/// the outline and its bore keep the one region side they share.
fn pieces(rings: &Region) -> Result<Vec<Region>, GenError> {
    let outers: Vec<&Loop> = rings.loops().iter().filter(|l| l.area() > 0.0).collect();
    let mut out = Vec::with_capacity(outers.len());
    for o in &outers {
        let disc = Region::new(vec![(*o).clone()])?;
        let mut piece = disc.intersect(rings)?;
        for inner in &outers {
            if inner.area() < o.area() && inner.points().first().is_some_and(|&p| disc.contains(p)) {
                piece = piece.difference(&Region::new(vec![(*inner).clone()])?)?;
            }
        }
        if !piece.is_empty() {
            out.push(piece);
        }
    }
    Ok(out)
}

/// The label of the Side row on the operation page: the field that an
/// undecided reading asks the user to set (#6442).
const SIDE_FIELD: &str = "Side";

/// #6382: the side 2D Chamfer offsets its picked rings toward, from the
/// authored Side and the walk's level reading - the same law the Contour
/// takes. A bore's rings bound air (Inside), so a tip offset steps toward
/// the hole's axis and the programmed width stays on the wall; an outside
/// edge reads Outside. An undecided reading on rings is refused by name.
pub(super) fn chamfer_rings_inside(side: Side, auto: machining2d::AutoSide, has_rings: bool) -> Result<bool, GenError> {
    match (side, auto) {
        (Side::Auto, machining2d::AutoSide::Inside) => Ok(true),
        // #6442: a mixed pick is split into operations, not corrected at
        // Side (one Side cannot serve both), so only a single-ring reading
        // names the field.
        (Side::Auto, machining2d::AutoSide::Undecided(why)) if has_rings && why == MIXED_SIDES => Err(GenError::Invalid(why)),
        (Side::Auto, machining2d::AutoSide::Undecided(why)) if has_rings => Err(GenError::invalid_field(why, SIDE_FIELD)),
        (Side::Auto, _) => Ok(false),
        (s, _) => Ok(s == Side::Inside),
    }
}

/// #6382's scoped salt: a 2D Chamfer with Side Auto on a picked selection
/// now resolves its rings' side by the level law, so a cache saved before
/// (Outside on a bore) reads Stale once. Whole-model and sketch sources
/// keep their stamp. Returns whether `params` is a 2D Chamfer at all, so
/// the stamp writes the #4411 salt after it.
pub(super) fn chamfer_stamp_salt(src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) -> bool {
    if matches!(params, OpParams::Chamfer2D { side: Side::Auto, .. }) && matches!(src, SrcRef::Selection(_)) {
        std::hash::Hasher::write(h, CHAMFER_AUTO_RINGS_SALT);
    }
    matches!(params, OpParams::Chamfer2D { .. })
}

/// Written into the stamp where [`chamfer_stamp_salt`] applies.
const CHAMFER_AUTO_RINGS_SALT: &[u8] = b"chamfer-auto-level-side-6382";

#[cfg(test)]
mod stamp_tests {
    use super::*;
    use crate::operation::{OpType, seed_params};
    use std::hash::Hasher;

    fn chamfer(side: Side) -> OpParams {
        let mut p = seed_params(OpType::Chamfer2D.ordinal());
        if let OpParams::Chamfer2D { side: s, .. } = &mut p {
            *s = side;
        }
        p
    }

    /// Whether the #6382 salt moves the digest, and whether the #4411
    /// salt follows.
    fn salted(src: &SrcRef, p: &OpParams) -> (bool, bool) {
        let (mut a, b) = (std::hash::DefaultHasher::new(), std::hash::DefaultHasher::new());
        let chamfer = chamfer_stamp_salt(src, p, &mut a);
        (a.finish() != b.finish(), chamfer)
    }

    /// A saved Chamfer Auto on picked rings reads Stale once; a
    /// whole-model source (the edge-work catalog example), an explicit
    /// side and another kind keep their stamp.
    #[test]
    fn only_a_picked_chamfer_auto_moves_its_stamp() {
        let picked = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Chain(7) }]);
        let whole = SrcRef::Entity("part".into());
        assert_eq!(salted(&picked, &chamfer(Side::Auto)), (true, true), "picked Auto");
        assert_eq!(salted(&whole, &chamfer(Side::Auto)), (false, true), "whole-model Auto");
        assert_eq!(salted(&SrcRef::Stock, &chamfer(Side::Auto)), (false, true), "stock Auto");
        assert_eq!(salted(&picked, &chamfer(Side::Outside)), (false, true), "picked Outside");
        assert_eq!(salted(&picked, &chamfer(Side::Inside)), (false, true), "picked Inside");
        assert_eq!(salted(&picked, &seed_params(OpType::Contour.ordinal())), (false, false), "a Contour");
    }

    /// The real stamp calls the salt (a source check, as for #5821).
    #[test]
    fn the_stamp_writes_the_chamfer_auto_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("contour_auto_pick::chamfer_stamp_salt(src, params, &mut h)"), "stamp_full must call the scoped salt");
    }
}

#[cfg(test)]
mod field_tests {
    use super::*;
    use crate::machining2d::AutoSide;

    /// #6442: the undecided reading of Auto on rings names the Side row;
    /// each other arm of the law stays without a refusal.
    #[test]
    fn an_undecided_side_on_rings_names_the_side_field() {
        let e = chamfer_rings_inside(Side::Auto, AutoSide::Undecided("levels disagree".into()), true).expect_err("refused");
        assert_eq!(e.field(), Some("Side"));
        assert_eq!(e.to_string(), "invalid machining parameters: levels disagree");
        assert_eq!(chamfer_rings_inside(Side::Auto, AutoSide::Undecided("x".into()), false).ok(), Some(false), "no rings: no refusal");
        assert_eq!(chamfer_rings_inside(Side::Auto, AutoSide::Inside, true).ok(), Some(true));
        assert_eq!(chamfer_rings_inside(Side::Inside, AutoSide::Undecided("x".into()), true).ok(), Some(true), "a set side is never refused");
        let mixed = chamfer_rings_inside(Side::Auto, AutoSide::Undecided(MIXED_SIDES.into()), true).expect_err("a mixed pick is refused");
        assert_eq!(mixed.field(), None, "a mixed pick is split, not corrected at Side");
        assert!(mixed.to_string().contains("pick them in separate operations"), "{mixed}");
    }
}
