//! #8249 part 1, the property panel: Rotary Flow's one "Keep the cut
//! off the tool's tip" choice (Off / Tilt the tool / Shift the tool).
//! The choice reads the stored values, shows only the chosen method's
//! rows, and its drop-down never changes the program until a value of
//! the new method is set; a project with both (#7342) reads as needing
//! a fix with both rows open. Asserted structurally per
//! crates/ui/AGENTS.md (labels, values, the draft); no pixels.
//! Provenance: our own page law (the reporter's words on #8249); no
//! vendor material.

use super::*;
use camcraft_app::operation::OpParams;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::dialog_tests::page;
use super::super::off_tip::{
    Aside, BOTH_LINE, KEPT, Method, OFF_LINE, ROW, SHIFT_LINE, SHIFT_STAYS, TILT_LINE, TILT_STAYS, Values, pick, read,
    settle, shown,
};
use super::rotary_flow_page::opened_flow;

// #8075: each multi-axis page names the lean across the feed a side tilt.
#[path = "side_tilt_rows.rs"]
mod side_tilt_rows;

// #8249: the saved Flow ops whose NC the page must not change.
#[path = "off_tip_nc.rs"]
mod off_tip_nc;
// #8249: before/after screenshots (evidence, ignored).
#[path = "off_tip_shots.rs"]
mod off_tip_shots;
// #8249: the same choice on Rotary Guided.
#[path = "off_tip_guided.rs"]
mod off_tip_guided;

const fn v(lead: f64, lag: f64, shift: f64) -> Values {
    Values { lead, lag, shift }
}

/// The flow page with the draft's lead, lag and shift set.
pub(super) fn flow_with(lead: f64, lag: f64, shift: f64) -> State {
    let mut state = opened_flow();
    let OpParams::RotaryFlow { lead_deg, lag_deg, lateral_shift, .. } = &mut state.op_ui.params else {
        panic!("the opened op is a Rotary Flow");
    };
    (*lead_deg, *lag_deg, *lateral_shift) = (lead, lag, shift);
    state
}

/// The draft's (lead, lag, shift).
fn draft(h: &Harness<'static, State>) -> (f64, f64, f64) {
    match &h.state().op_ui.params {
        OpParams::RotaryFlow { lead_deg, lag_deg, lateral_shift, .. } => (*lead_deg, *lag_deg, *lateral_shift),
        _ => panic!("the draft is not a Rotary Flow"),
    }
}

fn shows(h: &Harness<'static, State>, text: &str) -> bool {
    h.query_by_label_contains(text).is_some()
}

fn has_row(h: &Harness<'static, State>, label: &str) -> bool {
    h.query_by_role_and_label(Role::Label, label).is_some()
}

/// The drop-down's shown words.
fn choice(h: &Harness<'static, State>) -> String {
    let n = h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some(ROW));
    n.value().unwrap_or_default()
}

/// Opens the drop-down and picks the row of `m`.
fn choose(h: &mut Harness<'static, State>, m: Method) {
    h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some(ROW)).click();
    h.run_steps(2);
    h.get_by_label(m.words()).click();
    h.run_steps(3);
}

#[test]
fn the_choice_reads_every_value_combination() {
    for (lead, lag, shift, want) in [
        (0.0, 0.0, 0.0, Method::Off),
        (5.0, 0.0, 0.0, Method::Tilt),
        (0.0, -3.0, 0.0, Method::Tilt),
        (-2.0, 4.0, 0.0, Method::Tilt),
        (0.0, 0.0, 1.5, Method::Shift),
        (0.0, 0.0, -0.5, Method::Shift),
        (5.0, 0.0, 1.0, Method::Both),
        (0.0, 2.0, -1.0, Method::Both),
    ] {
        assert_eq!(read(v(lead, lag, shift)), want, "lead {lead} lag {lag} shift {shift}");
    }
}

#[test]
fn an_open_pick_shows_until_both_are_set() {
    let none = Aside::default();
    assert_eq!(shown(v(5.0, 0.0, 0.0), &none), Method::Tilt, "no pick: the values speak");
    for p in [Method::Tilt, Method::Shift] {
        let a = Aside { pick: Some(p), ..Aside::default() };
        assert_eq!(shown(v(0.0, 0.0, 0.0), &a), p, "a pick opens its rows");
        assert_eq!(shown(v(5.0, 0.0, 0.0), &a), p, "a pick over the other method's values");
        assert_eq!(shown(v(5.0, 0.0, 1.0), &a), Method::Both, "both set needs a fix, pick or not");
    }
    let off = Aside { pick: Some(Method::Off), ..Aside::default() };
    assert_eq!(shown(v(0.0, 0.0, 2.0), &off), Method::Shift, "Off never hides a stored value");
}

#[test]
fn switching_the_method_writes_nothing_until_a_value_is_set() {
    // Shift -> Tilt: the shift stays; a lead set in the Tilt rows takes it out, kept aside.
    let (mut vals, mut a) = (v(0.0, 0.0, 1.5), Aside::default());
    pick(Method::Tilt, &mut vals, &mut a);
    assert_eq!((vals, a.pick), (v(0.0, 0.0, 1.5), Some(Method::Tilt)), "the pick writes nothing");
    vals.lead = 7.0;
    settle(Method::Tilt, &mut vals, &mut a);
    assert_eq!((vals, a.shift), (v(7.0, 0.0, 0.0), Some(1.5)), "the lead takes the shift out");
    // Tilt -> Shift, the same way round.
    let (mut vals, mut a) = (v(4.0, -2.0, 0.0), Aside::default());
    pick(Method::Shift, &mut vals, &mut a);
    assert_eq!(vals, v(4.0, -2.0, 0.0), "the pick writes nothing");
    vals.shift = 0.8;
    settle(Method::Shift, &mut vals, &mut a);
    assert_eq!((vals, a.tilt), (v(0.0, 0.0, 0.8), Some((4.0, -2.0))), "the shift takes the tilt out");
}

#[test]
fn settle_moves_nothing_unless_both_methods_hold_a_value() {
    let a0 = Aside::default();
    for (shown_as, vals) in [
        (Method::Tilt, v(0.0, 0.0, 1.0)), // the open pick, nothing typed yet
        (Method::Tilt, v(3.0, 0.0, 0.0)), // nothing to take out
        (Method::Shift, v(3.0, 0.0, 0.0)),
        (Method::Shift, v(0.0, 0.0, 1.0)),
        (Method::Off, v(3.0, 0.0, 1.0)),
        (Method::Both, v(3.0, 0.0, 1.0)), // the fix is the user's
    ] {
        let (mut after, mut a) = (vals, a0.clone());
        settle(shown_as, &mut after, &mut a);
        assert_eq!((after, &a), (vals, &a0), "{shown_as:?} {vals:?}");
    }
}

#[test]
fn off_clears_both_and_a_pick_after_it_brings_them_back() {
    let (mut vals, mut a) = (v(6.0, 1.0, 0.0), Aside::default());
    pick(Method::Off, &mut vals, &mut a);
    assert_eq!((vals, a.tilt, a.pick), (v(0.0, 0.0, 0.0), Some((6.0, 1.0)), None), "Off clears, keeps aside");
    pick(Method::Shift, &mut vals, &mut a);
    assert_eq!(vals, v(0.0, 0.0, 0.0), "no shift was turned off: none comes back");
    pick(Method::Tilt, &mut vals, &mut a);
    assert_eq!(vals, v(6.0, 1.0, 0.0), "Tilt after Off brings the tilt back, bit for bit");
    let (mut vals, mut a) = (v(0.0, 0.0, -2.5), Aside::default());
    pick(Method::Off, &mut vals, &mut a);
    assert_eq!(a.shift, Some(-2.5));
    pick(Method::Shift, &mut vals, &mut a);
    assert_eq!(vals, v(0.0, 0.0, -2.5), "Shift after Off brings the shift back");
    // A tilt kept aside by a shift does not come back over the shift.
    let (mut vals, mut a) = (v(0.0, 0.0, 1.0), Aside { tilt: Some((5.0, 0.0)), ..Aside::default() });
    pick(Method::Tilt, &mut vals, &mut a);
    assert_eq!(vals, v(0.0, 0.0, 1.0), "only from Off");
}

#[test]
fn a_pick_on_a_project_with_both_keeps_that_method_and_clears_the_other() {
    let (mut vals, mut a) = (v(5.0, 2.0, 1.0), Aside::default());
    pick(Method::Tilt, &mut vals, &mut a);
    assert_eq!((vals, a.shift), (v(5.0, 2.0, 0.0), Some(1.0)));
    let (mut vals, mut a) = (v(5.0, 2.0, 1.0), Aside::default());
    pick(Method::Shift, &mut vals, &mut a);
    assert_eq!((vals, a.tilt), (v(0.0, 0.0, 1.0), Some((5.0, 2.0))));
    let (mut vals, mut a) = (v(5.0, 2.0, 1.0), Aside::default());
    pick(Method::Both, &mut vals, &mut a);
    assert_eq!((vals, a), (v(5.0, 2.0, 1.0), Aside::default()), "Both is never a pick");
}

#[test]
fn the_page_shows_only_the_chosen_methods_rows_and_its_line() {
    for (lead, lag, shift, words, line, tilt, shifted) in [
        (0.0, 0.0, 0.0, "Off", OFF_LINE, false, false),
        (10.0, 0.0, 0.0, "Tilt the tool", TILT_LINE, true, false),
        (0.0, 5.0, 0.0, "Tilt the tool", TILT_LINE, true, false),
        (0.0, 0.0, 1.0, "Shift the tool", SHIFT_LINE, false, true),
        (10.0, 0.0, 1.0, "Both set - fix", BOTH_LINE, true, true),
    ] {
        let mut h = page(flow_with(lead, lag, shift));
        h.run();
        let case = format!("lead {lead} lag {lag} shift {shift}");
        assert_eq!(choice(&h), words, "{case}");
        assert!(shows(&h, line), "{case}: its line");
        for l in [OFF_LINE, TILT_LINE, SHIFT_LINE, BOTH_LINE].into_iter().filter(|l| *l != line) {
            assert!(!shows(&h, l), "{case}: one line only");
        }
        for label in ["Tool lead angle", "Side tilt angle", "Max tilt"] {
            assert_eq!(has_row(&h, label), tilt, "{case}: {label}");
        }
        assert_eq!(has_row(&h, "Lateral shift"), shifted, "{case}: Lateral shift");
        assert_eq!(draft(&h), (lead, lag, shift), "{case}: drawing writes nothing");
    }
}

#[test]
fn a_misclick_round_the_drop_down_leaves_the_program_as_it_was() {
    let mut h = page(flow_with(0.0, 0.0, 1.5));
    h.run();
    choose(&mut h, Method::Tilt);
    assert_eq!(draft(&h), (0.0, 0.0, 1.5), "Tilt writes nothing");
    assert_eq!(choice(&h), "Tilt the tool");
    assert!(has_row(&h, "Tool lead angle") && !has_row(&h, "Lateral shift"), "the Tilt rows open");
    assert!(shows(&h, SHIFT_STAYS), "the page says the shift still holds");
    choose(&mut h, Method::Shift);
    assert_eq!(draft(&h), (0.0, 0.0, 1.5));
    assert!(!shows(&h, SHIFT_STAYS) && !shows(&h, TILT_STAYS));
    choose(&mut h, Method::Off);
    assert_eq!(draft(&h), (0.0, 0.0, 0.0), "Off is the one pick that writes");
    assert!(shows(&h, OFF_LINE) && shows(&h, KEPT), "and says what it kept");
    choose(&mut h, Method::Shift);
    assert_eq!(draft(&h), (0.0, 0.0, 1.5), "picked again: the shift comes back");
    assert!(!shows(&h, KEPT));
}

#[test]
fn a_lead_typed_under_tilt_takes_the_shift_out_of_the_draft() {
    let mut h = page(flow_with(0.0, 0.0, 1.5));
    h.run();
    choose(&mut h, Method::Tilt);
    let spin = h.get_by_role_and_label(Role::SpinButton, "Tool lead angle");
    spin.click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by_role_and_label(Role::SpinButton, "Tool lead angle").type_text("8");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(draft(&h), (8.0, 0.0, 0.0), "the lead is set and the shift is out");
    assert_eq!(choice(&h), "Tilt the tool");
    assert!(!shows(&h, SHIFT_STAYS) && !shows(&h, BOTH_LINE), "never both");
    choose(&mut h, Method::Shift);
    assert_eq!(draft(&h), (8.0, 0.0, 0.0), "back to Shift: the lead holds until a shift is set");
    assert!(shows(&h, TILT_STAYS));
    // The shift the lead took out is still kept after that frame: Off,
    // then Shift, brings it back (the memory outlives the settle).
    choose(&mut h, Method::Off);
    assert_eq!(draft(&h), (0.0, 0.0, 0.0));
    choose(&mut h, Method::Shift);
    assert_eq!(draft(&h), (0.0, 0.0, 1.5), "the shift set aside by the lead comes back after Off");
}

#[test]
fn a_project_with_both_reads_as_needing_a_fix_and_a_pick_fixes_it() {
    let mut h = page(flow_with(10.0, 0.0, 1.0));
    h.run();
    assert_eq!(choice(&h), Method::Both.words());
    for label in ["Lateral shift", "Tool lead angle", "Side tilt angle"] {
        let row = h.get_by_role_and_label(Role::Label, label);
        assert!(!row.accesskit_node().is_disabled(), "{label} stays open so it can be cleared");
    }
    choose(&mut h, Method::Shift);
    assert_eq!(draft(&h), (0.0, 0.0, 1.0), "Shift keeps the shift and clears the tilt");
    assert_eq!(choice(&h), "Shift the tool");
    assert!(!shows(&h, BOTH_LINE));
}

#[test]
fn the_memory_of_one_operation_never_restores_into_another() {
    let mut h = page(flow_with(0.0, 0.0, 1.5));
    h.run();
    choose(&mut h, Method::Off);
    // The page moves to another operation with the same (zero) values.
    h.state_mut().op_ui.name = "Other".into();
    h.run_steps(2);
    choose(&mut h, Method::Shift);
    assert_eq!(draft(&h), (0.0, 0.0, 0.0), "Op's shift does not come back on Other");
    // A change from outside the page (an undo, MCP) starts fresh too.
    let mut h = page(flow_with(0.0, 0.0, 1.5));
    h.run();
    choose(&mut h, Method::Off);
    if let OpParams::RotaryFlow { lag_deg, .. } = &mut h.state_mut().op_ui.params {
        *lag_deg = 0.25;
    }
    h.run_steps(2);
    choose(&mut h, Method::Off);
    choose(&mut h, Method::Shift);
    assert_eq!(draft(&h).2, 0.0, "the shift kept before the outside edit is gone");
    // The same when the outside edit changes only the shift.
    let mut h = page(flow_with(5.0, 0.0, 0.0));
    h.run();
    choose(&mut h, Method::Off);
    if let OpParams::RotaryFlow { lateral_shift, .. } = &mut h.state_mut().op_ui.params {
        *lateral_shift = 0.75;
    }
    h.run_steps(2);
    choose(&mut h, Method::Off);
    choose(&mut h, Method::Tilt);
    assert_eq!(draft(&h), (0.0, 0.0, 0.0), "the tilt kept before the outside shift edit is gone");
}

#[test]
fn a_saved_flow_op_posts_the_same_program_after_its_page() {
    use off_tip_nc::{SAVED, opened, program};
    for ((case, lead, shift), round) in SAVED.into_iter().zip([
        [Method::Shift, Method::Off, Method::Tilt],
        [Method::Tilt, Method::Off, Method::Shift],
        [Method::Tilt, Method::Shift, Method::Off],
    ]) {
        let mut state = opened(lead, shift);
        let before = program(&state);
        assert!(before.lines().count() > 50, "{case}: a real program");
        state.pending.push_back(CommandKind::Select(Some("OP".into())));
        state.drain_actions();
        state.ui_target = UiTarget::Operation("OP".into());
        state.sync_ops_ui();
        state.op_tab = super::super::op_tabs::SEC_PASSES;
        let mut h = page(state);
        h.run();
        for m in round {
            choose(&mut h, m);
        }
        h.get_by_label("Apply").click();
        h.run();
        h.state_mut().drain_actions();
        assert_eq!(program(h.state()), before, "{case}: the program after the page");
    }
}
