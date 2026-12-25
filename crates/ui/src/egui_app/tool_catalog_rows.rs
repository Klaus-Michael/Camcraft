//! The tool editor's catalog rows (#898): part number, vendor, coating,
//! helix angle, maximum ramp angle (#5447) and notes - label-left rows of the settings grid (#2014).
//! Draft fields only; Apply / Add carry them through `ChangeTool` /
//! `AddTool` like every other tool number, so one edit is one undo step
//! and a bad value is refused by name there.
//!
//! Provenance: our own widget over the tool model's catalog fields.

use egui::{TextEdit, Ui};

use crate::state::ToolUi;

use super::layout::{CTRL_W, name_by_row, prop_row, text_row};

/// The rows, in the Catalog group of the settings grid. #4336: without
/// the helix angle (`helix` false) where the caller draws [`helix_row`].
pub(super) fn catalog_rows(ui: &mut Ui, t: &mut ToolUi, helix: bool) {
    text_row(ui, "Part number", &mut t.part_number, "tool_part_number", CTRL_W * 1.3);
    text_row(ui, "Vendor", &mut t.vendor, "tool_vendor", CTRL_W * 1.3);
    text_row(ui, "Coating", &mut t.coating, "tool_coating", CTRL_W * 1.3);
    if helix {
        text_row(ui, "Helix angle (deg)", &mut t.helix_deg, "tool_helix", CTRL_W);
    }
    // #5447: the maker's steepest entry, which verify's ramp law reads.
    text_row(ui, RAMP, &mut t.max_ramp_deg, "tool_max_ramp", CTRL_W);
    prop_row(ui, "Notes", |ui| {
        let r = ui
            .add(TextEdit::multiline(&mut t.notes).id_salt("tool_notes").desired_width(CTRL_W * 1.3).desired_rows(2));
        name_by_row(ui, r)
    });
}

/// #4336: the helix angle as the tool library window's CUTTER group shows
/// it - "Helix angle", the unit after the field. Still text: a half-typed
/// number is refused by name at Apply, never dropped.
pub(super) fn helix_row(ui: &mut Ui, t: &mut ToolUi) {
    prop_row(ui, HELIX, |ui| {
        // Left to right (#5962): the field, then its unit.
        let r = ui.add(TextEdit::singleline(&mut t.helix_deg).id_salt("tool_helix").desired_width(CTRL_W - 30.0));
        ui.weak("deg");
        name_by_row(ui, r)
    });
}

/// The helix row's label on the Tool tab.
pub(crate) const HELIX: &str = "Helix angle";

/// The maximum ramp angle's row label (#5447).
pub(crate) const RAMP: &str = "Max ramp angle (deg)";

#[cfg(test)]
mod tests {
    use crate::state::ToolUi;

    #[test]
    fn the_draft_carries_the_facts_both_ways() {
        let mut d = ToolUi {
            part_number: "  P-1 ".into(),
            helix_deg: "38".into(),
            notes: "  ".into(),
            ..ToolUi::default()
        };
        let c = d.to_tool().catalog;
        assert_eq!(c.part_number.as_deref(), Some("P-1"));
        assert_eq!(c.helix_deg, Some(38.0));
        assert_eq!(c.notes, None);
        let back = ToolUi::from_tool("T", &d.to_tool(), true);
        assert_eq!((back.part_number.as_str(), back.helix_deg.as_str()), ("P-1", "38"));
        d.helix_deg = "3x".into();
        assert!(d.to_tool().catalog.refusal().is_some(), "half-typed helix is refused, not dropped");
    }

    #[test]
    fn the_draft_carries_the_ramp_limit_both_ways() {
        let mut d = ToolUi { max_ramp_deg: " 6.5 ".into(), ..ToolUi::default() };
        assert_eq!(d.to_tool().catalog.max_ramp_deg, Some(6.5));
        let back = ToolUi::from_tool("T", &d.to_tool(), true);
        assert_eq!(back.max_ramp_deg, "6.5");
        d.max_ramp_deg = "5x".into();
        assert!(d.to_tool().catalog.refusal().is_some(), "half-typed ramp angle is refused, not dropped");
        d.max_ramp_deg = "  ".into();
        assert_eq!(d.to_tool().catalog.max_ramp_deg, None, "blank is not stated");
    }
}
