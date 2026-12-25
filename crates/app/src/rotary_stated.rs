//! The stated rotation-axis resolver (#2772, parts 1 and 2): the
//! lines a rotary kind may turn its work about, taken from
//! STATEMENTS - the operation's own stated direction first, else the
//! mounted machine's stated rotary lines - each anchored through the
//! setup's work offset origin (the indexed post's setup law: the WCS
//! sits on the rotary centreline, the same law the index-swing clause
//! reads). Nothing stated is `None`: today's behaviour, the free fit,
//! stands unchanged. A stated line that leans or is no direction
//! refuses by name, exactly as the swing clause refuses it - never
//! read as unstated, never judged as if level (#818's law).
//!
//! The JUDGE of a stated line against the model's faces is the motion
//! crate's (`multiaxis::axis_stated`): the fit's own concurrency,
//! coarseness and bearing gates about the stated line, with a
//! refusal that names the disagreement. This module only READS the
//! document: the params arm, the mounted machine, the work offset.
//!
//! Provenance: our own reading of our own `.mch` grammar
//! (`assets/machines/AGENTS.md`) and the indexed-post setup law of
//! machine-tool practice; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::machine::AxisLimits;
use crate::machining2d::GenError;
use crate::multiaxis::axis::Axis;
use crate::multiaxis::axis_stated::canonical;
use crate::operation::{FeatureSel, OpParams, OpType, SrcRef};
use crate::posting::index_swing::{rotary_line, RotaryLine};

/// The operation's own stated rotation axis (`stated_axis`, None on
/// every other kind and every older file): a direction ratio, never
/// unit-scaled - the machine file's own law for its `axis` vector.
#[must_use]
pub fn op_stated(params: &OpParams) -> Option<[f64; 3]> {
    match params {
        OpParams::RotaryContour { stated_axis, .. }
        | OpParams::RotaryParallel { stated_axis, .. }
        | OpParams::RotaryOffset { stated_axis, .. }
        | OpParams::RotaryFlow { stated_axis, .. }
        | OpParams::RotaryGuided { stated_axis, .. } => *stated_axis,
        _ => None,
    }
}

/// The stated lines of a rotary op, pure: the op's own direction
/// first, else every work-turning rotary's or the spindle C's stated
/// line (a stated `axis` vector, else the RS-274 letter's line - the
/// swing clause's own reading, `rotary_line`), each anchored through
/// `anchor` (the work offset's world position). `Some(Err)` is a
/// stated line that cannot be meant (it leans, or is no direction) -
/// refused by name, never read as unstated. `None` is NOTHING
/// STATED: today's free fit stands.
///
/// `rotaries` is the mounted machine's rotary inventory (`Machine::
/// rotary_axes` order, the kinematic chain); None is no machine.
#[must_use]
pub fn lines_of(
    op: Option<[f64; 3]>,
    rotaries: Option<&[AxisLimits]>,
    anchor: [f64; 3],
) -> Option<Result<Vec<(String, Axis)>, GenError>> {
    let anchor = crate::geometry::Point3::new(anchor[0], anchor[1], anchor[2]);
    // The operation's own statement wins over the machine's.
    if let Some(d) = op {
        return Some(match canonical(d, anchor) {
            Some(ax) => Ok(vec![("the operation's stated axis".into(), ax)]),
            None => Err(GenError::Invalid(format!(
                "the stated rotation axis ({}, {}, {}) is no direction - write it as three finite numbers, not all zero",
                d[0], d[1], d[2]
            ))),
        });
    }
    let mut out = Vec::new();
    for a in rotaries? {
        if !(a.turns_part == Some(true) || a.name.trim().eq_ignore_ascii_case("C")) {
            continue; // a head's own tilt turns the tool, not the work
        }
        match rotary_line(a) {
            RotaryLine::Horizontal(u) => out.push((a.name.clone(), canonical(u, anchor))),
            RotaryLine::Vertical => out.push((a.name.clone(), canonical([0.0, 0.0, 1.0], anchor))),
            // A stated vector that leans or is no direction: the swing
            // clause's own refusal, at the generation door too.
            RotaryLine::Leaning => {
                return Some(Err(GenError::Invalid(format!(
                    "the machine's rotary {} states an axis that leans or is no direction - the \
                     post cannot judge the work it swings, so the rotary kinds refuse it; state \
                     a level or a vertical line",
                    a.name
                ))));
            }
            // No vector and no RS-274 letter: nothing this resolver
            // may claim (the post's own door names it).
            RotaryLine::Unknown => {}
        }
    }
    // `rotary_line` hands out finite non-zero directions, so no
    // candidate is dropped here; the filter stands for the law.
    let out: Vec<(String, Axis)> = out.into_iter().filter_map(|(n, l)| l.map(|ax| (n, ax))).collect();
    (!out.is_empty()).then_some(Ok(out))
}

/// The stated lines of a rotary operation from the document: the
/// op's params, the setup's mounted machine, the setup's work offset
/// origin. See [`lines_of`] for the reading.
#[must_use]
pub fn axis_lines(
    world: &World,
    setup: Option<&str>,
    params: &OpParams,
) -> Option<Result<Vec<(String, Axis)>, GenError>> {
    axis_lines_of(world, setup, op_stated(params))
}

/// [`axis_lines`] from the op's own statement alone (the display reads it
/// of the open draft; the machine and the work offset come from the
/// world).
#[must_use]
pub fn axis_lines_of(
    world: &World,
    setup: Option<&str>,
    op: Option<[f64; 3]>,
) -> Option<Result<Vec<(String, Axis)>, GenError>> {
    let rotaries: Option<Vec<AxisLimits>> = crate::machine::of_setup(world, setup)
        .1
        .map(|m| m.axes.iter().filter(|a| a.rotary).cloned().collect());
    lines_of(
        op,
        rotaries.as_deref(),
        crate::posting::wcs_context(world, setup).1,
    )
}

/// The line Rotary Contour or Rotary Parallel turns about, and whether
/// the kind plans for a part that is no revolve about it (`true`).
/// Nothing stated keeps the free fit. On a stated line the whole-model
/// judge refuses (the part is not a shape of revolution about it), the
/// kind falls back to the scoped judge's freeform arm: Rotary Parallel
/// plans the wrap passes (`rotary_parallel_wrap`) and Rotary Contour the
/// ring ladder (`rotary_contour_rings`), every move proved; a round part
/// keeps the whole-model judge and its laid ladder, bit for bit
/// ([`judged_parallel`]).
pub fn judged_rotary(
    facets: &[crate::geometry::Triangle],
    lines: Option<&[crate::multiaxis::axis_stated::Stated]>,
) -> Result<(Axis, bool), GenError> {
    match lines {
        Some(ls) => judged_parallel(facets, ls),
        None => Ok((crate::multiaxis::axis::fit(facets)?, false)),
    }
}

/// Rotary Parallel's (and Rotary Contour's) judge of the stated `lines`
/// (#7175): the whole-model revolution judge first, so a round part
/// keeps its line and its laid ladder (`false`); where that judge
/// refuses, the scoped conflict detector (Rotary Flow's and Rotary
/// Guided's) - a part that is no revolve about the line runs the proved
/// wrap passes or rings (`true`).
/// Only the scoped law's freeform arm answers (`freeform_line`): a part
/// the fit trusts as a revolve - on a line near the stated one or not -
/// keeps the whole-model judge's align-the-part refusal.
pub fn judged_parallel(
    facets: &[crate::geometry::Triangle],
    lines: &[crate::multiaxis::axis_stated::Stated],
) -> Result<(Axis, bool), GenError> {
    use crate::multiaxis::{axis_stated::judged_any, freeform_line};
    match judged_any(facets, lines) {
        Ok(ax) => Ok((ax, false)),
        Err(e) => freeform_line(facets, lines).map(|ax| (ax, true)).ok_or(e),
    }
}

/// Rotary Parallel's radial stock to leave (#7409) and stepover; Rotary
/// Contour states neither (0 and the cos-law).
pub(crate) fn parallel_numbers(params: &OpParams) -> (f64, Option<f64>) {
    match params {
        OpParams::RotaryParallel { stock_to_leave, stepover, .. } => (*stock_to_leave, *stepover),
        _ => (0.0, None),
    }
}

/// Picked faces on the wrap passes or rings (#7175): not read yet, so
/// refused by `kind`'s name; a round part's picks pass through.
pub fn wrap_picks<T>(kind: &str, wrap: bool, picked: Option<T>) -> Result<Option<T>, GenError> {
    if wrap && picked.is_some() {
        return Err(GenError::Invalid(format!(
            "{kind}: picked faces are not read yet on a part that is not a shape of revolution about the stated rotary line (#7175) - set the geometry to the whole model"
        )));
    }
    Ok(picked)
}

/// Where the resolved rotation axis came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisSource {
    Stated,
    Machine,
    Fitted,
}

/// The canonical axis line in the setup frame and the source that supplied it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedAxis {
    pub line: Axis,
    pub source: AxisSource,
}

pub(crate) fn resolve_axis(
    world: &World,
    setup: Option<&str>,
    params: &OpParams,
    facets: &[crate::geometry::Triangle],
) -> Option<ResolvedAxis> {
    // Rotary Flow judges through the scoped conflict detector (#2772):
    // its band contact is the radial ball drop, proved against every
    // facet, so a freeform with a stated axis resolves here and the
    // verify frame reads the same line the generator turned about.
    // Every other rotary kind keeps the whole-model revolution gate.
    // #6462: Rotary Guided judges through the same scoped law.
    let flow = matches!(params, OpParams::RotaryFlow { .. } | OpParams::RotaryGuided { .. });
    let (line, source) = match axis_lines(world, setup, params).transpose().ok()? {
        Some(lines) => {
            let axes: Vec<_> = lines.iter().map(|(_, line)| *line).collect();
            let line = if flow {
                crate::multiaxis::axis_stated::holds_any_scoped(facets, &axes)?
            } else if matches!(params, OpParams::RotaryParallel { .. } | OpParams::RotaryContour { .. }) {
                // #7175: the line `judged_parallel` turned about.
                crate::multiaxis::axis_stated::holds_any(facets, &axes)
                    .or_else(|| crate::multiaxis::axis_stated::holds_any_scoped(facets, &axes))?
            } else {
                crate::multiaxis::axis_stated::holds_any(facets, &axes)?
            };
            let source = if op_stated(params).is_some() {
                AxisSource::Stated
            } else {
                AxisSource::Machine
            };
            (line, source)
        }
        None => (crate::multiaxis::axis::fit(facets).ok()?, AxisSource::Fitted),
    };
    Some(ResolvedAxis { line, source })
}

/// Read the axis for an operation draft from the material generation uses.
/// This resolves the axis independently of the other requirements for a path.
#[must_use]
pub fn preview_axis_of(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Option<ResolvedAxis> {
    match (params.kind(), src) {
        (
            OpType::RotaryContour | OpType::RotaryParallel | OpType::RotaryOffset,
            SrcRef::Stock | SrcRef::Entity(_),
        ) => {}
        (OpType::RotaryParallel, SrcRef::Selection(items))
            if items.first().is_some_and(|first| {
                items.iter().all(|item| {
                    item.entity == first.entity
                        && matches!(item.feature, FeatureSel::Face(_) | FeatureSel::Patch(_))
                })
            }) => {}
        (OpType::RotaryFlow | OpType::RotaryGuided, SrcRef::Selection(items))
            if !items.is_empty() && items.iter().all(|item| matches!(item.feature, FeatureSel::Chain(_))) => {}
        _ => return None,
    }
    let facets = crate::operation::source_facets(world, setup, src).ok()?;
    resolve_axis(world, setup, params, &facets)
}
