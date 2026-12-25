//! #8249 part 1 on Rotary Guided: the same choice as Rotary Flow's, Tilt
//! held off with its reason (a line and the disabled entry's hover);
//! Shift opens the Lateral shift row and writes nothing; a project with
//! both reads Guided's own both-set line. Paths are absolute.

use crate::egui_app::dialog_tests::page;
use crate::egui_app::tests::rotary_guided_page::{opened_guided, painted_texts};
use crate::egui_app::tests::*;
use camcraft_app::operation::OpParams;
use egui::accesskit::Role;

#[test]
fn the_guided_choice_holds_tilt_off_and_shift_opens_its_row() {
    use crate::egui_app::off_tip::{BOTH_LINE, GUIDED_BOTH_LINE, GUIDED_NO_TILT, Method, ROW, SHIFT_LINE};
    use egui_kittest::kittest::NodeT;
    let mut h = page(opened_guided());
    h.run();
    let shown = |h: &Harness<'static, State>| {
        h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some(ROW)).value().unwrap_or_default()
    };
    assert_eq!(shown(&h), "Off");
    assert!(h.query_by_label_contains(GUIDED_NO_TILT).is_some(), "why Tilt is held off, without a hover");
    h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some(ROW)).click();
    h.run_steps(2);
    let tilt = h.get_by_label(Method::Tilt.words());
    assert!(tilt.accesskit_node().is_disabled(), "Tilt cannot be picked on Rotary Guided");
    // Its hover says why too (the line under the choice is one copy).
    let count = |h: &Harness<'static, State>| painted_texts(h).iter().filter(|t| t.contains(GUIDED_NO_TILT)).count();
    assert_eq!(count(&h), 1, "the line only, before the hover");
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(tilt.rect().center());
    h.run_steps(3);
    assert_eq!(count(&h), 2, "the disabled Tilt's hover names the reason");
    h.get_by_label(Method::Shift.words()).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Label, "Lateral shift");
    assert!(h.query_by_label_contains(SHIFT_LINE).is_some(), "the shift's line");
    let OpParams::RotaryGuided { lateral_shift, lead_deg, .. } = &h.state().op_ui.params else { panic!("guided") };
    assert_eq!((*lateral_shift, *lead_deg), (0.0, 0.0), "the pick writes nothing");
    // A lead stated by a project shows as Tilt, with the reason and the rows to clear it.
    let stated = |lead: f64, shift: f64| {
        let mut state = opened_guided();
        if let OpParams::RotaryGuided { lead_deg, lateral_shift, .. } = &mut state.op_ui.params {
            (*lead_deg, *lateral_shift) = (lead, shift);
        }
        let mut h = page(state);
        h.run();
        h
    };
    let h = stated(5.0, 0.0);
    assert_eq!(shown(&h), Method::Tilt.words());
    assert!(h.query_by_label_contains(GUIDED_NO_TILT).is_some(), "the reason line");
    assert!(h.query_by_label("Max tilt").is_none(), "no max tilt on this kind");
    // Both stated: the line names the one method Guided can keep.
    let h = stated(5.0, 1.0);
    assert!(h.query_by_label_contains(GUIDED_BOTH_LINE).is_some(), "Guided's both line");
    assert!(h.query_by_label_contains(BOTH_LINE).is_none(), "not Flow's");
}
