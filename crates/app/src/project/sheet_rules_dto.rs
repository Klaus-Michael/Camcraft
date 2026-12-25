//! The path rules of the waterjet and laser profiles in the project file
//! (#5052): the same plain keys as the plasma profile's
//! (`plasma_rules_dto`), absent when off. The MCP params patch reads
//! the same keys.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use super::plasma_rules_dto::{ActionPointDto, CornerRuleDto, EndRuleDto, LeadInRuleDto};
use crate::sheet::rules::PathRules;

/// A rule set as its five file keys.
pub(super) struct RulesKeys {
    pub small_hole_thc_lock: bool,
    pub corner_rule: Option<CornerRuleDto>,
    pub cut_end_rule: Option<EndRuleDto>,
    pub lead_in_rule: Option<LeadInRuleDto>,
    pub action_points: Vec<ActionPointDto>,
}

impl RulesKeys {
    pub(super) fn of(r: &PathRules) -> Self {
        RulesKeys {
            small_hole_thc_lock: r.small_hole_thc_lock,
            corner_rule: r.corner.as_ref().map(CornerRuleDto::from_rule),
            cut_end_rule: r.cut_end.as_ref().map(EndRuleDto::from_rule),
            lead_in_rule: r.lead_in.as_ref().map(LeadInRuleDto::from_rule),
            action_points: r.actions.iter().map(ActionPointDto::from_point).collect(),
        }
    }
}

/// The rule set its five file keys state.
pub(super) fn rules_of(
    small_hole_thc_lock: bool,
    corner: Option<&CornerRuleDto>,
    cut_end: Option<&EndRuleDto>,
    lead_in: Option<&LeadInRuleDto>,
    actions: &[ActionPointDto],
) -> PathRules {
    PathRules {
        small_hole_thc_lock,
        corner: corner.map(CornerRuleDto::to_rule),
        cut_end: cut_end.map(EndRuleDto::to_rule),
        lead_in: lead_in.map(LeadInRuleDto::to_rule),
        actions: actions.iter().map(ActionPointDto::to_point).collect(),
    }
}
