//! The waterjet profile's file mirror (#1883): the op's parameters as
//! plain keys (blank options absent, no tabs absent). Additive - no
//! older file names the kind, so absent keys never need a default.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use super::*;

use super::plasma_leads_dto::{ContourLeadDto, LeadKeys, LeadStyleDto};
use super::plasma_rules_dto::{ActionPointDto, CornerRuleDto, EndRuleDto, LeadInRuleDto};
use super::sheet_rules_dto::{rules_of, RulesKeys};

use crate::operation::{JetLead, JetSide, JetTabsOp, TabOverrideOp, WaterjetOp};
use crate::waterjet::AutoTabs;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JetLeadDto {
    Arc,
    Straight,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JetSideDto {
    Center,
    Left,
    Right,
}

/// Automatic tabs around a contour (#4585): `{"count": n}` or
/// `{"spacing": mm}`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TabAutoDto {
    Count(u32),
    Spacing(f64),
}

impl TabAutoDto {
    fn from_auto(a: AutoTabs) -> Self {
        match a {
            AutoTabs::Count(n) => TabAutoDto::Count(n),
            AutoTabs::Spacing(s) => TabAutoDto::Spacing(s),
        }
    }

    fn to_auto(self) -> AutoTabs {
        match self {
            TabAutoDto::Count(n) => AutoTabs::Count(n),
            TabAutoDto::Spacing(s) => AutoTabs::Spacing(s),
        }
    }
}

/// One contour's own automatic tabs (#4585): the closed contour nearest
/// `near`; an absent `auto` turns its automatic tabs off.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TabOverrideDto {
    pub near: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto: Option<TabAutoDto>,
}

/// The tabs of a plasma, laser or waterjet profile. The automatic tabs
/// and the overrides (#4585) are additive: absent is none, and a file
/// without them reads as it always did.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct JetTabsDto {
    #[serde(default)]
    pub count: u32,
    pub width: f64,
    #[serde(default)]
    pub at: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto: Option<TabAutoDto>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<TabOverrideDto>,
    /// The suppressed automatic tabs (#5169), one world X, Y each.
    /// Additive: absent is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suppress: Vec<[f64; 2]>,
    /// The start offset of the automatic tabs (#5318), mm along the cut.
    /// Additive: absent is 0, the laying of every older file.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub start_offset: f64,
}

impl JetTabsDto {
    pub(super) fn from_op(t: &JetTabsOp) -> Self {
        JetTabsDto {
            count: t.count,
            width: t.width,
            at: t.at.clone(),
            auto: t.auto.map(TabAutoDto::from_auto),
            overrides: t.overrides.iter().map(|o| TabOverrideDto { near: o.near, auto: o.auto.map(TabAutoDto::from_auto) }).collect(),
            suppress: t.suppress.clone(),
            start_offset: t.start_offset,
        }
    }

    pub(super) fn to_op(&self) -> JetTabsOp {
        JetTabsOp {
            count: self.count,
            width: self.width,
            at: self.at.clone(),
            auto: self.auto.map(TabAutoDto::to_auto),
            overrides: self.overrides.iter().map(|o| TabOverrideOp { near: o.near, auto: o.auto.map(TabAutoDto::to_auto) }).collect(),
            suppress: self.suppress.clone(),
            start_offset: self.start_offset,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WaterjetDto {
    pub clearance_z: HeightDto,
    pub top_z: HeightDto,
    pub bottom_z: HeightDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kerf: Option<f64>,
    #[serde(default)]
    pub control_comp: bool,
    #[serde(default)]
    pub reversed: bool,
    pub lead: JetLeadDto,
    pub lead_in: f64,
    pub lead_out: f64,
    pub open_side: JetSideDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<JetTabsDto>,
    pub feed: f64,
    pub pierce_time: f64,
    pub abrasive_delay: f64,
    /// #3047: absent = off, so older files load and save unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub use_recipe: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linearize: Option<f64>,
    #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
    pub picks: PathPicksDto,
    /// #4584: absent = no corner loops, no overcut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_loops: Option<CornerLoopsDto>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub overcut: f64,
    /// #5107: the lead plan, on the keys of the plasma profile; each
    /// absent is the cut of an earlier file.
    #[serde(default, skip_serializing_if = "LeadStyleDto::is_arc")]
    pub lead_in_style: LeadStyleDto,
    #[serde(default, skip_serializing_if = "LeadStyleDto::is_arc")]
    pub lead_out_style: LeadStyleDto,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub corner_start: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edge_start: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contour_leads: Vec<ContourLeadDto>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut_sequence: Vec<u32>,
    /// #5052: the path rules, the plasma profile's keys; absent = none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub small_hole_thc_lock: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_rule: Option<CornerRuleDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_end_rule: Option<EndRuleDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_in_rule: Option<LeadInRuleDto>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub action_points: Vec<ActionPointDto>,
}

impl WaterjetDto {
    pub(super) fn from_op(p: &WaterjetOp) -> Self {
        let leads = LeadKeys::from_plan(&p.leads);
        let RulesKeys { small_hole_thc_lock, corner_rule, cut_end_rule, lead_in_rule, action_points } = RulesKeys::of(&p.rules);
        WaterjetDto {
            clearance_z: p.clearance_z.into(),
            top_z: p.top_z.into(),
            bottom_z: p.bottom_z.into(),
            kerf: p.kerf,
            control_comp: p.control_comp,
            reversed: p.reversed,
            lead: match p.lead {
                JetLead::Arc => JetLeadDto::Arc,
                JetLead::Straight => JetLeadDto::Straight,
            },
            lead_in: p.lead_in,
            lead_out: p.lead_out,
            open_side: match p.open_side {
                JetSide::Center => JetSideDto::Center,
                JetSide::Left => JetSideDto::Left,
                JetSide::Right => JetSideDto::Right,
            },
            tabs: p.tabs.as_ref().map(JetTabsDto::from_op),
            feed: p.feed,
            pierce_time: p.pierce_time,
            abrasive_delay: p.abrasive_delay,
            use_recipe: p.use_recipe,
            linearize: p.linearize,
            picks: PathPicksDto::from_picks(&p.picks),
            corner_loops: p.finish.corner_loops.map(CornerLoopsDto::from_loops),
            overcut: p.finish.overcut,
            small_hole_thc_lock,
            corner_rule,
            cut_end_rule,
            lead_in_rule,
            action_points,
            lead_in_style: leads.lead_in_style,
            lead_out_style: leads.lead_out_style,
            corner_start: leads.corner_start,
            edge_start: leads.edge_start,
            contour_leads: leads.contour_leads,
            cut_sequence: leads.cut_sequence,
        }
    }

    fn lead_keys(&self) -> LeadKeys {
        LeadKeys {
            lead_in_style: self.lead_in_style,
            lead_out_style: self.lead_out_style,
            corner_start: self.corner_start,
            edge_start: self.edge_start,
            contour_leads: self.contour_leads.clone(),
            cut_sequence: self.cut_sequence.clone(),
        }
    }

    pub(super) fn to_params(&self) -> OpParams {
        OpParams::WaterjetProfile(WaterjetOp {
            clearance_z: self.clearance_z.into(),
            top_z: self.top_z.into(),
            bottom_z: self.bottom_z.into(),
            kerf: self.kerf,
            control_comp: self.control_comp,
            reversed: self.reversed,
            lead: match self.lead {
                JetLeadDto::Arc => JetLead::Arc,
                JetLeadDto::Straight => JetLead::Straight,
            },
            lead_in: self.lead_in,
            lead_out: self.lead_out,
            open_side: match self.open_side {
                JetSideDto::Center => JetSide::Center,
                JetSideDto::Left => JetSide::Left,
                JetSideDto::Right => JetSide::Right,
            },
            tabs: self.tabs.as_ref().map(JetTabsDto::to_op),
            feed: self.feed,
            pierce_time: self.pierce_time,
            abrasive_delay: self.abrasive_delay,
            use_recipe: self.use_recipe,
            linearize: self.linearize,
            picks: self.picks.to_picks(),
            finish: finish_of(self.corner_loops, self.overcut),
            leads: self.lead_keys().to_plan(),
            rules: rules_of(
                self.small_hole_thc_lock,
                self.corner_rule.as_ref(),
                self.cut_end_rule.as_ref(),
                self.lead_in_rule.as_ref(),
                &self.action_points,
            ),
        })
    }
}
