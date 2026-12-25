//! The plasma profile's file mirror (#670): the op's parameters as
//! plain keys (blank options absent), and the cached path's plasma
//! record (kerf, torch spans, nesting) beside the moves - the additive
//! law of the comps / threads / probes keys: absent is none. The path
//! rules, action points and signal spans (#4583) and the lead plan
//! (#4586, `plasma_leads_dto`) follow the same law.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use super::*;

use super::plasma_leads_dto::{ContourLeadDto, LeadKeys, LeadStyleDto};
use super::plasma_rules_dto::{ActionPointDto, CornerRuleDto, EndRuleDto, LeadInRuleDto, SignalSpanDto, TorchDwellDto};
use crate::cl::{ContourRole, Move, PlasmaCut, TorchSpan};
use crate::operation::{PlasmaComp, PlasmaOp};
use crate::plasma::PathRules;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlasmaCompDto {
    Computer,
    Control,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PlasmaDto {
    pub clearance_z: HeightDto,
    pub top_z: HeightDto,
    pub bottom_z: HeightDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kerf: Option<f64>,
    pub comp: PlasmaCompDto,
    #[serde(default)]
    pub reversed: bool,
    pub lead_in: f64,
    pub lead_out: f64,
    pub small_hole_dia: f64,
    pub small_hole_feed: f64,
    pub overburn: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pierce_height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pierce_delay: Option<f64>,
    #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
    pub picks: PathPicksDto,
    /// #4583: lock the THC over each small hole.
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
    /// #4585: the holding tabs; absent is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<super::waterjet_dto::JetTabsDto>,
    /// #4586: the shape of each lead; absent is the arc.
    #[serde(default, skip_serializing_if = "LeadStyleDto::is_arc")]
    pub lead_in_style: LeadStyleDto,
    #[serde(default, skip_serializing_if = "LeadStyleDto::is_arc")]
    pub lead_out_style: LeadStyleDto,
    /// #4586: start each contour at an outside corner when one has room.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub corner_start: bool,
    /// #4586: start each contour off the plate edge, with no pierce.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edge_start: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contour_leads: Vec<ContourLeadDto>,
    /// #4586: the manual cut sequence, contour numbers from 1; absent
    /// is the automatic inner-first order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut_sequence: Vec<u32>,
    /// #1870: per-chain side and direction overrides for DXF sketch contours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chain_overrides: Vec<super::params::ChainOverrideDto>,
    /// #4584: absent = no corner loops, no overcut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_loops: Option<CornerLoopsDto>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub overcut: f64,
}

impl PlasmaDto {
    pub(super) fn from_op(p: &PlasmaOp) -> Self {
        let leads = LeadKeys::from_plan(&p.leads);
        PlasmaDto {
            clearance_z: p.clearance_z.into(),
            top_z: p.top_z.into(),
            bottom_z: p.bottom_z.into(),
            kerf: p.kerf,
            comp: match p.comp {
                PlasmaComp::Computer => PlasmaCompDto::Computer,
                PlasmaComp::Control => PlasmaCompDto::Control,
            },
            reversed: p.reversed,
            lead_in: p.lead_in,
            lead_out: p.lead_out,
            small_hole_dia: p.small_hole_dia,
            small_hole_feed: p.small_hole_feed,
            overburn: p.overburn,
            feed: p.feed,
            pierce_height: p.pierce_height,
            cut_height: p.cut_height,
            pierce_delay: p.pierce_delay,
            picks: PathPicksDto::from_picks(&p.picks),
            small_hole_thc_lock: p.rules.small_hole_thc_lock,
            corner_rule: p.rules.corner.as_ref().map(CornerRuleDto::from_rule),
            cut_end_rule: p.rules.cut_end.as_ref().map(EndRuleDto::from_rule),
            lead_in_rule: p.rules.lead_in.as_ref().map(LeadInRuleDto::from_rule),
            action_points: p.rules.actions.iter().map(ActionPointDto::from_point).collect(),
            tabs: p.tabs.as_ref().map(super::waterjet_dto::JetTabsDto::from_op),
            lead_in_style: leads.lead_in_style,
            lead_out_style: leads.lead_out_style,
            corner_start: leads.corner_start,
            edge_start: leads.edge_start,
            contour_leads: leads.contour_leads,
            cut_sequence: leads.cut_sequence,
            chain_overrides: p.chain_overrides.iter().map(super::params::ChainOverrideDto::from_op).collect(),
            corner_loops: p.finish.corner_loops.map(CornerLoopsDto::from_loops),
            overcut: p.finish.overcut,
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
        OpParams::PlasmaProfile(PlasmaOp {
            clearance_z: self.clearance_z.into(),
            top_z: self.top_z.into(),
            bottom_z: self.bottom_z.into(),
            kerf: self.kerf,
            comp: match self.comp {
                PlasmaCompDto::Computer => PlasmaComp::Computer,
                PlasmaCompDto::Control => PlasmaComp::Control,
            },
            reversed: self.reversed,
            lead_in: self.lead_in,
            lead_out: self.lead_out,
            small_hole_dia: self.small_hole_dia,
            small_hole_feed: self.small_hole_feed,
            overburn: self.overburn,
            feed: self.feed,
            pierce_height: self.pierce_height,
            cut_height: self.cut_height,
            pierce_delay: self.pierce_delay,
            picks: self.picks.to_picks(),
            rules: PathRules {
                small_hole_thc_lock: self.small_hole_thc_lock,
                corner: self.corner_rule.as_ref().map(CornerRuleDto::to_rule),
                cut_end: self.cut_end_rule.as_ref().map(EndRuleDto::to_rule),
                lead_in: self.lead_in_rule.as_ref().map(LeadInRuleDto::to_rule),
                actions: self.action_points.iter().map(ActionPointDto::to_point).collect(),
            },
            tabs: self.tabs.as_ref().map(super::waterjet_dto::JetTabsDto::to_op),
            leads: self.lead_keys().to_plan(),
            chain_overrides: self.chain_overrides.iter().map(super::params::ChainOverrideDto::to_op).collect(),
            finish: finish_of(self.corner_loops, self.overcut),
        })
    }
}

/// One cached torch span.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TorchSpanDto {
    pub contour: u32,
    /// `outer` / `inner` / `open`.
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    pub on: u64,
    pub off: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub small: Option<f64>,
    /// #4585: a stretch of a contour held by tabs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tabbed: bool,
}

/// The cached plasma record of a path.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PlasmaCutDto {
    pub kerf: f64,
    #[serde(default)]
    pub control_comp: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pierce_height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pierce_delay: Option<f64>,
    #[serde(default)]
    pub auto_feed: bool,
    #[serde(default)]
    pub reversed: bool,
    /// #4586: each cut starts off the plate edge (absent when off).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edge_start: bool,
    pub torches: Vec<TorchSpanDto>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signals: Vec<SignalSpanDto>,
    /// #5053: the torch dwells. Absent = none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dwells: Vec<TorchDwellDto>,
    /// #4587: the marks of a center punch path. Absent on a cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks: Option<MarkSetDto>,
}

/// The marks of a cached center punch path (#4587): the dwell in
/// seconds, the marking head's word (absent = the torch), and the
/// index of the rapid each mark follows.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MarkSetDto {
    pub dwell: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub head: bool,
    pub at: Vec<u64>,
}

impl PlasmaCutDto {
    pub(super) fn from_cut(p: &PlasmaCut) -> Self {
        PlasmaCutDto {
            kerf: p.kerf,
            control_comp: p.control_comp,
            pierce_height: p.pierce_height,
            cut_height: p.cut_height,
            pierce_delay: p.pierce_delay,
            auto_feed: p.auto_feed,
            reversed: p.reversed,
            edge_start: p.edge_start,
            torches: p
                .torches
                .iter()
                .map(|t| TorchSpanDto {
                    contour: t.contour,
                    role: t.role.word().to_ascii_lowercase(),
                    parent: t.parent,
                    on: t.on as u64,
                    off: t.off as u64,
                    small: t.small,
                    tabbed: t.tabbed,
                })
                .collect(),
            marks: p.marks.as_ref().map(|m| MarkSetDto {
                dwell: m.dwell,
                head: m.head,
                at: m.at.iter().map(|&i| i as u64).collect(),
            }),
            signals: p.signals.iter().map(SignalSpanDto::from_span).collect(),
            dwells: p.dwells.iter().map(TorchDwellDto::from_dwell).collect(),
        }
    }

    /// The record of a loaded path - or none when any span does not sit
    /// on the moves (the op then reads stale and re-generates; a torch
    /// record is never half-trusted).
    pub(super) fn load(&self, moves: &[Move]) -> Option<PlasmaCut> {
        let torches = self
            .torches
            .iter()
            .map(|t| {
                Some(TorchSpan {
                    contour: t.contour,
                    role: ContourRole::from_word(&t.role.to_ascii_uppercase())?,
                    parent: t.parent,
                    on: usize::try_from(t.on).ok()?,
                    off: usize::try_from(t.off).ok()?,
                    small: t.small,
                    tabbed: t.tabbed,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        // #4587: a mark index that does not fit is a record not trusted.
        let marks = match &self.marks {
            Some(m) => Some(crate::cl::MarkSet {
                dwell: m.dwell,
                head: m.head,
                at: m.at.iter().map(|&i| usize::try_from(i).ok()).collect::<Option<Vec<_>>>()?,
            }),
            None => None,
        };
        let cut = PlasmaCut {
            kerf: self.kerf,
            control_comp: self.control_comp,
            pierce_height: self.pierce_height,
            cut_height: self.cut_height,
            pierce_delay: self.pierce_delay,
            auto_feed: self.auto_feed,
            reversed: self.reversed,
            edge_start: self.edge_start,
            torches,
            marks,
            signals: {
                let mut v = self.signals.iter().map(SignalSpanDto::to_span).collect::<Option<Vec<_>>>()?;
                crate::cl::canonical_signals(&mut v);
                v
            },
            dwells: self.dwells.iter().map(TorchDwellDto::to_dwell).collect::<Option<Vec<_>>>()?,
        };
        cut.is_sane(moves).then_some(cut)
    }
}
