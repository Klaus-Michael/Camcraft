//! The file mirror of `links::Approach` (M11.3 B/C/D): one optional
//! `approach` object inside an op's `links`, absent when every entry,
//! lead and feed parameter is its default and, inside it, only the fields
//! that differ - so every earlier file reads unchanged and every op that
//! never touched them saves byte-identically (no version step: the
//! serde-default law). The runtime `center_cutting` flag is the tool's,
//! never written here. Provenance: our own file format.

use super::*;

use crate::links::{Approach, Compensation, FeedStart};
use crate::machining2d::Lead;

/// The changed fields of an op's [`Approach`]; every field absent is
/// the default.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct ApproachDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_max_len: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_to_depth: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helix_min_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helix_pitch: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helix_angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helix_cw: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_sweep: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plunge_height: Option<f64>,
    /// Where a plunge changes from rapid to feed (#4720): written only
    /// when stated; absent is `Auto` (the plunge height), every earlier
    /// file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_start: Option<FeedStartDto>,
    /// The approach distance outside the stock (#3745), mm: written only
    /// when it differs from the default; absent is the default, every
    /// earlier file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approach_distance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_feed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plunge_feed: Option<f64>,
    /// Explicit vertical retract feed rate in mm/min (#4719, 2D Pocket only);
    /// absent is rapid (`None`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retract_feed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_feed_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_engagement: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_out: Option<LeadDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext_in: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext_out: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap: Option<f64>,
    /// #7479: Rotary Offset's lead-out arc at each level end: written only
    /// when on; absent is the straight lift, every earlier file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_exit_arc: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_start: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_tol: Option<f64>,
    /// The pocket's horizontal (G17) arc entry (M11.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_xy: Option<bool>,
    /// Pre-drilled entry (#1449): written only when on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predrilled: Option<bool>,
    /// "Pre-drilled only" (#1449): written only when on. Unlike the other
    /// keys it steps the file to `PREDRILLED_ONLY_PROJECT_VERSION`: an
    /// older reader would drop it and lose the refusal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predrilled_only: Option<bool>,
    /// Cutter compensation in the control (M13.11): written only when
    /// on; absent is in computer, every earlier file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control_comp: Option<bool>,
    /// The wear variant (#38): written only when on; absent is not
    /// wear, every earlier file. `control_comp` wins if both are set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wear_comp: Option<bool>,
    /// Legacy pre-#3339 start point, read on load and migrated to op `picks`.
    #[serde(default, skip_serializing)]
    pub start_point: Option<[f64; 2]>,
    /// Legacy pre-#3339 exit point, read on load and migrated to op `picks`.
    #[serde(default, skip_serializing)]
    pub exit_point: Option<[f64; 2]>,
    /// The equal-steps depth ladder (#2012): written only when on;
    /// absent is the remainder ladder, every earlier file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equal_steps: Option<bool>,
    /// A typed pre-drilled entry point (#1449): written only when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predrilled_point: Option<TypedHoleDto>,
}

/// A typed pre-drilled entry point (#1449): the hole centre, its diameter
/// and the Z it is open to at full diameter (mm, world coordinates; the
/// WCS origin does not shift them), and
/// the explicit choice "the hole exists". `hole_exists` is always
/// written, so an MCP patch of `false` reads back.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TypedHoleDto {
    pub x: f64,
    pub y: f64,
    pub diameter: f64,
    pub bottom_z: f64,
    #[serde(default)]
    pub hole_exists: bool,
}

/// A stated feed-start height (#4720):
/// `{"mode": "above_material", "value": mm}` or
/// `{"mode": "absolute_z", "value": z}` - one flat shape, so an MCP patch
/// that changes only the mode merges.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(tag = "mode", content = "value", rename_all = "snake_case")]
pub enum FeedStartDto {
    AboveMaterial(f64),
    AbsoluteZ(f64),
}

fn feed_start_dto(f: FeedStart) -> Option<FeedStartDto> {
    match f {
        FeedStart::Auto => None,
        FeedStart::AboveMaterial(v) => Some(FeedStartDto::AboveMaterial(v)),
        FeedStart::AbsoluteZ(v) => Some(FeedStartDto::AbsoluteZ(v)),
    }
}

fn feed_start_of(d: Option<FeedStartDto>) -> FeedStart {
    match d {
        None => FeedStart::Auto,
        Some(FeedStartDto::AboveMaterial(v)) => FeedStart::AboveMaterial(v),
        Some(FeedStartDto::AbsoluteZ(v)) => FeedStart::AbsoluteZ(v),
    }
}

fn lead_dto(l: Lead) -> LeadDto {
    match l {
        Lead::None => LeadDto::None,
        Lead::Linear { length } => LeadDto::Linear { length },
        Lead::Arc { radius } => LeadDto::Arc { radius },
        Lead::Tangential { radius } => LeadDto::Tangential { radius },
        Lead::Perpendicular { length } => LeadDto::Perpendicular { length },
    }
}

fn lead_of(d: LeadDto) -> Lead {
    match d {
        LeadDto::None => Lead::None,
        LeadDto::Linear { length } => Lead::Linear { length },
        LeadDto::Arc { radius } => Lead::Arc { radius },
        LeadDto::Tangential { radius } => Lead::Tangential { radius },
        LeadDto::Perpendicular { length } => Lead::Perpendicular { length },
    }
}

/// `a` as written: `None` when every saved field is the default.
#[must_use]
pub fn approach_to_dto(a: &Approach) -> Option<ApproachDto> {
    let dto = build_approach_dto(a, Some(&Approach::DEFAULT));
    (dto != ApproachDto::default()).then_some(dto)
}

/// Every listed field of `a`, including defaults, for MCP patch verification.
#[must_use]
pub fn approach_full_dto(a: &Approach) -> ApproachDto {
    build_approach_dto(a, None)
}

fn build_approach_dto(a: &Approach, diff_against: Option<&Approach>) -> ApproachDto {
    let num = |v: f64, w: Option<f64>| match w {
        Some(d) if v.to_bits() == d.to_bits() => None,
        _ => Some(v),
    };
    let flag = |v: bool, w: Option<bool>| match w {
        Some(d) if v == d => None,
        _ => Some(v),
    };
    let comp = |target: Compensation| {
        if diff_against.is_some() {
            (a.compensation == target).then_some(true)
        } else {
            Some(a.compensation == target)
        }
    };
    ApproachDto {
        ramp_angle: num(a.ramp_angle, diff_against.map(|d| d.ramp_angle)),
        ramp_max_len: num(a.ramp_max_len, diff_against.map(|d| d.ramp_max_len)),
        ramp_to_depth: flag(a.ramp_to_depth, diff_against.map(|d| d.ramp_to_depth)),
        helix_min_radius: num(a.helix_min_radius, diff_against.map(|d| d.helix_min_radius)),
        helix_pitch: num(a.helix_pitch, diff_against.map(|d| d.helix_pitch)),
        helix_angle: num(a.helix_angle, diff_against.map(|d| d.helix_angle)),
        helix_cw: flag(a.helix_cw, diff_against.map(|d| d.helix_cw)),
        arc_radius: num(a.arc_radius, diff_against.map(|d| d.arc_radius)),
        arc_sweep: num(a.arc_sweep, diff_against.map(|d| d.arc_sweep)),
        plunge_height: num(a.plunge_height, diff_against.map(|d| d.plunge_height)),
        feed_start: feed_start_dto(a.feed_start),
        approach_distance: num(a.approach_distance, diff_against.map(|d| d.approach_distance)),
        ramp_feed: num(a.ramp_feed, diff_against.map(|d| d.ramp_feed)),
        plunge_feed: num(a.plunge_feed, diff_against.map(|d| d.plunge_feed)),
        retract_feed: a.retract_feed,
        lead_feed_pct: num(a.lead_feed_pct, diff_against.map(|d| d.lead_feed_pct)),
        max_engagement: num(a.max_engagement, diff_against.map(|d| d.max_engagement)),
        lead_out: a.lead_out.map(lead_dto),
        ext_in: num(a.ext_in, diff_against.map(|d| d.ext_in)),
        ext_out: num(a.ext_out, diff_against.map(|d| d.ext_out)),
        lead_height: num(a.lead_height, diff_against.map(|d| d.lead_height)),
        overlap: num(a.overlap, diff_against.map(|d| d.overlap)),
        level_exit_arc: flag(a.level_exit_arc, diff_against.map(|d| d.level_exit_arc)),
        axis_start: flag(a.axis_start, diff_against.map(|d| d.axis_start)),
        axis_tol: num(a.axis_tol, diff_against.map(|d| d.axis_tol)),
        arc_xy: flag(a.arc_xy, diff_against.map(|d| d.arc_xy)),
        predrilled: flag(a.predrilled, diff_against.map(|d| d.predrilled)),
        predrilled_only: flag(a.predrilled_only, diff_against.map(|d| d.predrilled_only)),
        control_comp: comp(Compensation::Control),
        wear_comp: comp(Compensation::Wear),
        start_point: None,
        exit_point: None,
        equal_steps: flag(a.equal_steps, diff_against.map(|d| d.equal_steps)),
        predrilled_point: a.typed_hole.map(|h| TypedHoleDto {
            x: h.x,
            y: h.y,
            diameter: h.diameter,
            bottom_z: h.bottom_z,
            hole_exists: h.exists,
        }),
    }
}

/// The op's approach from the file: the default with every stated field
/// laid over it (the runtime `center_cutting` stays the default `true`).
#[must_use]
pub fn approach_from_dto(d: Option<&ApproachDto>) -> Approach {
    let a = Approach::DEFAULT;
    let Some(d) = d else {
        return a;
    };
    Approach {
        ramp_angle: d.ramp_angle.unwrap_or(a.ramp_angle),
        ramp_max_len: d.ramp_max_len.unwrap_or(a.ramp_max_len),
        ramp_to_depth: d.ramp_to_depth.unwrap_or(a.ramp_to_depth),
        helix_min_radius: d.helix_min_radius.unwrap_or(a.helix_min_radius),
        helix_pitch: d.helix_pitch.unwrap_or(a.helix_pitch),
        helix_angle: d.helix_angle.unwrap_or(a.helix_angle),
        helix_cw: d.helix_cw.unwrap_or(a.helix_cw),
        arc_radius: d.arc_radius.unwrap_or(a.arc_radius),
        arc_sweep: d.arc_sweep.unwrap_or(a.arc_sweep),
        plunge_height: d.plunge_height.unwrap_or(a.plunge_height),
        feed_start: feed_start_of(d.feed_start),
        approach_distance: d.approach_distance.unwrap_or(a.approach_distance),
        ramp_feed: d.ramp_feed.unwrap_or(a.ramp_feed),
        plunge_feed: d.plunge_feed.unwrap_or(a.plunge_feed),
        retract_feed: d.retract_feed,
        lead_feed_pct: d.lead_feed_pct.unwrap_or(a.lead_feed_pct),
        max_engagement: d.max_engagement.unwrap_or(a.max_engagement),
        lead_out: d.lead_out.map(lead_of),
        ext_in: d.ext_in.unwrap_or(a.ext_in),
        ext_out: d.ext_out.unwrap_or(a.ext_out),
        lead_height: d.lead_height.unwrap_or(a.lead_height),
        overlap: d.overlap.unwrap_or(a.overlap),
        level_exit_arc: d.level_exit_arc.unwrap_or(a.level_exit_arc),
        axis_start: d.axis_start.unwrap_or(a.axis_start),
        axis_tol: d.axis_tol.unwrap_or(a.axis_tol),
        arc_xy: d.arc_xy.unwrap_or(a.arc_xy),
        predrilled: d.predrilled.unwrap_or(a.predrilled),
        predrilled_only: d.predrilled_only.unwrap_or(a.predrilled_only),
        compensation: if d.control_comp == Some(true) {
            Compensation::Control
        } else if d.wear_comp == Some(true) {
            Compensation::Wear
        } else {
            Compensation::Computer
        },
        equal_steps: d.equal_steps.unwrap_or(a.equal_steps),
        typed_hole: d.predrilled_point.map(|h| crate::links::TypedHole {
            x: h.x,
            y: h.y,
            diameter: h.diameter,
            bottom_z: h.bottom_z,
            exists: h.hole_exists,
        }),
        center_cutting: true,
        // #4739: runtime only - the generation lays the tool's corner over it.
        tool_corner: 0.0,
        // #4976: runtime only - the generation lays the tool's flute over it.
        tool_flute: f64::INFINITY,
        // #2004: runtime only - the generation lays the stock top over it.
        stock_top: None,
        // #4131: runtime only - generation sets this for a tilted frame.
        rapid_at_stock_cap: false,
        // #1559: runtime only - the generation lays the carried top over it.
        material_top: None,
        stay_down_closed: false,
    }
}
