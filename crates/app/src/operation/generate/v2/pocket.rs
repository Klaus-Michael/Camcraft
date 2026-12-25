//! 2D Pocket (#7786), 2D Adaptive (#7798) and 2D Offset (#4884) under the V2 path planner: the
//! job's inputs for `machining2d::pocket_v2`, `adaptive_v2` and `offset_v2`, built from
//! the operation's parameters and the job values that `generate` resolved,
//! each option that the V2 planner does not honour refused by name, and the
//! mark that holds the post.
//! Provenance: our own design records `docs/decisions/7786-v2-pocket.md`,
//! `7798-v2-adaptive.md` and `4884-v2-offset.md`.

use crate::cl::Toolpath;
use crate::geo2d::Region;
use crate::links::Links;
use crate::machining2d::{self, AdaptiveMethod, CornerRelief, GenError, PassStart, PocketParams, PocketStrategy, V2_ADAPTIVE, V2_OFFSET, V2_POCKET};
use crate::operation::OpParams;
use crate::operation::material::req_z;
use crate::operation::planner_choice::V2_EXPERIMENTAL;

use super::contour::{Job, common_refusal};

/// The kinds that this arm plans.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Pocket,
    Adaptive(AdaptiveMethod),
    /// 2D Offset (#4884): the rings of the pocket.
    Offset,
}

/// The parameters of one 2D Pocket, 2D Adaptive or 2D Offset operation.
struct Inputs<'a> {
    pub params: PocketParams,
    pub extras: Extras<'a>,
    /// The planner of the operation's kind.
    pub kind: Kind,
}

/// The parameters of the operation, with the values that the job resolved
/// (`d`, `links` and the four `heights`: clearance, retract, top, bottom),
/// and its options outside [`PocketParams`], as an operation alone gives
/// them: the values of the job in [`Extras`] are at "not set". Each field
/// is named here: it is read or refused, never dropped.
fn of_params(params: &OpParams, d: f64, links: Links, heights: (f64, Option<f64>, f64, f64)) -> Result<Inputs<'_>, GenError> {
    let (clearance_z, retract_z, top_z, bottom_z) = heights;
    let stock_top = links.approach.stock_top;
    Ok(match params {
        // #7793: the resolved bottom of the job leaves the floor stock.
        OpParams::Pocket {
            floor_stock: _, stepover, stock_to_leave, clearance_z: _, retract_z: _, top_z: _, bottom_z: _, stepdown, feed, plunge_feed, climb,
            strategy, entry, helix_radius, links: _, optimal_load, blend_turns, blend_radius, rest, corner_relief, tilt, pass_start, picks,
        } => Inputs {
            params: PocketParams {
                links, tool_diameter: d, stepover: *stepover, stock_to_leave: *stock_to_leave, clearance_z, retract_z, top_z, bottom_z,
                stepdown: *stepdown, feed: *feed, plunge_feed: *plunge_feed, climb: *climb, strategy: *strategy, entry: *entry,
                helix_radius: *helix_radius, optimal_load: *optimal_load, blend_turns: *blend_turns, blend_radius: *blend_radius,
            },
            extras: Extras {
                floor_stock: 0.0, tilted: tilt.is_some(), yawed: false, sketch: false, boundary: false, avoid: false, flat_end_mill: true,
                rest: rest.is_some(), pass_start: *pass_start, picks: *picks != Default::default(), corner_relief, stock_top,
            },
            kind: Kind::Pocket,
        },
        // The `troch` controls belong to the Trochoidal method, which V2
        // refuses; `stepover` is not read by 2D Adaptive on either planner.
        OpParams::Adaptive2D {
            stepover, stock_to_leave, clearance_z: _, retract_z: _, top_z: _, bottom_z: _, stepdown, feed, plunge_feed, climb,
            entry, helix_radius, links: _, optimal_load, method, troch: _, blend_turns, blend_radius, rest, corner_relief, tilt, pass_start, picks,
        } => Inputs {
            params: PocketParams {
                links, tool_diameter: d, stepover: *stepover, stock_to_leave: *stock_to_leave, clearance_z, retract_z, top_z, bottom_z,
                stepdown: *stepdown, feed: *feed, plunge_feed: *plunge_feed, climb: *climb, strategy: PocketStrategy::Adaptive, entry: *entry,
                helix_radius: *helix_radius, optimal_load: *optimal_load, blend_turns: *blend_turns, blend_radius: *blend_radius,
            },
            extras: Extras {
                floor_stock: 0.0, tilted: tilt.is_some(), yawed: false, sketch: false, boundary: false, avoid: false, flat_end_mill: true,
                rest: rest.is_some(), pass_start: *pass_start, picks: *picks != Default::default(), corner_relief, stock_top,
            },
            kind: Kind::Adaptive(*method),
        },
        // 2D Offset steps by `stepover` and has no strategy, load or rest field.
        OpParams::Offset2D {
            stepover, stock_to_leave, clearance_z: _, retract_z: _, top_z: _, bottom_z: _, stepdown, feed, plunge_feed, climb,
            entry, helix_radius, links: _, blend_turns, blend_radius, corner_relief, tilt, pass_start, picks,
        } => Inputs {
            params: PocketParams {
                links, tool_diameter: d, stepover: *stepover, stock_to_leave: *stock_to_leave, clearance_z, retract_z, top_z, bottom_z,
                stepdown: *stepdown, feed: *feed, plunge_feed: *plunge_feed, climb: *climb, strategy: PocketStrategy::Waterline, entry: *entry,
                helix_radius: *helix_radius, optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD, blend_turns: *blend_turns, blend_radius: *blend_radius,
            },
            extras: Extras {
                floor_stock: 0.0, tilted: tilt.is_some(), yawed: false, sketch: false, boundary: false, avoid: false, flat_end_mill: true,
                rest: false, pass_start: *pass_start, picks: *picks != Default::default(), corner_relief, stock_top,
            },
            kind: Kind::Offset,
        },
        _ => return Err(GenError::Invalid("the V2 2D Pocket, 2D Offset and 2D Adaptive planner was called for a different operation kind".to_string())),
    })
}

/// True when V2 refuses no setting of this 2D Pocket (#7786) or 2D Adaptive
/// (#7798) by itself, so a V2 path of it can exist: the stamp (#8181) reads
/// it. A refused setting keeps the v1 path current under V2, as for a kind
/// that V2 does not plan.
pub(in crate::operation) fn settings_planned(params: &OpParams) -> bool {
    let (OpParams::Pocket { mut links, .. } | OpParams::Adaptive2D { mut links, .. } | OpParams::Offset2D { mut links, .. }) = *params else { return false };
    links.approach.stock_top = None; // a value of the job, not a setting
    of_params(params, 1.0, links, (0.0, None, 0.0, 0.0)).is_ok_and(|i| {
        check(&i).is_ok()
            && match i.kind {
                Kind::Offset => machining2d::offset_v2_settings(&i.params, i.extras.corner_relief),
                Kind::Pocket => machining2d::pocket_v2_settings(&i.params, i.extras.corner_relief),
                Kind::Adaptive(m) => machining2d::adaptive_v2_settings(&i.params, m, i.extras.corner_relief),
            }
    })
}

/// The walls and the V2 path of one 2D Pocket or 2D Adaptive job. `region`
/// gives the walls; it runs after each refusal of the kind, so that no
/// region control runs for a job that V2 refuses (#7797 review).
pub(in crate::operation::generate) fn plan_job(
    params: &OpParams,
    job: Job,
    region: impl FnOnce() -> Result<Region, GenError>,
) -> Result<(Region, Toolpath), GenError> {
    if matches!(params, OpParams::Pocket { strategy: PocketStrategy::Adaptive, .. }) {
        return Err(GenError::Invalid(crate::operation::POCKET_ADAPTIVE_RETIRED.into()));
    }
    let (mut top, bottom) = (req_z(job.hl.top, "Top of Part Z")?, req_z(job.hl.bottom, "Bottom of Part Z")?);
    if matches!(params, OpParams::Pocket { .. } | OpParams::Offset2D { .. }) {
        // #7793, #4884: the ladder of the rings starts at the true stock top where
        // the stock stands over Top of Part; `validate` refuses a clearance
        // or retract plane under that top by name. #7957 audit: the authored
        // window is checked before the raise, as the old planner checks it.
        if top < bottom {
            return Err(GenError::Invalid("cut top below cut bottom".into()));
        }
        top = job.links.approach.stock_top.map_or(top, |s| s.max(top));
    }
    let heights = (job.hl.clearance, job.hl.retract, top, bottom);
    let own = of_params(params, job.d, job.links, heights)?;
    let extras = Extras {
        tilted: own.extras.tilted || job.framed,
        // #7796: a pocket reads no earlier pass, so its walls and its path
        // are in one frame, which `generate` turns back. 2D Adaptive: #7802.
        yawed: matches!(own.kind, Kind::Adaptive(_)) && job.yaw.is_some(),
        sketch: job.sketch,
        boundary: job.boundary,
        avoid: job.avoid,
        flat_end_mill: job.flat_end_mill,
        ..own.extras
    };
    let inputs = Inputs { extras, ..own };
    check(&inputs)?;
    let walls = region()?;
    let path = plan(&inputs, &walls)?;
    Ok((walls, path))
}

/// The options of the operation that live outside [`PocketParams`].
struct Extras<'a> {
    pub floor_stock: f64,
    pub tilted: bool,
    pub yawed: bool,
    pub sketch: bool,
    pub boundary: bool,
    pub avoid: bool,
    pub flat_end_mill: bool,
    pub rest: bool,
    pub pass_start: PassStart,
    pub picks: bool,
    pub corner_relief: &'a CornerRelief,
    /// The top of the job's stock, in the frame of the parameters.
    pub stock_top: Option<f64>,
}

/// Each option of the job that V2 does not plan, refused by name.
fn check(i: &Inputs<'_>) -> Result<(), GenError> {
    let (e, lead) = (&i.extras, match i.kind { Kind::Pocket => V2_POCKET, Kind::Adaptive(_) => V2_ADAPTIVE, Kind::Offset => V2_OFFSET });
    let refuse = |what: &str| Err(GenError::Invalid(format!("{lead} {what} (turn DEBUGGING V2 PATHS off for the old planner)")));
    if e.yawed {
        return refuse("does not plan a rotated WCS yet");
    }
    if let Some(what) = common_refusal(e.floor_stock, e.tilted, e.sketch, e.boundary, e.avoid, e.flat_end_mill) {
        return refuse(what);
    }
    if e.rest {
        return refuse("does not plan rest machining yet");
    }
    if e.pass_start != PassStart::Auto {
        return refuse("does not plan a pass start side yet: set it to Auto");
    }
    if e.picks {
        return refuse("does not plan start or exit picks yet");
    }
    // Stock over the first level is material that the ladder does not plan:
    // it is never assumed cleared (2D Adaptive; the rings start there).
    if e.stock_top.is_some_and(|s| s > i.params.top_z + 1e-6) {
        return refuse("does not plan stock above Top of Part yet: raise Top of Part to the stock top");
    }
    Ok(())
}

/// The V2 path of one job over `walls`, after [`check`], with the note that
/// holds its post.
fn plan(i: &Inputs<'_>, walls: &Region) -> Result<Toolpath, GenError> {
    let (mut path, kind) = match i.kind {
        Kind::Offset => (machining2d::offset_v2(&i.params, walls, i.extras.corner_relief)?, "2D Offset"),
        Kind::Pocket => (machining2d::pocket_v2(&i.params, walls, i.extras.corner_relief)?, "2D Pocket"),
        Kind::Adaptive(m) => (machining2d::adaptive_v2(&i.params, m, walls, i.extras.corner_relief)?, "2D Adaptive"),
    };
    path.notes.push(format!("{V2_EXPERIMENTAL} the path kernel planned this {kind}; it can be shown and simulated, and it cannot be posted"));
    Ok(path)
}
