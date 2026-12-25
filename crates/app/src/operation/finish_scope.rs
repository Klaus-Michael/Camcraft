//! Target XY surface scope for 3D Finish hidden-rest verification (#7262) and
//! live verification of Finish3D pattern copies in setup coordinates.
//!
//! Provenance: our own surface-reach algebra over `boundary`, `finish_clip`,
//! `finish_picks`, and `verify::avoid`; no vendor material consulted.

use flecs_ecs::prelude::World;

use super::area::apply_area_full;
use super::job::{collect_job, region_for_job};
use super::material::{GOUGE_TOL, Z_TOL};
use super::*;
use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region};
use crate::schema::Operation;
use crate::verify::{AvoidSpec, Cutter, Mode, VerifyContext};

/// Minimum non-empty target surface area (mm^2).
const SCOPE_AREA_EPS: f64 = 1e-4;

/// Resolves the target finish surface up to the tool-edge boundary from:
/// - `clip_area` + `forbidden` (area controls: `clip_area.offset(r) \ forbidden`,
///   so Inside containment keeps the reachable surface up to the boundary rather
///   than shrinking it by 2r),
/// - `picked` (picked face footprints), and
/// - `avoid_spec` (protected surface + user clearance only, never tool radius).
///
/// Returns `None` only when no area control, pick, or active avoid keep-out
/// scopes the operation (the whole-part scan stands unchanged). Returns
/// `Some(Region::empty())` when controls leave no target surface so `hidden_rest`
/// fails closed with a blocking unjudged verdict if cuts survive.
pub(super) fn compute_target_scope(
    region: &Region,
    clip_area: Option<&Region>,
    forbidden: &[(&'static str, Region)],
    picked: Option<&Region>,
    avoid_spec: Option<&AvoidSpec>,
    tool_radius: f64,
    (bottom_z, clearance_z): (f64, f64),
) -> Result<Option<Region>, GenError> {
    let area_surface = match clip_area {
        Some(ca) => {
            let mut s = ca.offset(tool_radius)?;
            for (_, f) in forbidden {
                s = s.difference(f)?;
            }
            Some(s)
        }
        None => None,
    };
    let mut scope = match (area_surface, picked) {
        (Some(a), Some(p)) => Some(a.intersect(p)?),
        (Some(a), None) => Some(a),
        (None, Some(p)) => Some(p.clone()),
        (None, None) => None,
    };
    if let Some(spec) = avoid_spec.filter(|s| !s.is_empty()) {
        let keepout = spec
            .surface_keepout_region(bottom_z, clearance_z)
            .map_err(|e| GenError::Invalid(format!("3D Finish cannot protect 'Do not touch' {}: {e}", spec.names_list())))?;
        if !keepout.is_empty() {
            let base = match scope {
                Some(s) => s,
                None => region.clone(),
            };
            scope = Some(base.difference(&keepout)?);
        }
    }
    if let Some(ref s) = scope
        && (s.is_empty() || !s.area().is_finite() || s.area().abs() < SCOPE_AREA_EPS)
    {
        return Ok(Some(Region::empty()));
    }
    Ok(scope)
}

/// Translates every vertex of `reg` by `(dx, dy)` in XY.
pub(super) fn translate_region(reg: &Region, dx: f64, dy: f64) -> Result<Region, String> {
    if !(dx.is_finite() && dy.is_finite()) {
        return Err("non-finite pattern copy offset".into());
    }
    if reg.is_empty() {
        return Ok(Region::empty());
    }
    let mut loops = Vec::with_capacity(reg.loops().len());
    for lp in reg.loops() {
        let pts: Vec<Point2> = lp.points().iter().map(|p| Point2::new(p.x + dx, p.y + dy)).collect();
        loops.push(Loop::new(pts).map_err(|e| e.to_string())?);
    }
    Region::new(loops).map_err(|e| e.to_string())
}

/// Live post-gate verification for an enabled Finish3D pattern copy in setup
/// coordinates: shifts the operation's target surface scope by `shift` and runs
/// the finish-envelope law against the setup's part and stock solids. Blocks
/// the post if the copy's target cannot be checked or raises any blocking
/// envelope/gouge warning.
pub(crate) fn copy_finish_problems(
    world: &World,
    op_name: &str,
    op: &Operation,
    shifted_path: &Toolpath,
    shift: [f64; 3],
    at: &str,
) -> Vec<String> {
    let OpParams::Finish3D { stepdown, .. } = &op.params else {
        return Vec::new();
    };
    if !shift.iter().all(|v| v.is_finite()) || shift[2].abs() > 1e-9 {
        return vec![format!("{at}: cannot verify 3D Finish pattern copy with non-planar offset {shift:?}")];
    }
    let mut job = match collect_job(world, op, op_name) {
        Ok(j) => j,
        Err(e) => return vec![format!("{at}: cannot verify 3D Finish pattern copy: {e}")],
    };
    if job.frame.is_some() {
        return vec![format!("{at}: cannot verify 3D Finish pattern copy on a tilted plane")];
    }
    let bottom_z = match job.hs.bottom {
        Some(z) if z.is_finite() => z,
        _ => return vec![format!("{at}: cannot verify 3D Finish pattern copy without a finite Bottom Z")],
    };
    let geom = job.tool.geom();
    let holder = crate::tool_body::stack(&geom, job.body.as_ref()).with_neck(job.neck.clone());
    let cutter = Cutter::of(&job.tool).with_body(&geom, &holder);
    let clearance_z = job.hs.clearance;
    let r = job.tool.diameter * 0.5;
    let scope_1 = match resolve_copy1_scope(&mut job, cutter, r, bottom_z, clearance_z) {
        Ok(s) => s,
        Err(e) => return vec![format!("{at}: cannot verify 3D Finish pattern copy target: {e}")],
    };
    let copy_scope = match scope_1 {
        Some(ref s) => match translate_region(s, shift[0], shift[1]) {
            Ok(ts) => Some(ts),
            Err(why) => return vec![format!("{at}: cannot shift 3D Finish pattern copy target: {why}")],
        },
        None => None,
    };
    let judged_stock = super::material_source::judged_stock(
        job.stock_facets.as_deref(),
        &job.src,
        &job.params,
        &job.material,
    );
    let empty_region = Region::empty();
    let stock_top_z = job.material.top.max(job.stock_aabb.map(|(_, b)| b.z).unwrap_or(f64::NEG_INFINITY));
    let ctx = VerifyContext {
        region: &empty_region,
        stock: None,
        model: Some(&job.material.facets[..]),
        stock_model: judged_stock.filter(|_| job.stock_fidelity_known),
        finish_scope: copy_scope.as_ref(),
        tool: &geom,
        cutter: Some(cutter),
        mode: Mode::Envelope,
        stock_top_z,
        clearance_z: job.hs.clearance,
        // #8072: the copy answers to the operation's own allowance.
        stock_to_leave: super::stock_to_leave_of(&op.params),
        ball_leave: super::rotary_law::ball_leave_of(&op.params),
        gouge_tol: GOUGE_TOL,
        z_tol: Z_TOL,
        finish_tol: super::fidelity_law::finish_tol_of(&job.params),
        fixtures: &[],
        spindle: None,
        model_excess: job.material.excess,
        file_tolerance: job.material.file_tolerance,
        rims: &[],
        cone_holes: &[],
        rim_top_z: None,
        lathe_axis: None,
        corner_reliefs: &[],
        plunge_stepdown: None,
        level_stepdown: *stepdown,
        thin_stock: None,
        cap_solids: &[],
        // #5447: no ramp limit stated, so the ramp law stays silent.
        max_ramp_deg: None,
        open_centerline: false,
    };
    crate::verify::verify_finish_envelope(shifted_path, &ctx)
        .into_iter()
        .filter(|w| w.blocks_post())
        .map(|w| format!("{at}: {w}"))
        .collect()
}

fn resolve_copy1_scope(
    job: &mut super::job::GenJob,
    cutter: Cutter,
    r: f64,
    bottom_z: f64,
    clearance_z: f64,
) -> Result<Option<Region>, GenError> {
    let area = job.area.take().transpose()?;
    let avoid_spec = match job.avoid.take().transpose()? {
        Some((items, clearance)) => Some(super::avoid::spec_of(items, clearance, &job.params, cutter)),
        None => None,
    };
    let mut forbidden = Vec::new();
    let mut has_area = false;
    if let Some(ctx) = area {
        let base = region_for_job(
            &mut job.picked_region,
            &mut job.section_z,
            &job.src,
            &job.params,
            &job.material,
            None,
        )?;
        let applied = apply_area_full(base, Some(&ctx))?;
        forbidden = applied.forbidden;
        job.picked_region = Some(Ok(applied.region));
        has_area = !applied.include_only; // #8063: as the generator's clip
    }
    let region = region_for_job(
        &mut job.picked_region,
        &mut job.section_z,
        &job.src,
        &job.params,
        &job.material,
        None,
    )?;
    let clip_area = if has_area {
        Some(super::finish_clip::centre_area(&region, &forbidden, r)?)
    } else {
        None
    };
    let picked = super::finish_picks::limit(job.finish_picks.take(), &job.material.facets, "3D Finish", false)?;
    compute_target_scope(
        &region,
        clip_area.as_ref(),
        &forbidden,
        picked.footprint.as_ref(),
        avoid_spec.as_ref(),
        r,
        (bottom_z, clearance_z),
    )
}
