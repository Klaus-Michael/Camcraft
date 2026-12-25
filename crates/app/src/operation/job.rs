//! The world-free half of a generation (M5.3 B): [`collect_job`] reads
//! everything [`super::generate`] ever reads from the world and packs it
//! into a [`GenJob`] of plain owned data; [`super::run_job`] turns the
//! job into the path without ever naming a `World`. The type system is
//! the law here: `&World` is not `Send`, so a job that compiles into a
//! `Send` struct cannot smuggle a live read into a worker thread, and
//! the collect phase is where every read provably happened.
//!
//! Determinism, the whole point of the seam: a constructor's world is
//! frozen (constructors only read - the command writes nothing until
//! `apply`), so running the jobs of a batch in any order - or in
//! parallel - produces exactly the parts the serial loop produced.
//! `rayon`'s `into_par_iter().collect()` preserves input order, so even
//! the `parts`/`skipped` lists come out in tree order, byte-for-byte
//! the old sequential result.

use std::sync::Arc;

use super::*;

#[path = "setup_probe_aim.rs"]
mod setup_probe_aim;

/// Everything one generation reads from the world, and nothing else.
/// The world-touching precomputes ride as stored `Result`s, taken at
/// their generation-time call sites, so a batch surfaces exactly the
/// error the serial path surfaces, in the same precedence.
pub struct GenJob {
    /// The operation's own name, for the generation log (#163) - "" for
    /// a preview with no entity.
    pub(super) op_name: String,
    pub(super) tool: crate::tools::Tool,
    /// The tool's modelled body (#368): its envelope, for the fixture
    /// laws' band stack. `tool` already carries the cylinder enclosing
    /// it, for every law that reads one; None is no body.
    pub(super) body: Option<camcraft_tools::holder_profile::HolderProfile>,
    /// #852: the tool's drawn neck (`tool_cutter::neck_of`); empty = none.
    pub(super) neck: Vec<camcraft_tools::holder_profile::HolderBand>,
    /// The tool's lathe body (#369): its clearance bands, judged against
    /// the revolved stock on every move of a turning op; None is none.
    pub(super) lathe_body: Option<std::sync::Arc<camcraft_tools::lathe_holder::LatheClearance>>,
    /// The op's tool NAME as the component stored it - the error
    /// strings of the tilted kinds quote it verbatim.
    pub(super) tool_name: String,
    pub(super) params: OpParams,
    pub(super) src: SrcRef,
    pub(super) material: Material,
    pub(super) frame: Option<crate::cl::TiltedFrame>,
    /// Resolved heights, UNshifted - the frame's `oz` fold is pure
    /// arithmetic and belongs to `run_job`. A tilted op's reference
    /// heights are read along its tool axis (`fold_height`, #2389).
    pub(super) hs: ResolvedHeights,
    /// #2774: the rotary kinds' radial heights, resolved against the same
    /// world (all `None` for every other kind and every Z-plane rotary op).
    pub(super) radial: super::radial_heights::ResolvedRadial,
    pub(super) stock_facets: Option<Vec<Triangle>>,
    pub(super) stock_aabb: Option<(Point3, Point3)>,
    /// Declared stock mesh error; None cannot prove an axial drop is in air.
    pub(super) stock_cover_allowance: Option<f64>,
    /// A contour in a setup entered with carried stock (#5438): the facets
    /// its dive cover hulls in place of `stock_facets` - the judged stock
    /// and the uncut incoming block, in the frame of `stock_facets`.
    pub(super) stock_cover_carried: Option<Vec<Triangle>>,
    // Sampled mesh stock can miss narrow features; only analytic stock credits this advisory.
    pub(super) analytic_stock: bool,
    /// #1091 review: the stock's mesh fidelity is known (`model_fidelity::stock_fidelity_known`).
    pub(super) stock_fidelity_known: bool,
    pub(super) section_z: Option<Result<f64, GenError>>,
    pub(super) picked_region: Option<Result<Region, GenError>>,
    pub(super) contour_sel:
        Option<Result<super::selection::SelectionGeometry, GenError>>,
    /// #5621: the picked edge's own Z under each open 2D Chamfer run of `contour_sel`.
    pub(super) chamfer_edge_z: Vec<Option<f64>>,
    /// #1864: resolved DXF sketch chains for `2D Contour` (takes precedence over
    /// `contour_sel` / `picked_region` when `src` selects sketch entities).
    pub(super) sketch_contour:
        Option<Result<super::contour_sketch::SketchContourPlan, GenError>>,
    /// #1870: resolved DXF sketch chains for `PlasmaProfile`.
    pub(super) sketch_plasma:
        Option<Result<super::plasma_sketch::SketchPlasmaPlan, GenError>>,
    pub(super) sketch_mark: Option<crate::machining2d::TraceStrokes>,
    pub(super) drive_chains: Option<Result<Vec<Vec<Point3>>, GenError>>,
    /// #1504: a picked Slot's room, read here; the Slot arm confines to it.
    pub(super) slot_bound: Option<Result<crate::machining2d::SlotBound, GenError>>,
    /// #2848: a rotary op's picked faces, read here; the rotary arms keep to them or refuse by name.
    pub(super) rotary_picks: Option<Result<super::rotary_picks::Picked, GenError>>,
    /// #4734: a 3D Finish's picked faces, read here; its arm keeps the cut to them or says why not.
    pub(super) finish_picks: Option<Result<super::finish_picks::Picked, GenError>>,
    /// The rest grid, once [`GenJob::settle_prior`] has cut `prior_staged`.
    pub(super) prior: Option<Result<Arc<crate::rest::PriorState>, GenError>>,
    /// #3035: the rest grid's world reads, done at collect; its stock
    /// simulation runs in the job, off the collecting thread.
    pub(super) prior_staged: Option<Result<crate::rest::StagedPrior, GenError>>,
    /// The program ahead of this op in its setup, uncut (issue #96
    /// review): verify's vertical-dive convictions are re-read against
    /// the stock it leaves standing. `None` is nothing ahead cut, a
    /// tilted or turned op (whose verify runs in another frame or the
    /// meridian), or an unreadable stock - all the raw-stock reading.
    pub(super) verify_prior: Option<crate::rest::PriorPlan>,
    /// #6555 (S2): why the program ahead is not staged, when one cuts.
    pub(super) stock_doubt: Option<crate::stock_sim::Unproven>,
    /// The Drill ops ahead, for the turned family's rapid law (#103)
    /// and the pilot and tap bore check (#7454).
    pub(super) drills_ahead: Vec<crate::rest::DrillAhead>,
    /// The turning ops ahead, for the same law (#159).
    pub(super) turned_ahead: Vec<crate::rest::TurnedAhead>,
    /// The tap and its tap-drill partner on one axis (#6125): `tap_pair::pair_of`.
    pub(super) tap_pair: Option<super::tap_pair::TapPair>,
    pub(super) thread_walls: crate::thread_callout_ops::ThreadWalls, // #6374: the bores of the callouts
    pub(super) is_mill: bool,
    /// The document's machine kind (M13.5): the lathe routes the Drill
    /// kind down the spindle axis, and the rotary kinds read their
    /// letter off the machine's rotary inventory.
    pub(super) machine_kind: crate::machine::Kind,
    /// The mounted machine's rotary inventory, `(model, axes)` - None
    /// when no machine is mounted, which checks nothing (the
    /// unstated-limit law).
    pub(super) machine_rotaries: Option<(String, Vec<crate::machine::AxisLimits>)>,
    pub(super) spindle: Option<(f64, f64)>,
    pub(super) fixtures: Vec<crate::fixture::FixtureBox>,
    /// `fixtures`' names, index for index (#339 slice 5 refusals).
    pub(super) fixture_names: Vec<String>,
    /// Tagged fixtures no box could be read for (#1037), by name.
    pub(super) unread_steel: Vec<String>,
    /// The highest world Z the tip reaches (WCS origin + stated Z top).
    pub(super) z_ceiling: Option<f64>,
    /// The mounted machine's Z stroke, mm (#2987): the tool-change height
    /// over the table top for the 3+2 first-traverse law.
    pub(super) z_stroke: Option<f64>,
    /// `fixtures` split by whether the steel turns with the part
    /// (M13.8 (2)): `.0` rides the rotary, `.1` stands still (the
    /// declared-fixed models, then the machine table) - the post gate's
    /// own split (`fixture::workholding_for`), read here so generation
    /// and the gate speak one verdict.
    pub(super) workholding: (Vec<crate::fixture::FixtureBox>, Vec<crate::fixture::FixtureBox>),
    /// The tagged models' meshes beside their boxes (#339): the mesh
    /// law acquits what a box flagged and the real steel does not meet.
    pub(super) fixture_meshes: Vec<crate::fixture::MeshedFixture>,
    /// The rotary axis line a rotary kind turns its part about, in the world frame (None stands
    /// the machine-frame judgement down: fixed steel keeps the path-frame verdict), and whether
    /// the setup's machine posts that turn the short way (#8085, `fixture::a_turn_short_of`).
    pub(super) rotary_axis: (Option<crate::verify::RotaryAxis>, bool),
    /// Whether `material` is a finished PART (a named model, or picks
    /// made only on models) rather than the setup's stock: the depth-
    /// aware verify judges the 2D kinds against its solid only then -
    /// cutting into stock is the job, cutting into the part never is.
    pub(super) part_solid: bool,
    /// #1603: a whole-model pocket-family job read as "clear the stock
    /// around the part" (#12, `area::whole_model_pocket`). False with no
    /// stock set up, where the model stays the volume to remove.
    pub(super) around_part: bool,
    /// #1603: the setup's parts a pocket-family op on the stock must
    /// keep (`keep_law::parts_in_stock`); empty for every other job.
    pub(super) keep_parts: Vec<Triangle>,
    /// #6853: the facet range of each part in `keep_parts`, in order.
    pub(super) keep_bodies: Vec<std::ops::Range<usize>>,
    /// #1621: the setup's other parts a part-source op must keep with
    /// the plain solid law (`keep_law::neighbour_parts`); empty for a
    /// stock source and a one-part document.
    pub(super) neighbour_parts: Vec<Triangle>,
    /// The area controls resolved against the world (M11.5); `None` for
    /// the identity - an untouched operation carries nothing new.
    pub(super) area: Option<Result<AreaCtx, GenError>>,
    /// Protected "Do not touch" items resolved into job coordinates (#2055), plus requested clearance (mm).
    pub(super) avoid: Option<Result<(Vec<verify::AvoidItem>, f64), GenError>>,
    /// The work offset's world origin (`posting::wcs_context`), the
    /// spindle a lathe or mill-turn post programs about: world Z
    /// through it. The cross drill measures its standoffs from this
    /// line (issue #67), not from the world origin.
    pub(super) wcs_origin: [f64; 3],
    /// The spindle law's non-blocking note (issue #71 review): the
    /// share of the turned surface the axis fit set aside, which the
    /// op does not turn. Carried onto the path's notes by `run_job`.
    pub(super) spindle_note: Option<String>,
    /// #3452: why this setup cannot say which end of the part is free
    /// (it holds the part end for end, or the part is modelled lying
    /// down) - the Part arm refuses with it where the side rule decides.
    pub(super) part_off_side: Option<String>,
    /// #3100: what the setup's post declares about its first traverse
    /// (`first_traverse_posed::post_order`), read with the world here.
    pub(super) post_order: super::first_traverse_posed::PostOrder,
    /// #7971 audit: why the posed first-traverse law refuses this op's
    /// setup where it reads the turning chain
    /// (`first_traverse_posed::chain_read_refusal`, read with the world
    /// here), or None.
    pub(super) posed_turn_refusal: Option<String>,
    /// #319: carried material outside the declared stock, said by name on
    /// the path once it exists (`carried_stock::Overhang::note`) - the post
    /// gate refuses when a feed move reaches it.
    pub(super) carried_overhang: Option<super::carried_stock::Overhang>,
    /// #8825: the stock bottom of a Face could not be read
    /// (`face_job::entered_bounds`), said on the path.
    pub(super) floor_note: Option<String>,
    /// #532: the machine condition a wire EDM kind cuts with (its wire
    /// and gap); `None` for every kind that mounts a library tool.
    pub(super) wire: Option<(super::wire_op::WireCondition, Option<super::wire_op::WireCondition>)>,
    pub(super) wire_sketch: Option<super::wire_sketch::SelectedWireChain>,
    /// #537: a 4-axis wire cut's two picked profiles.
    pub(super) wire_ruled: Option<Result<super::wire_ruled::RuledPicks, GenError>>,

    /// #541: a sinker burn's spark gap, read from its setup's machine
    /// condition (`sinker_op::condition_gap`); `None` for every other kind.
    pub(super) sinker_gap: Option<Result<f64, String>>,
    /// #4587: does the setup's machine state a marking head? `None`
    /// when no machine is mounted.
    pub(super) has_marking_head: Option<bool>,
    /// #543: a rough or finish burn's condition undersize (and the rough
    /// a finish follows), `sinker_pass::read_pass`; `None` otherwise.
    pub(super) sinker_pass: Option<Result<super::sinker_pass::PassRead, String>>,
    /// #546: that condition's stated axial wear rate, when it states one.
    pub(super) sinker_wear: Option<f64>,
    /// #740: the document's display unit, read off the world here where
    /// it can be. The drill-reach refusals run on worker threads with
    /// no World to read, so they spell their depths through this lens.
    pub(super) unit: crate::units::Unit,
    /// #760: active Z-rotated WCS on an upright milling operation (`None` when square).
    pub(super) wcs_yaw: Option<super::wcs_yaw::WcsYaw>,
    /// #7754: the planner choice (#7382), read at this generate (no
    /// restart). `run_job` dispatches on it and reads no switch itself.
    pub(super) planner: super::planner_choice::JobPlanner,
}

/// The tripwire phrase for a stored precompute whose arm never collected
/// it - a call-structure drift, which is a bug, and it names itself
/// rather than cutting a silent shadow (Prime Directive).
pub(super) fn unreached(what: &str) -> GenError {
    GenError::Invalid(format!("internal: the job's {what} was never collected"))
}

/// Read the world once, as `generate` would, and pack the answers.
/// Errors keep their generation-time precedence: everything that can
/// refuse before a single region is built (tool, material, heights,
/// the tilt refusals) refuses HERE, exactly as the old head refused;
/// everything an arm used to refuse at lives on as a stored `Result`
/// for `run_job` to take at that exact statement.
pub fn collect_job(world: &World, op: &Operation, op_name: &str) -> Result<GenJob, GenError> {
    // Raw operations can reach generation without the Create/Edit doors:
    // refuse picked Chamfer combinations before a machining frame is built,
    // and (#4855) a loaded swarf tolerance past its bound, by name.
    let chamfer = matches!(op.params, OpParams::Chamfer2D { .. }).then(|| op.params.pick_refusal()).flatten().or_else(|| crate::commands::turn_places::generation_refusal(world, op_name));
    if let Some(why) = chamfer.or_else(|| op.params.swarf_tolerance_refusal()) {
        return Err(GenError::Invalid(why));
    }
    // #532 / #2011: resolve the mounted library tool (Wire tool for Wire Contour)
    // and, for Wire Contour, the machine condition pair validated against it.
    let (tool, body, lathe_body, neck) = super::tool_gate::job_tool(world, op)?;
    let wire = super::wire_op::job_wire(world, op)?;
    // Loaded Left/Right rows cannot fall back to ordinary solid contouring.
    super::contour_chain_rows::generation_check(world, &op.src, &op.params)?;
    let setup = op.setup.as_deref();
    // #326: an op this slice has not verified in an aligned setup is
    // refused by name here, at the one door every generation passes -
    // never cut in the unaligned frame.
    if let Some(why) = crate::setup_align::generation_problem(world, op) {
        return Err(GenError::Invalid(why));
    }
    // #1510: a milling WCS whose Z is tilted off the machine's would
    // cut the part as it lies, not as the WCS shows - refused by name.
    if let Some(why) = crate::setup_wcs_tilt::generation_problem(world, op) {
        return Err(GenError::Invalid(why));
    }
    // #1862: an operation on a DXF profile, or a 3D kind in a setup
    // whose model is virtual, is refused by name - never cut for want
    // of a solid to check against.
    if let Some(why) = crate::sketch_model::generation_problem(world, op) {
        return Err(GenError::Invalid(why));
    }
    // #763: the one machining-frame seam. Built before the first read;
    // the tilt's own refusal keeps its place below (`checked_frame`,
    // after the heights resolve) exactly where the old head raised it -
    // the job's error-order law.
    let opframe = OpFrame::of(op);
    let mut material = opframe.material_of(world, &op.src)?;
    // #3452: whether this setup can say which end of the part is free.
    // The Part arm refuses with it where the side rule would decide.
    let part_off_side = matches!(op.params, OpParams::Part { .. })
        .then(|| crate::setup_align::part_off_problem(&material.facets, crate::setup_align::alignment(world, setup)))
        .flatten();
    let part_solid = part_solid_of(world, setup, &op.src, &material);
    // Setup stock, when it is not the source itself: the swarf column
    // around a smaller model (the head read at `generate` - same call).
    let super::carried_stock::StockContext {
        mut stock_facets,
        mut stock_aabb,
        mut stock_cover_allowance,
        mut analytic_stock,
    } = super::carried_stock::resolve_stock_context(world, setup, &op.src);

    // The height seam, refused by name before anything else (as the old
    // head refused it, `resolve_params` being the first fallible read
    // after the material).
    // #2389: a tilted op reads each reference height along its tool
    // axis (the fold's coordinate); an untilted or upright op reads the
    // setup resolve verbatim. A tilt that states no direction reads the
    // setup resolve here and is refused by `checked_frame` just below.
    let fold_frame = opframe.checked_frame().ok().flatten();
    let mut hs = resolve_params_folded(world, setup, Some(&op.src), &op.params, fold_frame.as_ref())
        .map_err(GenError::Invalid)?;
    super::waterline_reach::check(&tool, &op.params)?; // #8136, #8407, #8540: no post or ridge between the passes
    super::indexable_gate::check(&op.tool, &tool, &op.params, &hs)?; // #6120: lead angle, APMX, plunge, ramp angle
    // #2774: the rotary kinds' radial heights, resolved against the same
    // world so the generator reads numbers, never a source.
    let radial = super::radial_heights::resolve_radial(world, setup, Some(&op.src), &op.params)
        .map_err(GenError::Invalid)?;

    // The 3+2 wrap (M5.1 B), read through the seam: the same refusal,
    // the same words, at the same statement - one construction site.
    let frame = opframe.checked_frame()?;
    // #4303: name this unsupported finish form before the general
    // tilted-selection refusal, for every generation entry point.
    if matches!(&op.params, OpParams::Contour { finish: Some(_), tilt: Some(_), .. }) {
        return Err(GenError::Invalid(
            "the finish sequence cuts picked closed rings, picked open runs or a whole-model source, not a 3+2 tilt; turn the finish sequence off".into(),
        ));
    }
    // The one refusal the wrap owes (M5.1 B): a picked selection is
    // read as world geometry by the selection walk - projecting a pick
    // onto a tilted plane is not implemented, and a shadow of the pick
    // is not what was picked. Refused by name, never silently cut as
    // a projection.
    if frame.is_some() && matches!(op.src, SrcRef::Selection(_)) {
        return Err(GenError::Invalid(
            "a tilted plane cannot yet index a picked selection - pick a whole model instead"
                .into(),
        ));
    }

    // The arm-scoped world reads, precomputed under the same guards
    // that decide which arm runs them; each result surfaces at its
    // arm's own statement in `run_job`.
    let section_z = section_z_of(world, setup, Some(&op.src), &op.params, frame.as_ref());
    let sketch_slot = super::slot_sketch::is_sketch_slot(world, &op.src, &op.params);
    let sketch_mark = super::sketch_mark::resolve(world, &op.src, &op.params).transpose()?;
    if sketch_mark.is_some() {
        if stock_facets.as_ref().is_none_or(Vec::is_empty) {
            return Err(GenError::Invalid("the sketch mark needs stock geometry for depth verification".into()));
        }
        if op.area.has_boundary_edits() {
            return Err(GenError::Invalid("area boundaries cannot clip sketch mark strokes - pick the chains or layers to mark".into()));
        }
    }
    let sketch_chamfer = super::chamfer_sketch::is_sketch_chamfer(world, &op.src, &op.params);
    let sketch_plasma_flag = super::plasma_sketch::is_sketch_plasma(world, &op.src, &op.params);
    let picked_region = if sketch_mark.is_some()
        || sketch_chamfer
        || sketch_plasma_flag
        || super::contour_sketch::is_sketch_contour(world, &op.src, &op.params)
    {
        None
    } else if super::area_sketch::is_sketch_area(world, &op.src, &op.params) {
        Some(super::area_sketch::resolve_region(world, &op.src, &op.params))
    } else if sketch_slot {
        // #1868: sketch picks bound the slot (`slot_bound`); the region
        // is the authored stadium, as for a typed slot on the stock.
        matches!(op.params, OpParams::TrochoidalSlot { .. }).then(|| region_core(&material, &op.params, frame.as_ref(), Ok(0.0)))
    } else {
        match (&op.params, &op.src) {
            // Contour's Selection pair is resolved as raw geometry below
            // (its arm never asks for a region first); every other kind
            // whose picks author the region takes selection_region's
            // answer.
            (params, SrcRef::Selection(items))
                if selection_drives_region(params)
                    && !matches!(
                        params,
                        OpParams::Contour { .. }
                            | OpParams::PlasmaProfile(_)
                            | OpParams::WaterjetProfile(_) | OpParams::LaserProfile(_)
                            | OpParams::CenterPunch(_)
                            | OpParams::WireContour(_)
                            | OpParams::Chamfer2D { .. }
                    ) =>
            {
                Some(selection_region(world, setup, items, params, &op.area))
            }
            // A whole PART under the pocket family clears the stock around
            // it, never the part's own section (issue #12).
            // #1554: the STOCK as the source clears the stock around the
            // setup's parts the same way, never the parts' own sections.
            (params, src @ SrcRef::Stock) => super::area::stock_pocket(world, setup, src, params, frame.as_ref()),
            (params, src) => whole_model_pocket(world, setup, src, params, frame.as_ref()),
        }
    };
    // #1603: the keep law speaks exactly where that reading does.
    let around_part = super::keep_law::is_keep_kind(&op.params) && matches!(op.src, SrcRef::Entity(_)) && picked_region.is_some();
    let wire_sketch = super::wire_sketch::selected(&op.src, &op.params)
        .then(|| super::wire_sketch::resolve(world, op, op_name, &hs))
        .transpose().map_err(GenError::Invalid)?;
    let wire_ruled = super::wire_ruled::picks_of(world, op);
    let sketch_contour = if sketch_chamfer {
        Some(super::chamfer_sketch::resolve_plan(world, &op.src, &op.params))
    } else {
        super::contour_sketch::is_sketch_contour(world, &op.src, &op.params)
            .then(|| super::contour_sketch::resolve_plan(world, &op.src, &op.params))
    };
    let sketch_plasma = sketch_plasma_flag
        .then(|| super::plasma_sketch::resolve_plan(world, &op.src, &op.params));
    let contour_sel = match (&op.params, &op.src) {
        // The plasma cut and 2D Chamfer read their picks the contour's
        // way (#670, #2988): closed rings AND open runs, each cut as
        // picked.
        (
            OpParams::Contour { .. }
                | OpParams::PlasmaProfile(_)
                | OpParams::WaterjetProfile(_) | OpParams::LaserProfile(_)
                | OpParams::CenterPunch(_)
                | OpParams::WireContour(_)
                | OpParams::Chamfer2D { .. },
            SrcRef::Selection(items),
        )
            if wire_ruled.is_none()
                && sketch_contour.is_none()
                && sketch_plasma.is_none()
                && wire_sketch.is_none() =>
        {
            Some(selection_geometry_impl(world, setup, items, &op.params, None))
        }
        // #4081: a Laser Profile on a whole DXF profile cuts all its chains.
        (OpParams::LaserProfile(_), src @ SrcRef::Entity(_)) => super::laser_sketch::whole_profile(world, src),
        _ => None,
    };
    let chamfer_edge_z = match (&op.params, &op.src, &contour_sel) {
        (OpParams::Chamfer2D { .. }, SrcRef::Selection(items), Some(Ok((_, runs, _)))) => super::chamfer_edge_z::of_runs(world, setup, items, runs),
        _ => Vec::new(),
    };
    let slot_bound = match (&op.params, &op.src) {
        (OpParams::Slot { .. }, SrcRef::Selection(items)) if !items.is_empty() => Some(super::slot_pick::slot_bound_of(world, setup, items)),
        (OpParams::TrochoidalSlot { .. }, SrcRef::Selection(items)) if !items.is_empty() => Some(super::slot_pick::slot_bound_of(world, setup, items)),
        _ => None,
    };
    let drive_chains = match &op.params {
        OpParams::MultiAxisContour { .. } => Some(drive_chains_of(world, op)),
        // #2826: the flow band's guide chains ride the same slot -
        // the WCS yaw turns them with the facets they lie on.
        OpParams::RotaryFlow { .. } => Some(drive_chains_of(world, op)),
        // #6462 / #6509: the guided passes' guides, and an edge-follow Trace's 3D chains, ride the same slot.
        OpParams::RotaryGuided { .. } | OpParams::Trace { edge: Some(_), .. } => Some(drive_chains_of(world, op)),
        // #1888: the deburr's picked chains ride the same slot - the
        // WCS yaw turns them with the facets they lie on.
        OpParams::Deburr { exclude_edges, .. } | OpParams::MultiAxisDeburr { exclude_edges, .. } => Some(super::deburr_picks::chains_of(world, op, exclude_edges)),
        _ => None,
    };
    // #318: an op in a setup whose incoming stock must be carried across
    // a boundary the carry refuses has no known stock to judge against -
    // refused by name, never read as the setup's own fresh block (#319:
    // every op, the posed ones included - their verdicts read it too).
    if let Some(why) = crate::rest::carry_refusal(world, op_name, setup) {
        return Err(GenError::Invalid(format!("{op_name}: {why}")));
    }
    // #319: where the carried body stands outside the declared stock,
    // every stock-reading law judges the box enclosing both.
    let carried = super::carried_stock::judged(world, op_name, setup, tool.diameter * 0.5)?;
    // #5438: on EVERY carried path the contour's dive cover holds the
    // uncut incoming block and keeps the larger mesh error of the declared
    // and the incoming stock - also where the declared box holds the
    // incoming mesh and nothing is substituted. An unknown bound gives no
    // allowance, and the dive is refused.
    let mut stock_cover_carried = None;
    if let Some(incoming) = &carried.incoming {
        let judged = carried.stock.as_ref().map(|(facets, _)| facets.as_slice());
        let (facets, allowance) = super::contour_stock::carried_cover(world, setup, incoming, judged, stock_cover_allowance);
        stock_cover_allowance = allowance;
        stock_cover_carried = facets.filter(|_| matches!(op.params, OpParams::Contour { .. }));
    }
    if let Some((facets, aabb)) = carried.stock {
        if matches!(op.src, SrcRef::Stock) {
            material.facets = facets.clone();
            material.top = aabb.1.z;
        }
        stock_facets = Some(facets);
        stock_aabb = Some(aabb);
        analytic_stock = true;
    }
    // #8825: a Face under the stock bottom is refused, against the stock this op meets.
    // Declared stock past the carried block is present, so the body left by the earlier setups does not judge there.
    let (entered, floor_note) = if carried.distrust_prior { (None, None) } else { super::face_job::entered_bounds(world, &op.params, op_name, setup, tool.diameter * 0.5) };
    let facets = if matches!(op.src, SrcRef::Stock) { &material.facets[..] } else { stock_facets.as_deref().unwrap_or(&[]) };
    let face_stock = super::face_job::FaceStock { facets, aabb: stock_aabb, entered };
    super::face_job::floor_refusal(world, &op.params, &hs, &face_stock, frame.as_ref())?;
    let carried_overhang = carried.overhang;
    let prior_staged = match &op.params {
        OpParams::Pocket3D { .. } | OpParams::MultiAxisRough { .. } => {
            // The mask the rest laws stand on: its world reads NOW, on
            // the caller's thread; its simulation in the job (#3035).
            Some(
                crate::rest::stage_prior(world, op_name, setup, tool.diameter * 0.5)
                    // #319: declared material past the carried grid is
                    // present - no mask, the declared stock is cut.
                    .map(|p| if carried.distrust_prior { p.without_grid() } else { p }),
            )
        }
        // #2033: a 2D Pocket whose rest area is read from the previous
        // operations takes the same grid (#1446: a 2D Adaptive too). The stock must be established:
        // a tilted plane, or an earlier operation without a current
        // toolpath, is refused by name. Declared material past a carried
        // grid is no grid: the whole pocket stands.
        p if super::rest_op::reads_previous_ops(p) => {
            if frame.is_some() {
                return Err(GenError::Invalid(format!("{op_name}: {}", super::rest_op::tilted_refusal(p))));
            }
            if let Some(why) = super::rest_op::previous_ops_refusal(world, op_name, setup, p) {
                return Err(GenError::Invalid(format!("{op_name}: {why}")));
            }
            Some(crate::rest::stage_prior(world, op_name, setup, tool.diameter * 0.5).map(|p| if carried.distrust_prior { p.without_grid() } else { p }))
        }
        _ => None,
    };
    // Verify's prior reading (#96 review), cut on the job thread only
    // when a law asks; the turned family reads it too (#103). #6555 (S2):
    // with the reason the level read names when it cannot be staged.
    let upright = frame.is_none() && !carried.distrust_prior;
    let (verify_prior, stock_doubt) = super::drill_prior::stage(world, op_name, setup, tool.diameter * 0.5, wire.is_some(), (upright, frame.is_none()));
    // The axial pilots ahead (#103): a bore pass's approach runs down
    // the hole the drill made, which the facing-only prior cannot read.
    // A Drill op reads them too (#7454): its pilot and tap check compares
    // those diameters, so the stock cell cannot change the answer.
    let turned = op.params.kind().info().section == super::kinds::Section::Turning;
    // #1449: a pocket (2D or 3D), a 2D Adaptive or a slot entering down pre-drilled holes reads them too.
    let predrilled = matches!(
        op.params,
        OpParams::Pocket { .. } | OpParams::Pocket3D { .. } | OpParams::Adaptive2D { .. } | OpParams::Slot { .. }
    )
        && op.params.links().is_some_and(|l| l.approach.predrilled);
    let bore = matches!(op.params, OpParams::Drill { .. });
    let drills_ahead =
        if turned || predrilled || bore { crate::rest::drills_ahead(world, op_name, setup) } else { Vec::new() };
    let turned_ahead = if turned { crate::rest::turned_ahead(world, op_name, setup) } else { Vec::new() };
    let area = area_ctx(world, op, tool.diameter * 0.5, &material, part_solid);
    // #5185: a picked 2D Pocket passes its open edges.
    let picked_region = super::open_edge::past_open_edges(world, op, tool.diameter * 0.5, picked_region);
    let avoid = if op.area.do_not_touch.is_default() {
        None
    } else if let Some(why) = do_not_touch_unsupported(op.params.kind()) {
        Some(Err(GenError::Invalid(why)))
    } else if let Some(why) = super::avoid::overlap_issue(
        world,
        &op.area.do_not_touch.picks,
        Some(&op.src),
        &op.area,
    ) {
        Some(Err(GenError::Invalid(why)))
    } else {
        Some(
            super::avoid::collect_items(world, setup, &op.area.do_not_touch, frame.as_ref())
                .map(|items| (items, op.area.do_not_touch.clearance)),
        )
    };
    // #388: the op's own setup's machine, active or not.
    // #3406: a part-in-spindle setup's work is a lathe's (the part turns).
    let machine_kind = crate::part_in_spindle::work_kind(world, setup);
    // The lathe spindle law (issue #62): every kind that turns about the
    // fitted axis - the turning family, and the lathe's axial Drill -
    // must have that axis ON the spindle the post programs (world Z
    // through the work offset's origin, the very origin `wcs_context`
    // hands the post), or it is refused here, before a move exists.
    // (The post reads it again, against the origin it is handed then.)
    // The mill-turn's cross drill joins it (issue #67): its standoffs
    // are measured about that same line.
    let (_, wcs_origin) = crate::posting::wcs_context(world, setup);
    let spindle_note = if super::spindle_law::turns(world, setup, &op.params) {
        super::spindle_law::check(&material.facets, wcs_origin, &crate::setup::wcs_name(world, setup))?
    } else {
        None
    };
    let is_mill = machine_kind == crate::machine::Kind::Mill;
    let (fixture_names, fixtures) = crate::fixture::named_boxes_for(world, setup).into_iter().unzip();
    let workholding = crate::fixture::workholding_for(world, setup);
    let unread_steel = crate::fixture::unreadable_for(world, setup);
    let fixture_meshes = crate::fixture::meshes_for(world, setup);
    let rotary_axis = crate::fixture::rotary_axis_of(world, op);
    let mounted = crate::machine::of_setup(world, setup).1;
    let spindle = mounted
        .as_ref()
        .and_then(|m| m.spindle_d.zip(m.spindle_len))
        .map(|(d, l)| (d * 0.5, l));
    let z_ceiling = mounted
        .as_ref()
        .and_then(|m| m.axis(2))
        .and_then(crate::machine::AxisLimits::program_travel)
        .map(|(lo, hi)| wcs_origin[2] + lo.max(hi));
    let z_stroke = mounted
        .as_ref()
        .and_then(|m| m.axis(2))
        .and_then(crate::machine::AxisLimits::program_travel)
        .map(|(lo, hi)| (hi - lo).abs())
        .filter(|s| s.is_finite());
    let sinker_gap = match &op.params {
        OpParams::SinkerBurn(p) => Some(super::sinker_op::burn_gap(world, setup, p)),
        // #545: the side burn's gap, once its allowance holds under it.
        OpParams::SinkerSideBurn(p) => Some(super::sinker_side_op::side_gap(world, setup, p)),
        _ => None,
    };
    let sinker_pass = match &op.params {
        OpParams::SinkerBurn(p) => super::sinker_pass::read_pass(world, op_name, setup, p),
        _ => None,
    };
    let sinker_wear = match &op.params {
        OpParams::SinkerBurn(p) => super::sinker_wear_op::condition_wear(world, setup, p),
        _ => None,
    };
    let machine_rotaries = mounted.map(|m| {
        let rot: Vec<_> = m.axes.iter().filter(|a| a.rotary).cloned().collect();
        (m.model, rot)
    });

    let wcs_yaw = super::wcs_yaw::WcsYaw::from_world(world, setup, machine_kind, &op.params);
    let (keep_parts, keep_bodies) = super::keep_law::parts_in_stock(world, setup, &op.params, part_solid);
    let mut params = super::waterjet_recipe::resolved(world, op, &tool, &hs)?;
    let standing = setup_probe_aim::aim(world, op_name, setup, (carried.incoming.as_ref(), carried.distrust_prior), tool.diameter * 0.5, &mut params, &mut hs.clearance)?;
    // #8770: the box of what stands, as a carried body is judged (#319).
    if let (Some(top), Some((lo, hi))) = (standing, stock_aabb) {
        let hi = Point3::new(hi.x, hi.y, top);
        material.facets = crate::geometry::cube(lo, hi).facets.to_vec();
        material.top = top;
        stock_facets = Some(material.facets.clone());
        stock_aabb = Some((lo, hi));
        analytic_stock = true;
    }
    Ok(GenJob {
        op_name: op_name.to_owned(),
        params: super::exact_loop::fitted(world, op, params),
        planner: super::planner_choice::JobPlanner::of(world, op, op_name, setup, tool.diameter * 0.5),
        tool,
        body,
        neck,
        lathe_body,
        tool_name: op.tool.clone(),
        src: op.src.clone(),
        material,
        frame,
        hs,
        radial,
        stock_facets,
        stock_aabb,
        stock_cover_allowance,
        stock_cover_carried,
        analytic_stock,
        stock_fidelity_known:crate::model_fidelity::stock_fidelity_known(world, setup),
        section_z,
        picked_region,
        contour_sel,
        chamfer_edge_z,
        sketch_contour,
        sketch_plasma,
        sketch_mark,
        drive_chains,
        slot_bound,
        rotary_picks: super::rotary_picks::picks_of(world, op),
        finish_picks: super::finish_picks::picks_of(world, op),
        prior: None,
        prior_staged,
        verify_prior,
        stock_doubt,
        drills_ahead,
        turned_ahead,
        tap_pair: super::tap_pair::pair_of(world, op_name, &op.tool, &op.params, setup),
        thread_walls: crate::thread_callout_ops::ThreadWalls::of(world, &op.src, setup, &op.params),
        is_mill,
        machine_kind,
        machine_rotaries,
        spindle,
        fixtures,
        fixture_names,
        unread_steel,
        z_ceiling,
        z_stroke,
        workholding,
        fixture_meshes,
        rotary_axis: (rotary_axis, crate::fixture::a_turn_short_of(world, setup)),
        part_solid,
        around_part,
        keep_parts,
        keep_bodies,
        neighbour_parts: super::keep_law::neighbour_parts(world, setup, &op.params, &op.src, part_solid),
        area,
        avoid,
        wcs_origin,
        spindle_note,
        part_off_side,
        post_order: super::first_traverse_posed::post_order(world, setup, &op.params),
        posed_turn_refusal: super::first_traverse_posed::chain_read_refusal(world, setup, &op.params),
        carried_overhang,
        floor_note,
        wire, wire_ruled, wire_sketch,
        sinker_gap,
        has_marking_head: crate::machine::of_setup(world, setup).1.map(|m| m.marking_head.is_some()),
        sinker_pass,
        sinker_wear,
        unit: crate::units::of(world),
        wcs_yaw,
    })
}

impl GenJob {
    /// #3035: cut the staged rest grid into `prior`. `run_job` calls it
    /// first, so the stock simulation runs on the job's own thread; an
    /// error stays stored for the arm that reads the grid.
    pub(super) fn settle_prior(&mut self) {
        if let Some(staged) = self.prior_staged.take() {
            self.prior = Some(staged.and_then(crate::rest::StagedPrior::simulate).map(Arc::new));
        }
    }
}

/// The old `region_for_src`'s law told without a world: the picks' answer when
/// the picks drive, otherwise the pure region build with the section
/// height `section_z_of` already resolved. The `take`s mean a stored
/// error surfaces exactly where the live call used to make it.
pub(super) fn region_for_job(
    picked_region: &mut Option<Result<Region, GenError>>,
    section_z: &mut Option<Result<f64, GenError>>,
    src: &SrcRef,
    params: &OpParams,
    material: &Material,
    frame: Option<&crate::cl::TiltedFrame>,
) -> Result<Region, GenError> {
    // A stored answer is THE answer: the picks' region, or the area
    // controls' (M11.5) - `run_job` precomputes the controlled region
    // into this same slot, so every arm takes it unchanged.
    if let Some(r) = picked_region.take() {
        return r;
    }
    if matches!(src, SrcRef::Selection(_)) && selection_drives_region(params) {
        // The Contour arm never comes through here (its picks resolve
        // as geometry, not as a region) - so the guard that decided
        // collection decides the take.
        debug_assert!(!matches!(params, OpParams::Contour { .. }));
        return Err(unreached("picked selection region"));
    }
    region_core(
        material,
        params,
        frame,
        section_z.take().unwrap_or(Ok(0.0)),
    )
}
