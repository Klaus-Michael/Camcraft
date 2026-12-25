//! Hole-group detection and one-action operation planning (#6131).
//!
//! Groups recognized holes of a source by `(diameter, hole_type)` and plans
//! one Drill, Tap, or Thread operation per group, shared by the MCP
//! `detect_holes` tool and the Model page's Holes section.
//!
//! Provenance: our own planning layer over `drilling::group_holes`,
//! `operation::seed_params`, and `commands::CreateOperation`. No vendor
//! material was consulted.

use flecs_ecs::prelude::World;

use super::tool_gate;
use super::tool_law::cutting_radius;
use super::{free_name_avoiding, holes_of, seed_for_tool, seed_params, KindInfo, OpParams, OpType, SrcRef};
use crate::commands::{BatchCommand, Command, CreateOperation};
use crate::drilling::{
    classify_hole, group_holes, CycleChoice, Hole, HoleGroup, HoleType, TAP_MATCH_TOL,
};
use crate::model;
use crate::tools::{Tool, ToolKind};

/// Operation kind planned for one detected hole group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleOpKind {
    Drill,
    Tap,
    Thread,
}

impl HoleOpKind {
    /// Canonical display label (`"Drill"`, `"Tap"`, `"Thread"`).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Drill => "Drill",
            Self::Tap => "Tap",
            Self::Thread => "Thread",
        }
    }

    /// Parse an operation-kind word (case-insensitive).
    #[must_use]
    pub fn from_word(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "drill" => Some(Self::Drill),
            "tap" => Some(Self::Tap),
            "thread" | "thread_mill" | "threadmill" => Some(Self::Thread),
            _ => None,
        }
    }

    /// Underlying [`OpType`] stored on the operation entity.
    #[must_use]
    pub const fn op_type(self) -> OpType {
        match self {
            Self::Drill | Self::Tap => OpType::Drill,
            Self::Thread => OpType::Thread,
        }
    }

    /// Default operation kind for a detected hole group given the document's tools.
    #[must_use]
    pub fn default_for(world: &World, group: &HoleGroup) -> Self {
        if group.hole_type != HoleType::Tapped {
            return Self::Drill;
        }
        let tools = document_tools(world);
        let has_matching_tap = tools
            .iter()
            .any(|(_, t)| t.kind == ToolKind::Tap && tap_match_distance(t, group.diameter) <= TAP_MATCH_TOL);
        let has_fitting_thread_mill = tools.iter().any(|(_, t)| {
            matches!(t.kind, ToolKind::ThreadMill | ToolKind::ThreadMillSingle)
                && t.diameter.is_finite()
                && t.diameter > 0.0
                && t.diameter < group.diameter
        });
        if has_matching_tap {
            Self::Tap
        } else if has_fitting_thread_mill {
            Self::Thread
        } else {
            Self::Tap
        }
    }
}

/// Optional filter applied to `detect_holes` on an existing operation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoleFilter {
    pub min_diameter: Option<f64>,
    pub max_diameter: Option<f64>,
    pub hole_type: Option<HoleType>,
}

impl HoleFilter {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.min_diameter.is_none() && self.max_diameter.is_none() && self.hole_type.is_none()
    }

    /// True when `diameter` falls within `[min_diameter, max_diameter]`.
    #[must_use]
    pub fn matches_diameter(&self, diameter: f64) -> bool {
        self.min_diameter.is_none_or(|min_d| diameter + 1e-6 >= min_d)
            && self.max_diameter.is_none_or(|max_d| diameter - 1e-6 <= max_d)
    }

    /// Keep only radial cross holes matching diameter and optional [`HoleType`].
    #[must_use]
    pub fn matches_cross(&self, hole: &crate::drilling::CrossHole) -> bool {
        self.matches_diameter(2.0 * hole.radius)
            && self.hole_type.is_none_or(|want| {
                want == if hole.through { HoleType::Through } else { HoleType::Blind }
            })
    }

    /// Keep only axial holes matching diameter and optional [`HoleType`].
    #[must_use]
    pub fn matches(&self, hole: &Hole, tap_diameters: &[f64]) -> bool {
        self.matches_diameter(2.0 * hole.radius)
            && self.hole_type.is_none_or(|want| classify_hole(hole, tap_diameters) == want)
    }
}

/// One planned operation for a detected hole group.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedHoleOp {
    pub name: String,
    pub op_kind: HoleOpKind,
    pub tool: String,
    pub diameter: f64,
    pub hole_type: HoleType,
    pub hole_count: usize,
    pub src: SrcRef,
    pub params: OpParams,
}

/// Optional per-group overrides supplied by a caller when creating operations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupOverride {
    pub op_kind: Option<HoleOpKind>,
    pub tool: Option<String>,
    pub name: Option<String>,
}

fn document_tools(world: &World) -> Vec<(String, Tool)> {
    model::named_entities(world)
        .into_iter()
        .filter_map(|(name, e)| model::tool_of(world, &e).map(|t| (name, t)))
        .collect()
}

/// Minor and nominal tap-drill diameters (mm) of every Tap tool currently in
/// the document. Thread mills are excluded because their cutting diameter is
/// smaller than the hole they thread, so they do not identify a smaller plain
/// bore as tapped.
#[must_use]
pub fn document_tap_diameters(world: &World) -> Vec<f64> {
    let mut out = Vec::new();
    for (_, t) in document_tools(world) {
        if t.kind != ToolKind::Tap {
            continue;
        }
        if let Ok(r) = cutting_radius(&t) {
            let minor = 2.0 * r;
            if minor.is_finite() && minor > 0.0 {
                out.push(minor);
            }
        }
        if t.diameter.is_finite() && t.pitch.is_finite() {
            let tap_drill = t.diameter - t.pitch;
            if tap_drill > 0.0 {
                out.push(tap_drill);
            }
        }
    }
    out
}

/// Detect and group all axial holes of `src` by `(diameter, hole_type)`.
///
/// # Errors
/// Returns an error if `src` has no readable geometry.
pub fn detect_hole_groups(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
) -> Result<Vec<HoleGroup>, String> {
    let holes = holes_of(world, setup, src).map_err(|e| e.to_string())?;
    let tap_dias = document_tap_diameters(world);
    Ok(group_holes(&holes, &tap_dias))
}

fn tap_match_distance(tool: &Tool, hole_dia: f64) -> f64 {
    let mut best = f64::INFINITY;
    if let Ok(r) = cutting_radius(tool) {
        best = best.min((2.0 * r - hole_dia).abs());
    }
    if tool.diameter.is_finite() && tool.pitch.is_finite() {
        let tap_drill = tool.diameter - tool.pitch;
        if tap_drill > 0.0 {
            best = best.min((tap_drill - hole_dia).abs());
        }
    }
    best
}

/// Pick the best document tool for `group` and `op_kind`, or `None` if no
/// tool in the document fits the operation kind.
#[must_use]
pub fn pick_tool_for_hole_group(
    world: &World,
    group: &HoleGroup,
    op_kind: HoleOpKind,
) -> Option<String> {
    let tools = document_tools(world);
    match op_kind {
        HoleOpKind::Drill => {
            let max_dia = group.diameter + crate::drilling::DIAMETER_GROUP_TOL;
            let mut drills: Vec<(&str, f64)> = tools
                .iter()
                .filter(|(_, t)| {
                    t.kind == ToolKind::Drill
                        && t.diameter.is_finite()
                        && t.diameter > 0.0
                        && t.diameter <= max_dia
                })
                .map(|(n, t)| (n.as_str(), (t.diameter - group.diameter).abs()))
                .collect();
            drills.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(b.0)));
            if let Some((name, _)) = drills.first() {
                return Some((*name).to_owned());
            }
            // Exclude ToolKind::Tap, the tools that only spot (#5776, #897),
            // a center drill and oversized cutters from Drill fallback.
            KindInfo::ALL.get(OpType::Drill as usize).and_then(|k| {
                tool_gate::fitting_tools(world, k)
                    .into_iter()
                    .rev()
                    .find(|name| {
                        model::find_by_name(world, name)
                            .and_then(|e| model::tool_of(world, &e))
                            .is_some_and(|t| {
                                !matches!(t.kind, ToolKind::Tap | ToolKind::Taper | ToolKind::SpotDrill | ToolKind::CenterDrill)
                                    && t.diameter.is_finite()
                                    && t.diameter > 0.0
                                    && t.diameter <= max_dia
                            })
                    })
            })
        }
        HoleOpKind::Tap => {
            let mut taps: Vec<(&str, f64)> = tools
                .iter()
                .filter(|(_, t)| t.kind == ToolKind::Tap)
                .map(|(n, t)| (n.as_str(), tap_match_distance(t, group.diameter)))
                .filter(|(_, dist)| *dist <= TAP_MATCH_TOL)
                .collect();
            taps.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(b.0)));
            taps.first().map(|(n, _)| (*n).to_owned())
        }
        HoleOpKind::Thread => {
            let mut mills: Vec<(&str, f64)> = tools
                .iter()
                .filter(|(_, t)| {
                    matches!(t.kind, ToolKind::ThreadMill | ToolKind::ThreadMillSingle)
                        && t.diameter.is_finite()
                        && t.diameter > 0.0
                        && t.diameter < group.diameter
                })
                .map(|(n, t)| (n.as_str(), group.diameter - t.diameter))
                .collect();
            mills.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(b.0)));
            mills.first().map(|(n, _)| (*n).to_owned())
        }
    }
}

/// Plan one operation for `group`.
///
/// # Errors
/// Returns an error if no fitting tool exists, if a custom name is
/// taken, or if no free name exists (#6882).
pub fn plan_hole_group_operation(
    world: &World,
    src: &SrcRef,
    group: &HoleGroup,
    ov: &GroupOverride,
    reserved: &mut Vec<String>,
) -> Result<PlannedHoleOp, String> {
    let op_kind = ov.op_kind.unwrap_or_else(|| HoleOpKind::default_for(world, group));
    let tool = match &ov.tool {
        Some(t) => t.clone(),
        None => pick_tool_for_hole_group(world, group, op_kind).ok_or_else(|| {
            format!(
                "no {} tool in the document for {:.2} mm {} hole group",
                op_kind.label(),
                group.diameter,
                group.hole_type.label()
            )
        })?,
    };
    let name = match &ov.name {
        Some(n) => {
            if !model::name_is_free(world, n) || reserved.contains(n) {
                return Err(format!("operation name '{n}' is already in use"));
            }
            n.clone()
        }
        // #6882: the one free-name rule; the batch reserves each name it
        // plans, inside one undo step.
        None => free_name_avoiding(world, op_kind.label(), reserved).ok_or_else(|| format!("no free name for {}", op_kind.label()))?,
    };
    let mut params = seed_params(op_kind.op_type() as usize);
    if let Some(t) = model::find_by_name(world, &tool).and_then(|e| model::tool_of(world, &e)) {
        // #6882: the one seed chain; for a Drill, Tap or Thread kind only
        // its feed seed acts, as before.
        seed_for_tool(world, &mut params, &t);
    }
    match &mut params {
        OpParams::Drill { holes, cycle, .. } => {
            *holes = group.holes.clone();
            if op_kind == HoleOpKind::Tap {
                *cycle = CycleChoice::Tap;
            }
        }
        OpParams::Thread { holes, .. } => {
            *holes = group.holes.clone();
        }
        _ => return Err(format!("unsupported hole operation kind '{}'", op_kind.label())),
    }
    // #6374: a replaced thread keeps its nominal size (the groups are read in the active setup).
    crate::thread_callout_ops::take_thread_radii(world, src, crate::setup::active(world).as_deref(), &mut params);
    reserved.push(name.clone());
    Ok(PlannedHoleOp {
        name,
        op_kind,
        tool,
        diameter: group.diameter,
        hole_type: group.hole_type,
        hole_count: group.holes.len(),
        src: src.clone(),
        params,
    })
}

/// Build one undoable [`BatchCommand`] that creates every planned hole operation
/// with strictly sequential `OperationMeta::order` values. Each step is staged
/// and inverted before returning so `world` is unchanged until the caller
/// executes the batch, and any failure leaves `world` untouched.
///
/// # Errors
/// Returns an error if `plans` is empty or if any operation fails `CreateOperation` validation.
pub fn create_hole_group_batch(
    world: &World,
    plans: &[PlannedHoleOp],
) -> Result<BatchCommand, String> {
    if plans.is_empty() {
        return Err(String::from("no hole groups to create operations for"));
    }
    let mut built: Vec<CreateOperation> = Vec::with_capacity(plans.len());
    for p in plans {
        match CreateOperation::new(world, &p.name, &p.tool, p.src.clone(), p.params.clone()) {
            Ok(cmd) => {
                cmd.apply(world);
                built.push(cmd);
            }
            Err(e) => {
                for prev in built.iter().rev() {
                    prev.invert(world);
                }
                return Err(e.to_string());
            }
        }
    }
    for cmd in built.iter().rev() {
        cmd.invert(world);
    }
    let cmds: Vec<Box<dyn Command>> = built.into_iter().map(|c| Box::new(c) as Box<dyn Command>).collect();
    Ok(BatchCommand::new("Create hole operations", cmds))
}

/// True when `tap_dia` matches `hole_dia` within [`TAP_MATCH_TOL`].
#[must_use]
pub fn matches_tap_diameter(hole_dia: f64, tap_dia: f64) -> bool {
    hole_dia.is_finite() && tap_dia.is_finite() && (hole_dia - tap_dia).abs() <= TAP_MATCH_TOL
}
