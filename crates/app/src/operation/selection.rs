//! What a feature selection resolves to: closed loops, open runs and
//! run-out strips, with Auto's side verdict for a Contour. Provenance:
//! our own selection law; no vendor material consulted.

use super::*;

/// Largest tilt from horizontal, in degrees, a Face operation accepts for
/// a selected planar face: past it the facing footprint would lie about
/// the area being cleared.
pub(super) const FACE_TILT_MAX_DEG: f64 = 60.0;
/// Shoelace area below which a projected loop is a traced line rather
/// than a boundary. 1e-9 mm² is far under weld-lattice noise and far
/// above an actual face.
pub(super) const DEGENERATE_AREA: f64 = 1e-9;
/// The material-side rule's threshold (M1.5.1 issue C): when the area
/// inside a chain-only Face region holds less than this fraction of the
/// material the region disagrees with - inside vs outside - the outside
/// is taken instead. 0.5 means "strictly less material inside than
/// outside": a bore rim rings air (inside ≈ 0) and machines the annulus;
/// a box-top ring holds all its material inside (ratio ≈ 1) and stays.
pub(super) const OUTSIDE_BIAS: f64 = 0.5;

/// What a selection resolves to: the boundary loops and centerline runs
/// it spells, plus Auto's verdict for a Contour (the level law, #1933;
/// Outside for every other kind and for a side the user named). Named
/// so the job struct (`super::job`) stores the same shape it reads -
/// one truth for the tuple, not a second spelling to drift.
pub(super) type SelectionGeometry = (Vec<Loop>, Vec<Vec<Point2>>, machining2d::AutoSide);

/// The region loops and centerline runs a feature selection resolves to,
/// as the world stands now: each picked face gives its closed boundary
/// loops, each closed chain its ring, projected to XY, coincident rims
/// counted once. An open chain is no boundary at all: for a Contour it
/// comes back in the second half - the one kind that machines a run -
/// and for a Face it runs out to the stock edge, the run acting as the
/// limit (M1.5.1 issue C). Refusals are the Prime Directive's kind - a
/// tilted face for a facing pass, an open chain for a Pocket or a Trace,
/// an open sheet, a run-out whose side cannot be told, each named in the
/// message, each with the fix stated. Never a silent drop: an unconsumed
/// run either bounds something or the message says why it cannot.
///
/// Picked open runs are stitched before this routing (M1.5.1 issue C):
/// several runs that meet end to end spell one ring, and a ring is a
/// ring however it is spelled - see `stitch_open_runs`. A facing region
/// spelled only by chains is then clipped to the material that actually
/// stands there - and taken on the far side when the picked rings bound
/// air, which is what "machine out to the stock, the run is the limit"
/// means on a bore rim (the material-side rule, [`OUTSIDE_BIAS`]). A
/// contour with `Side::Auto` asks the same rings a narrower question -
/// which side of them holds the material at their own level - in
/// the third slot of [`selection_geometry_impl`]'s tuple; this wrapper
/// hands out only the halves the region-shaped kinds want.
pub(super) fn selection_geometry(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    params: &OpParams,
) -> Result<(Vec<Loop>, Vec<Vec<Point2>>), GenError> {
    let (loops, chains, _) = selection_geometry_impl(world, setup, items, params, None)?;
    Ok((loops, chains))
}

/// [`side_sane`]'s question, answered for one concrete source.
pub(crate) fn side_sane(world: &World, params: &OpParams, src: &SrcRef) -> Option<String> {
    super::contour_sketch_open::side_refusal(world, src, params)
}

/// The side [`Side::Auto`] resolves to for this operation's contour,
/// asked of the very walk generation runs ([`selection_geometry_impl`]) -
/// the same law [`machining2d::PocketStrategy::resolve`] is for the
/// pocket's Auto, so a panel note and a generated path can never
/// disagree. `None` when there is no verdict to quote yet: picks that
/// resolve to open runs only (the side is inert there), or geometry that
/// refuses. A whole-section source always answers Outside - its `+` law
/// is already parity-correct over holes, and Inside there is a named
/// refusal, never an Auto verdict.
pub fn contour_auto_side(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Option<bool> {
    if !super::contour_sketch::is_sketch_contour(world, src, params)
        && !super::chamfer_sketch::is_sketch_chamfer(world, src, params)
        && !super::plasma_sketch::is_sketch_plasma(world, src, params)
        && matches!(src, SrcRef::Stock | SrcRef::Entity(_))
    {
        return Some(false);
    }
    // The display's ask, one walk per input (#2249): generation
    // reads the side from its own walk in `job`, never from here.
    super::selection_memo::answer(world, setup, src, params).inside
}

// #6509 review: the 3D drive-chain reader lives in its own file (the
// 400-line law).
#[path = "selection_chains.rs"]
mod chains;
pub(super) use chains::drive_chains;
// #2494: the per-pick routing lives in its own file (the 400-line law).
#[path = "selection_picks.rs"]
mod picks;

/// [`selection_geometry`] with a human-readable account of what the
/// selection resolved to (`notes`) accumulated on the side, so the
/// account can never disagree with the geometry - they are one walk.
/// The third return value is Auto's verdict for a Contour (the section
/// at the picked rings' own level, #1933); it is Outside for every other
/// kind and for a contour whose side the user already named.
pub(super) fn selection_geometry_impl(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    params: &OpParams,
    notes: Option<&mut Vec<String>>,
) -> Result<SelectionGeometry, GenError> {
    let (loops, mut chains, auto) = selection_geometry_in(world, setup, items, params, notes, None)?;
    if matches!(
        params,
        OpParams::Contour { .. }
            | OpParams::PlasmaProfile(_)
            | OpParams::WaterjetProfile(_) | OpParams::LaserProfile(_)
            | OpParams::WireContour(_)
            | OpParams::Chamfer2D { .. }
    )
        && !chains.is_empty()
    {
        chains = boundary_chains::join_open_runs(chains).map_err(boundary_chain_error)?;
    }
    Ok((loops, chains, auto))
}

/// A world point in the plane the walk projects to: world XY, or the
/// 3+2 index's tilted plane (M11.5 owed) - the frame's `to_local` is
/// the one door `run_job` reads the material through, so a boundary
/// pick lands exactly where the tilted region's own outline lands.
pub(super) fn plane_xy(w: Point3, frame: Option<&crate::cl::TiltedFrame>) -> Point2 {
    match frame {
        None => Point2::new(w.x, w.y),
        Some(f) => {
            let l = f.to_local(w);
            Point2::new(l.x, l.y)
        }
    }
}

/// [`selection_geometry_impl`] with the projection plane named: `None`
/// is world XY (every operation's own walk - a picked SOURCE under a
/// tilt is refused upstream); `Some` projects the picks into the
/// tilted frame, the boundary picks of a 3+2-indexed op.
pub(super) fn selection_geometry_in(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    params: &OpParams,
    mut notes: Option<&mut Vec<String>>,
    frame: Option<&crate::cl::TiltedFrame>,
) -> Result<SelectionGeometry, GenError> {
    let facing = matches!(params, OpParams::Face { .. });
    // The pocket law is the roughing twins' law too (M2.4 A): all
    // three hollow a closed region, so none may end mid-edge.
    let pocket = matches!(
        params,
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. }
    );
    // The plasma profile and 2D Chamfer take open runs as the contour
    // does (#670, #2988).
    let contour = matches!(
        params,
        OpParams::Contour { .. }
            | OpParams::PlasmaProfile(_)
            | OpParams::WaterjetProfile(_) | OpParams::LaserProfile(_)
            // #4587: the center punch reads its picked circles as rings.
            | OpParams::CenterPunch(_)
            | OpParams::WireContour(_)
            | OpParams::Chamfer2D { .. }
    );
    let contour_side = match params {
        OpParams::Contour { side, .. } => *side,
        _ => Side::Auto,
    };
    // The two silhouettes a run-out consults, computed once and shared
    // with the assembly below: the source's own footprint (the Face arm
    // of `region_for` and the verification project, so preview and path
    // agree) and the stock around it (what a run runs out to, where
    // stock exists).
    let opframe = OpFrame::new(setup.map(str::to_owned), None);
    let mut material_sil = None;
    let mut envelope = None;
    let mut chain_only = false;
    if facing {
        chain_only = items.iter().all(|g| !matches!(g.feature, FeatureSel::Face(_)));
        // A picked face supplies its own closed boundary. The material and
        // stock silhouettes are only needed to extend an open chain or to
        // decide which side of a chain-only selection is metal. Projecting
        // both entire solids here made a face click on a rotated part spend
        // its time in 16 full-mesh sections before it could even check the
        // face's orientation.
        if chain_only || items.iter().any(|g| matches!(g.feature, FeatureSel::Chain(_))) {
            let material = material_of(world, setup, &SrcRef::Selection(items.to_vec()))?;
            let sil = silhouette(&material.facets);
            let stock_name = crate::setup::stock_entity_name(world, setup);
            envelope = model::find_by_name(world, &stock_name)
                .and_then(|e| opframe.furniture_facets(world, &e))
                .and_then(|f| slice::project(&f, FOOTPRINT_SAMPLES).ok())
                .filter(|r| !r.is_empty())
                .or_else(|| sil.clone());
            material_sil = sil;
        }
    }
    let mut loops: Vec<Loop> = Vec::new();
    let mut chains: Vec<Vec<Point2>> = Vec::new();
    let mut strips: Vec<Loop> = Vec::new();
    let mut rims: Vec<Vec<(i64, i64)>> = Vec::new();
    // Per entity first, then across entities (M13.11); the cross walk's
    // refusals - a three-way junction, runs on different planes - are
    // the Prime Directive's kind and come back by name.
    // #6594 S3a: the exact edges' points, where every pick has them.
    let exact = super::exact_loop::of_items(world, setup, items, params);
    let (rings, stitched) = stitch_open_runs(world, setup, items, frame, &exact)?;
    let mut stitched_runs = 0usize;
    let mut stitched_rings = 0usize;
    for (label, pts, runs) in rings {
        if runs > 1 {
            stitched_runs += runs;
            stitched_rings += 1;
        }
        push_loop(&label, pts, &mut loops, &mut rims)?;
    }
    if let Some(n) = &mut notes
        && stitched_runs > 0
    {
        n.push(format!(
            "{stitched_runs} open run{} stitched into {stitched_rings} ring{}",
            if stitched_runs == 1 { "" } else { "s" },
            if stitched_rings == 1 { "" } else { "s" },
        ));
    }
    // #1735: two open edges of a pocket-family pick are a band's walls.
    let band = open_band::of_selection(world, setup, items, params, frame, &stitched, &mut loops, notes.as_deref_mut())?;
    picks::route_picks(
        world,
        setup,
        items,
        params,
        &picks::Route {
            facing,
            pocket,
            band,
            contour,
            stitched: &stitched,
            envelope: envelope.as_ref(),
            material_sil: material_sil.as_ref(),
            opframe: &opframe,
            exact: &exact,
            frame,
        },
        &mut picks::Sink { loops: &mut loops, rims: &mut rims, chains: &mut chains, strips: &mut strips },
    )?;
    if facing && (chain_only || !strips.is_empty()) {
        // The material-side rule, assembled once at the end so the
        // stitching, the run-outs and the clip all report through the
        // same walk: rings (or nothing), then the run-out strips, then
        // one test against the metal - if what the selection bounds
        // holds less material than what it does not, the answer is the
        // complement inside the material. A bore rim rings air, and a
        // convex rim's outward side is all air; a Face region that
        // named the void as its own answer would machine nothing,
        // which is gouging by another route.
        let mut region = if loops.is_empty() {
            Region::empty()
        } else {
            Region::new(loops.clone())?
        };
        let extended = strips.len();
        for s in strips {
            region = region.union(&Region::new(vec![s])?)?;
        }
        let mut flipped = false;
        if chain_only && let Some(mat) = &material_sil {
            let keep = region.intersect(mat)?.area().abs();
            let whole = mat.area().abs();
            if keep < OUTSIDE_BIAS * (whole - keep) {
                region = mat.difference(&region)?;
                flipped = true;
            } else {
                region = region.intersect(mat)?;
            }
        }
        if let Some(n) = &mut notes {
            if extended > 0 {
                n.push(format!(
                    "{extended} open run{} extended to the stock boundary",
                    if extended == 1 { "" } else { "s" },
                ));
            }
            if flipped {
                n.push("machining outside the run - the selection bounds air".into());
            }
        }
        loops = region.loops().to_vec();
    }
    let mut auto = machining2d::AutoSide::Outside;
    if matches!(params, OpParams::Contour { side: Side::Auto, .. } | OpParams::Chamfer2D { side: Side::Auto, .. }) && !loops.is_empty() {
        // #1933: Auto asks which side of the rings holds the material AT
        // THE RINGS' OWN LEVEL - a blind bore's floor fills the XY
        // silhouette, never the section at the mouth. The loop count and
        // winding are untouched either way (M1.5.4 issue 2).
        auto = super::contour_auto_pick::auto_side_of_picks(
            world,
            setup,
            items,
            &loops,
            &stitched,
            frame,
            matches!(params, OpParams::Chamfer2D { .. } | OpParams::Contour { .. }),
        )?;
        if let (machining2d::AutoSide::Inside, Some(n), OpParams::Contour { .. }) = (&auto, &mut notes, params) {
            n.push("machining inside the ring - the selection bounds air".into());
        }
    }
    if contour && contour_side != Side::Auto && loops.is_empty() && !chains.is_empty() {
        // An explicit Side on a pure open-run selection changes nothing -
        // the cutter stays on the run's air side, read from the part
        // (#1777) - so say that plainly instead of letting the combo
        // imply an effect.
        // #1928: a run off the stock (any pick on the stock entity) obeys
        // Side instead, so the note does not claim the part rule there.
        let stock_name = crate::setup::stock_entity_name(world, setup);
        let on_stock = items.iter().any(|g| g.entity == stock_name);
        if let Some(n) = &mut notes
            && !on_stock
        {
            n.push("Side does not apply to open runs - the tool stays on the run's air side, read from the part".into());
        }
    }
    Ok((loops, chains, auto))
}

/// The region half of `selection_geometry` in the shape `region_of` and
/// every non-contour generator wants: bounds, or a named refusal - never
/// a silently empty area. A Contour of pure open runs is the case that
/// skips this and reads `selection_geometry` directly.
///
/// The pocket family picked on a part takes the one region law of
/// [`pocket_region_on_part`] (M11.4 A): the area the picks enclose, the
/// part's own material at the ladder's planes as the islands - so a
/// face, its edge loop and its wall resolve to the same region. Every
/// kind's answer then crosses the area-controls seam (`apply_area_controls`,
/// M11.5) at its caller.
pub(super) fn selection_region(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    params: &OpParams,
    area: &AreaControls,
) -> Result<Region, GenError> {
    let (loops, _) = selection_geometry(world, setup, items, params)?;
    if loops.is_empty() {
        return Err(GenError::Empty(
            "nothing in the selection bounds an area".into(),
        ));
    }
    // Containment On / Outside lets the tool past the selection's edge:
    // the enclosed area goes to the boundary law whole, which grows the
    // outline first and takes the part's material out after (user hand
    // test 2026-11-06: a picked underside the part fills is the band
    // around the part, not a refusal).
    let past_edge = matches!(area.containment, Some(Containment::On | Containment::Outside));
    let region = match pocket_ladder(world, setup, items, params)? {
        Some((part, planes)) if !past_edge => super::pocket_memo::pocket_region_memo(loops, &part, &planes, crate::units::of(world))?,
        _ => Region::new(loops)?,
    };
    // The area controls run after this, at the seam's call sites (the
    // job collector, the preview) - they need the tool and the stock.
    Ok(region)
}
