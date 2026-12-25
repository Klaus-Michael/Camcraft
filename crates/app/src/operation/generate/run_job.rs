//! Generation job orchestration and the 3D Pocket reach preflight.
//! Provenance: standard axial tool-stack clearance; issue #1844. Where the
//! depth rule cannot prove a plain tool's reach, its path is judged
//! against the part instead (the 3D Finish holder tilt's stations).

use super::*;

/// Run a fully-collected job: every world read happened in
/// [`collect_job`], on the caller's thread, and nothing here names a
/// `World`. Batch jobs run on worker threads, where a `&World` cannot
/// exist. The reach preflight refuses unsupported depths before any
/// generator builds a path.
pub fn run_job(mut job: GenJob) -> Result<(Toolpath, Vec<Warning>), GenError> {
    // #3035: a job cancelled before it starts, or during its rest
    // simulation, builds no path (`camcraft_motion::cancel`).
    // #4444: the two cancel points below are the job's own two progress
    // steps; they give no percentage alone. A generator with levels or
    // lines adds its own count, and only that makes a percentage.
    camcraft_motion::progress::expect_job(2);
    camcraft_motion::cancel::check()?;
    // #3035: the rest grid's stock simulation, on this (the job's) thread.
    job.settle_prior();
    camcraft_motion::cancel::check()?;
    // The spindle law's set-aside note (issue #71 review) rides the
    // path whichever arm cut it: a note, never a warning - the post
    // is not held for features the op honestly leaves standing.
    let note = job.spindle_note.take();
    let carried = job.carried_overhang.take();
    let floor = job.floor_note.take();
    // #3100: a user's own post taken at its declared order says so.
    let declared = job.post_order.custom.then(|| crate::operation::first_traverse_posed::DECLARED_NOTE.to_owned());
    let tool_r = job.tool.diameter * 0.5;
    let kind = job.params.kind();
    // #261 part 2: a refusal's spot is in the frame the generators ran
    // in (a 3+2 tilt's local one); the UI draws in world, so it is
    // carried out through the same frame the path would have been.
    let frame = job.frame;
    // #835: a refusal naming the holder of a tool with a body says it
    // judged the cylinder enclosing that body - #842: only where it did,
    // a body whose band stack does not fit the record.
    let judged_tool = job.tool.clone();
    let body = job.body.clone().filter(|p| crate::operation::body_judged::falls_back(&judged_tool, p));
    let outside_clearing = job
        .area
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .and_then(AreaCtx::outside_clearing_stock);
    let stock_band = StockBandRefusal::of(&job);
    let _span = tracing::info_span!("generate", op = %job.op_name).entered();
    let started = crate::clock::Instant::now();
    tracing::debug!(kind = %kind, "generation started");
    // #4055 / #7754: the one planner dispatch - the old planners unless
    // the job's effective engine is v2 and the kind is a phase-1 kind.
    // It also runs the 3D Pocket reach check (#5628).
    let (mut path, warns) = v2::dispatch(job)
        .map_err(|e| match stock_band { Some(band) => band.name(e), None => e })
        .map_err(|e| name_outside_entry_refusal(e, outside_clearing))
        .map_err(|e| crate::operation::body_judged::name_enclosure(e, &judged_tool, body.as_ref()))
        .map_err(|e| e.map_location(|p| frame.map_or(p, |f| f.to_world(p))))
        // #261 part 3: a refusal's ghost rides the same frame map as a path.
        .map_err(|e| match &frame {
            Some(f) => e.map_ghost(|t| f.world_path(t, machining2d::ARC_FIT_TOL)),
            None => e,
        })
        .inspect_err(|e| {
            tracing::warn!(kind = %kind, ms = crate::logging::elapsed_ms(started), "generation refused: {e}");
        })?;
    tracing::info!(
        kind = %kind,
        moves = path.moves.len(),
        warnings = warns.len(),
        ms = crate::logging::elapsed_ms(started),
        "generated"
    );
    let carried = carried.map(|o| o.note(&path, tool_r));
    for n in note.into_iter().chain(carried).chain(floor).chain(declared) {
        if !path.notes.contains(&n) {
            path.notes.push(n);
        }
    }
    Ok((path, warns))
}

/// #3791: document context for a refused stock-source clearing job.
/// Keep the generator's verdict and error location; only name its area.
struct StockBandRefusal {
    region: Region,
    area: Option<AreaCtx>,
    /// The stock's facets, in the frame of `region`: its outline tells a
    /// band around the parts from a closed pocket in a part.
    stock: Vec<Triangle>,
    diameter: f64,
    leave: f64,
    unit: crate::units::Unit,
}

impl StockBandRefusal {
    fn of(job: &GenJob) -> Option<Self> {
        if !matches!(job.src, SrcRef::Stock) || job.keep_parts.is_empty() {
            return None;
        }
        let leave = match &job.params {
            OpParams::Pocket { stock_to_leave, .. }
            | OpParams::Adaptive2D { stock_to_leave, .. }
            | OpParams::Offset2D { stock_to_leave, .. } => *stock_to_leave,
            _ => return None,
        };
        Some(Self {
            region: job.picked_region.as_ref()?.as_ref().ok()?.clone(),
            area: job.area.as_ref().and_then(|a| a.as_ref().ok()).cloned(),
            stock: job.frame.as_ref().map_or_else(|| job.material.facets.clone(), |f| f.local_facets(&job.material.facets)),
            diameter: job.tool.diameter,
            leave,
            unit: job.unit,
        })
    }

    fn name(self, e: GenError) -> GenError {
        e.map_msg(|m| {
            if m != "pocket is narrower than the tool" {
                return m;
            }
            // A closed pocket in a part keeps the generator's own words.
            if !surrounds_kept_material(&self.region, &self.stock) {
                return m;
            }
            let Ok(region) = apply_area_controls(self.region, self.area.as_ref()) else {
                return m;
            };
            // The existing band check must agree: avoid/rest refusals may
            // describe an area smaller than the document's stock band.
            if !region.offset(-(self.diameter * 0.5 + self.leave)).is_ok_and(|r| r.is_empty()) {
                return m;
            }
            let Ok(pieces) = machining2d::unreached_pieces(&region, self.diameter * 0.5 + self.leave) else {
                return m;
            };
            if pieces.is_empty() {
                return m;
            }
            let len = |v| format!("{} {}", crate::units::len(v, self.unit, 3), self.unit.suffix());
            let width = rectangular_band_width(&region)
                .map(|w| format!(" (minimum side width {})", len(w)))
                .unwrap_or_default();
            format!(
                "the stock band around the part{width} is narrower than the tool ({} diameter, {} stock to leave per wall): no cutter position fits. Use a smaller tool or a wider stock margin, or cut the outside with a 2D Contour.",
                len(self.diameter), len(self.leave),
            )
        })
    }
}

/// True when a piece of `region` (the stock outline less the standing
/// parts, before the area controls) is a band of stock around kept
/// material: its outer loop is a loop of the stock outline, and material
/// stands inside that loop. A closed pocket fails the first test, since
/// part walls bound it. A strip beside a flush part fails the second.
fn surrounds_kept_material(region: &Region, stock: &[Triangle]) -> bool {
    /// Below this (mm^2) a difference is tessellation noise (`area.rs`).
    const NOISE: f64 = 1e-4;
    let Ok(outline) = slice::project(stock, FOOTPRINT_SAMPLES) else {
        return false;
    };
    let fill = |l: &crate::geo2d::Loop| Region::from_slices(vec![l.clone()]).ok();
    let outline: Vec<Region> = outline.loops().iter().filter(|l| l.is_ccw()).filter_map(fill).collect();
    let small = |a: &Region, b: &Region| a.difference(b).is_ok_and(|d| d.area().abs() < NOISE);
    region.loops().iter().filter(|l| l.is_ccw()).filter_map(fill).any(|outer| {
        outline.iter().any(|o| small(&outer, o) && small(o, &outer))
            && outer.difference(region).is_ok_and(|kept| kept.area().abs() >= NOISE)
    })
}

/// Only quote a side margin for a rectangular stock/part ring. Bounds
/// alone cannot measure curved, concave or multiple-island bands.
fn rectangular_band_width(region: &Region) -> Option<f64> {
    if region.loops().len() != 2 {
        return None;
    }
    let bounds = |ccw| {
        let ring = region.loops().iter().find(|l| l.is_ccw() == ccw)?;
        let (lo, hi) = Region::new(vec![ring.clone()]).ok()?.bounds()?;
        let area = (hi.x - lo.x) * (hi.y - lo.y);
        ((ring.area().abs() - area).abs() < 1e-6).then_some((lo, hi))
    };
    let (lo, hi) = bounds(true)?;
    let (inner_lo, inner_hi) = bounds(false)?;
    let width = (inner_lo.x - lo.x).min(inner_lo.y - lo.y)
        .min(hi.x - inner_hi.x).min(hi.y - inner_hi.y);
    (width.is_finite() && width > 0.0).then_some(width)
}

/// How far inside the cutter's radius a shank no wider than it is
/// judged by the path judge, mm: it rides the plan's own cut.
const REACH_INSET: f64 = 0.02;

/// A 3D Pocket the depth rule could not prove, judged along its path once
/// the path exists: the shank and holder of a plain tool record against
/// the part, so lateral clearance is credited (a deep floor beside tall
/// material the holder never reaches). The stock stays verify's.
pub(super) struct ReachJudge {
    facets: Vec<Triangle>,
    r: f64,
    shank: crate::multiaxis::Shank,
    tool: String,
    depth: f64,
    above: f64,
    top: f64,
}

impl ReachJudge {
    pub(super) fn judge(self, mut path: Toolpath) -> Result<Toolpath, GenError> {
        let touch = crate::multiaxis::upright_touch(&path, &self.facets, self.r, &self.shank, REACH_INSET)
            .map_err(|why| GenError::Invalid(format!("3D Pocket: tool '{}': {why}", self.tool)))?;
        if let Some((mv, band)) = touch {
            return Err(GenError::Invalid(format!(
                "3D Pocket: the {band} of tool '{}' touches the part at move {mv}. Bottom of Part Z is {:.3} mm below the material top, and the tool's first wider band starts {:.3} mm above the tip. Raise Bottom of Part Z above {:.3} mm or use a longer-reaching tool.",
                self.tool, self.depth, self.above, self.top - self.above,
            ))
            .with_ghost_moves(path.moves.get(..mv).unwrap_or_default()));
        }
        path.notes.push(format!(
            "the reach check judged the shank and holder clear of the part along the path: {:.3} mm below the material top, the first wider band {:.3} mm above the tip (verify judges them against the stock)",
            self.depth, self.above,
        ));
        Ok(path)
    }
}

/// The ladder proves only cutter-radius clearance. Until it can widen
/// each level for the assembly, require every wider band to stay above
/// the material at Bottom Z. When raw analytic stock stands above the
/// part, credit previously removed stock only when the sure prior grid
/// (#6224, including proved full-box facing slabs) proves every point
/// of the stock footprint is lower; partial, gapped, or unknown removal
/// keeps the raw stock height.
///
/// This depth rule credits no lateral clearance. Where it still fails
/// and no stock stands above the part, a plain tool record (no body, no
/// neck) is judged along its path against the part ([`ReachJudge`],
/// #5628). That judge reads the part only, so stock above the part that
/// is not proved away keeps the refusal, for each tool.
pub(super) fn pocket_reach(job: &GenJob) -> Result<Option<ReachJudge>, GenError> {
    if !matches!(job.params, OpParams::Pocket3D { .. }) || job.frame.is_some() {
        // Tilted whole-model pockets already refuse in open_footprint;
        // their existing diagnostic keeps precedence.
        return Ok(None);
    }
    let bottom = req_z(job.hs.bottom, "Bottom of Part Z")?;
    let part_top = job.material.top;
    let raw_stock = job.stock_aabb.map_or(part_top, |(_, hi)| hi.z);
    let raw_top = part_top.max(raw_stock);
    let geom = job.tool.geom();
    let stack = crate::tool_body::stack(&geom, job.body.as_ref()).with_neck(job.neck.clone());
    // Read exactly the bands used by verification, including its
    // enclosing-cylinder fallback for a body that does not fit.
    let cutter = verify::Cutter::of(&job.tool).with_body(&geom, &stack);
    // The first wider band that does not stay above `top` at Bottom Z.
    let short = |top: f64| {
        [("shank", cutter.shank_bands()), ("holder", cutter.holder_bands())]
            .into_iter()
            .flat_map(|(name, bands)| bands.into_iter().map(move |band| (name, band)))
            .find(|&(_, (above, radius, len))| len > 0.0 && radius > cutter.radius && top - bottom >= above)
            .map(|(name, (above, ..))| (name, above))
    };
    if short(raw_top).is_none() {
        return Ok(None);
    }
    let proved_top = || {
        let stock_xy = job.stock_aabb.map(|(lo, hi)| (lo.x, hi.x, lo.y, hi.y));
        let sure_dex = job.verify_prior.as_ref().and_then(|plan| plan.simulate_sure().ok())?;
        crate::stock_sim::sure_top(&sure_dex, stock_xy)
    };
    let credited = if job.analytic_stock && raw_stock > part_top { proved_top() } else { None };
    let top = credited.map_or(raw_top, |sure| part_top.max(sure.min(raw_stock)));
    let Some((name, above)) = short(top) else {
        return Ok(None);
    };
    let depth = top - bottom;
    if top <= part_top && job.body.is_none() && job.neck.is_empty() {
        return Ok(Some(ReachJudge {
            facets: job.material.facets.clone(),
            r: job.tool.diameter * 0.5,
            shank: shank_of(&job.tool),
            tool: job.tool_name.clone(),
            depth,
            above,
            top,
        }));
    }
    let tail = if top < raw_top {
        "This conservative reach check does not credit lateral clearance."
    } else {
        "This conservative reach check does not credit lateral clearance or unproved/partial prior stock removal."
    };
    Err(GenError::Invalid(format!(
        "3D Pocket cannot prove {name} clearance for tool '{}': Bottom of Part Z is {depth:.3} mm below the material top, but its wider {name} starts {above:.3} mm above the tip. Raise Bottom of Part Z above {:.3} mm or use a longer-reaching tool. {tail}",
        job.tool_name, top - above,
    )))
}

/// Annotate a narrow-area or missing-entry refusal when a clearing kind
/// ran with `Containment::Outside`, naming the `Extension` control and
/// setup stock (#2232).
fn name_outside_entry_refusal(e: GenError, outside_stock: Option<bool>) -> GenError {
    let Some(has_stock) = outside_stock else {
        return e;
    };
    e.map_msg(|m| {
        if m.contains("no room for an entry")
            || m.contains("narrower than the tool")
            || m.contains("too narrow")
        {
            if has_stock {
                format!(
                    "{m} - the setup stock leaves no room past the selection; enlarge the stock or set an Extension (Boundary)"
                )
            } else {
                format!(
                    "{m} - this setup has no stock, so Outside containment leaves a band one tool wide; set an Extension (Boundary) or add setup stock"
                )
            }
        } else {
            m
        }
    })
}
