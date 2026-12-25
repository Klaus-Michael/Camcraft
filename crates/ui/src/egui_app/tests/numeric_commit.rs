//! #4658: numeric text stays local until commit, including Facing's extension.
//! Provenance: our own keyboard and command-history tests over the shipping pages.

use super::super::dialog_tests::{face, opened, page};
use super::*;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;

const SPACING: &str = "Stepover (Y spacing)";
const EXTEND: &str = "Extend past open edges";

fn row<'a>(h: &'a Harness<'static, State>, label: &str, role: Role) -> egui_kittest::Node<'a> {
    let bounds = h.get_by_role_and_label(Role::Label, label).rect();
    h.query_all_by_role(role)
        .find(|n| (n.rect().center().y - bounds.center().y).abs() < 3.0)
        .expect("control on the labelled row")
}

fn spacing(st: &State) -> f64 {
    match st.op_ui.params {
        OpParams::Face { stepover, .. } => stepover,
        _ => panic!("Facing parameters"),
    }
}

fn live(st: &State) -> camcraft_app::schema::Operation {
    let entity = model::find_by_name(&st.world, "Op").expect("operation entity");
    model::operation_of(&st.world, &entity).expect("operation")
}

#[test]
fn numeric_text_keeps_each_key_and_commits_only_on_enter() {
    text_keeps_each_key(Unit::Millimeters, 1.5, "1.5 mm");
}

#[test]
fn inch_numeric_text_keeps_each_key_and_commits_only_on_enter() {
    text_keeps_each_key(Unit::Inches, 38.1, "1.5000 in");
}

fn text_keeps_each_key(unit: Unit, committed: f64, formatted: &str) {
    let mut state = opened(face());
    state.pending.push_back(CommandKind::SetUnits(unit));
    state.drain_actions();
    state.op_tab = super::super::op_tabs::SEC_PASSES;
    let mut h = page(state);
    h.run();
    row(&h, SPACING, Role::SpinButton).click();
    h.run();
    for (key, expected) in [("1", "1"), (".", "1."), ("5", "1.5")] {
        row(&h, SPACING, Role::SpinButton).type_text(key);
        h.run_steps(2);
        assert_eq!(row(&h, SPACING, Role::SpinButton).value().as_deref(), Some(expected));
        assert_eq!(spacing(h.state()), 3.0, "draft waits for numeric commit after {key:?}");
        assert!(matches!(live(h.state()).params, OpParams::Face { stepover: 3.0, .. }));
    }
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert!((spacing(h.state()) - committed).abs() < 1e-9);
    assert_eq!(row(&h, SPACING, Role::SpinButton).value().as_deref(), Some(formatted));
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    assert!(matches!(live(h.state()).params, OpParams::Face { stepover, .. } if (stepover - committed).abs() < 1e-9));
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(matches!(live(h.state()).params, OpParams::Face { stepover: 3.0, .. }));
}

#[test]
fn facing_extension_keeps_enabled_during_typing_and_undo_restores_distance() {
    let mut state = opened(face());
    state.op_tab = super::super::op_tabs::SEC_GEO;
    let mut h = page(state);
    h.run();
    h.get_by_label("Boundary").click();
    h.run_steps(2);
    row(&h, EXTEND, Role::CheckBox).click();
    h.run_steps(2);
    assert_eq!(h.state().op_ui.area.extension, 2.0);
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    assert_eq!(live(h.state()).area.extension, 2.0);
    row(&h, EXTEND, Role::SpinButton).click();
    h.run();
    for (key, text) in [("0", "0"), (".", "0."), ("5", "0.5")] {
        row(&h, EXTEND, Role::SpinButton).type_text(key);
        h.run_steps(2);
        assert_eq!(row(&h, EXTEND, Role::SpinButton).value().as_deref(), Some(text));
        assert_eq!(row(&h, EXTEND, Role::CheckBox).accesskit_node().toggled(), Some(Toggled::False));
        assert_eq!(h.state().op_ui.area.extension, 2.0, "typed text must not write the zero sentinel");
        assert_eq!(live(h.state()).area.extension, 2.0);
    }
    h.get_by_role_and_label(Role::Label, EXTEND).click();
    h.run_steps(2);
    assert_eq!(h.state().op_ui.area.extension, 0.5, "focus loss commits the distance to the draft");
    h.get_by_label("Apply").click();
    h.run_steps(2);
    h.state_mut().drain_actions();
    assert_eq!(live(h.state()).area.extension, 0.5, "focus loss and Apply commit the distance");
    assert_eq!(row(&h, EXTEND, Role::CheckBox).accesskit_node().toggled(), Some(Toggled::False));
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live(h.state()).area.extension, 2.0, "one undo restores only the previous distance");
}

#[test]
fn invalid_numeric_commit_names_refusal_and_keeps_previous_value() {
    for text in ["bad", "NaN", "inf"] {
        let mut state = opened(face());
        state.op_tab = super::super::op_tabs::SEC_PASSES;
        let mut h = page(state);
        h.run();
        row(&h, SPACING, Role::SpinButton).click();
        h.run();
        row(&h, SPACING, Role::SpinButton).type_text(text);
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(2);
        assert_eq!(spacing(h.state()), 3.0, "invalid {text:?} keeps the old draft");
        assert!(h.query_by_label("Enter a finite number; previous value kept.").is_some(), "named refusal for {text:?}");
        assert!(matches!(live(h.state()).params, OpParams::Face { stepover: 3.0, .. }));
    }
}

#[test]
fn plain_unit_feed_and_count_fields_wait_for_numeric_commit() {
    for kind in ["plain", "unit", "feed", "count"] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(300.0, 100.0))
            .build_ui_state(
                // egui_kittest 0.37 checks names: the row label names the field.
                move |ui, values: &mut (f64, i32)| {
                    let label = ui.label("Value").id;
                    crate::egui_app::layout::named_by(ui, label, |ui| match kind {
                        "plain" => super::super::fields::num_plain(ui, &mut values.0),
                        "unit" => super::super::fields::num_unit(ui, &mut values.0, "°"),
                        "feed" => super::super::fields::num_feed(ui, Unit::Millimeters, &mut values.0),
                        "count" => super::super::fields::int_range_row(ui, &mut values.1, 1..=9),
                        _ => unreachable!(),
                    })
                },
                (3.0, 3),
            );
        h.run();
        h.get_by_role(Role::SpinButton).click();
        h.run();
        h.get_by_role(Role::SpinButton).type_text("1");
        h.run_steps(2);
        assert_eq!(*h.state(), (3.0, 3), "{kind} waits for commit");
        h.key_press(Key::Enter);
        h.run_steps(2);
        assert_eq!(*h.state(), if kind == "count" { (3.0, 1) } else { (1.0, 3) });
    }
}

/// #6884: the number field is the one seam every page-side figure comes
/// through, and it refuses a typed non-finite number in each of its shapes -
/// the plain (unbounded) one included, which the fixture dialogs' angular
/// fields use. `"NaN".parse::<f64>()` is `Ok(NaN)`, so this refusal is what
/// keeps an unrotated fixture out of the document.
#[test]
fn a_non_finite_number_never_commits_from_any_field() {
    for kind in ["plain", "unit", "feed"] {
        for text in ["NaN", "inf", "-inf", "infinity"] {
            let mut h = Harness::builder()
                .with_size(Vec2::new(300.0, 100.0))
                .build_ui_state(
                    move |ui, value: &mut f64| {
                        let label = ui.label("Value").id;
                        crate::egui_app::layout::named_by(ui, label, |ui| match kind {
                            "plain" => super::super::fields::num_plain(ui, value),
                            "unit" => super::super::fields::num_unit(ui, value, "\u{b0}"),
                            "feed" => super::super::fields::num_feed(ui, Unit::Millimeters, value),
                            _ => unreachable!(),
                        })
                    },
                    3.0,
                );
            h.run();
            h.get_by_role(Role::SpinButton).click();
            h.run();
            h.get_by_role(Role::SpinButton).type_text(text);
            h.run_steps(2);
            h.key_press(Key::Enter);
            h.run_steps(2);
            assert_eq!(*h.state(), 3.0, "{kind} kept the old value after {text:?}");
            assert!(
                h.query_by_label("Enter a finite number; previous value kept.").is_some(),
                "{kind} names the refusal for {text:?}"
            );
        }
    }
}

#[test]
fn inch_text_edit_keeps_the_original_submicron_value_until_commit() {
    let original = 3.00001;
    let mut h = Harness::builder().with_size(Vec2::new(300.0, 100.0)).build_ui_state(
        |ui, value: &mut f64| super::super::fields::num(ui, Unit::Inches, value),
        original,
    );
    h.run();
    h.get_by_role(Role::SpinButton).click();
    h.run();
    h.get_by_role(Role::SpinButton).type_text("1");
    h.run_steps(2);
    assert_eq!(*h.state(), original, "typing must not round the untouched stored value");
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(*h.state(), 25.4);
}

#[test]
fn direct_apply_and_generate_commit_pending_numeric_text() {
    for action in ["Apply", "Generate"] {
        let mut state = opened(face());
        state.op_tab = super::super::op_tabs::SEC_PASSES;
        let mut h = page(state);
        h.run();
        row(&h, SPACING, Role::SpinButton).click();
        h.run();
        row(&h, SPACING, Role::SpinButton).type_text("1.5");
        h.run_steps(2);
        assert_eq!(spacing(h.state()), 3.0);
        h.get_by_label(action).click();
        h.run();
        h.state_mut().drain_actions();
        assert!(
            matches!(live(h.state()).params,
            OpParams::Face { stepover, .. } if stepover == 1.5),
            "{action} uses the pending text"
        );
        let st = h.state_mut();
        assert!(st.history.undo(&st.world));
        if action == "Generate" {
            let st = h.state_mut();
            assert!(st.history.undo(&st.world));
        }
        assert!(matches!(live(h.state()).params, OpParams::Face { stepover: 3.0, .. }));
    }
}

#[test]
fn earlier_draft_reader_sees_numeric_text_on_direct_click() {
    earlier_reader();
}

fn earlier_reader() {
    let mut h = Harness::builder().with_size(Vec2::new(300.0, 100.0)).build_ui_state(
        |ui, values: &mut (f64, f64)| {
            if ui.button("Read draft").clicked() {
                values.1 = values.0;
            }
            // egui_kittest 0.37 checks names: the row label names the field.
            let label = ui.label("Value").id;
            crate::egui_app::layout::named_by(ui, label, |ui| super::super::fields::num_plain(ui, &mut values.0));
        },
        (3.0, 3.0),
    );
    h.run();
    h.get_by_role(Role::SpinButton).click();
    h.run();
    h.get_by_role(Role::SpinButton).type_text("1.5");
    h.run_steps(2);
    assert_eq!(*h.state(), (3.0, 3.0));
    h.get_by_label("Read draft").click();
    h.run();
    assert_eq!(*h.state(), (1.5, 1.5));
}

#[test]
fn earlier_generate_reads_pending_numeric_text_with_same_pass_click() {
    let mut state = opened(face());
    state.op_tab = super::super::op_tabs::SEC_PASSES;
    let mut h = Harness::builder().with_size(Vec2::new(620.0, 1400.0)).build_ui_state(
        |ui, state: &mut State| {
            if ui.button("Earlier Generate").clicked() {
                crate::actions::generate_selected(state);
            }
            super::super::pages::properties(ui, state, &super::super::theme::current());
        },
        state,
    );
    h.run();
    row(&h, SPACING, Role::SpinButton).click();
    h.run();
    row(&h, SPACING, Role::SpinButton).type_text("1.5");
    h.run_steps(2);
    assert_eq!(spacing(h.state()), 3.0);
    let pos = h.get_by_label("Earlier Generate").rect().center();
    h.input_mut().events.push(egui::Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.step();
    h.state_mut().drain_actions();
    assert!(
        matches!(live(h.state()).params, OpParams::Face { stepover: 1.5, .. }),
        "earlier Generate uses the pending text"
    );
}

#[test]
fn direct_apply_commits_numeric_text_with_same_pass_click() {
    let mut state = opened(face());
    state.op_tab = super::super::op_tabs::SEC_PASSES;
    let mut h = page(state);
    h.run();
    row(&h, SPACING, Role::SpinButton).click();
    h.run();
    row(&h, SPACING, Role::SpinButton).type_text("1.5");
    h.run_steps(2);
    let pos = h.get_by_label("Apply").rect().center();
    h.input_mut().events.push(egui::Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.step();
    h.state_mut().drain_actions();
    assert!(
        matches!(live(h.state()).params, OpParams::Face { stepover: 1.5, .. }),
        "Apply uses text committed during its click"
    );
}

/// #4603: the kit field takes each key; Escape drops the typed text and
/// Enter commits a decimal comma (the kit's number parser).
#[test]
fn kit_field_escape_drops_text_and_enter_reads_a_decimal_comma() {
    for (leave, text, expected) in [(Key::Escape, "1.5", 3.0), (Key::Enter, "1,5", 1.5)] {
        let mut h = Harness::builder().with_size(Vec2::new(300.0, 100.0)).build_ui_state(
            |ui, value: &mut f64| {
                let label = ui.label("Value").id;
                crate::egui_app::layout::named_by(ui, label, |ui| super::super::fields::num_plain(ui, value));
            },
            3.0,
        );
        h.run();
        h.get_by_role_and_label(Role::SpinButton, "Value").click();
        h.run();
        h.get_by_role_and_label(Role::SpinButton, "Value").type_text(text);
        h.run_steps(2);
        assert_eq!(*h.state(), 3.0, "{text:?} waits for commit");
        h.key_press(leave);
        h.run_steps(2);
        assert_eq!(*h.state(), expected, "{leave:?} after {text:?}");
        assert!(h.query_by_label("Enter a finite number; previous value kept.").is_none());
    }
}

/// #5038: `drag_row` and `drag_sized_row` draw the kit field under the
/// seam's commit policy. A click in and out without typing (Tab, Enter,
/// Escape, a click away) keeps a value with more digits than the field
/// shows, and the field reports no change (no command would be queued).
fn drag_helper_keeps_an_untouched_value(sized: bool) {
    use crate::egui_app::fields::numeric::{Field, UNBOUNDED};
    use crate::egui_app::layout::{drag_row, drag_sized_row, prop_row};
    use super::untouched_fields::{LEAVES, click_in_and_out};
    const START: f64 = 14.644_660_940_672_624;
    for leave in LEAVES {
        let mut h = Harness::builder().with_size(Vec2::new(480.0, 200.0)).build_ui_state(
            move |ui, p: &mut (f64, usize)| {
                let _ = ui.button("Elsewhere");
                let field = Field { suffix: " %", max_decimals: Some(2), ..Field::new(0.1) };
                let r = prop_row(ui, "Optimal load", |ui| match sized {
                    true => drag_sized_row(ui, &mut p.0, UNBOUNDED, field),
                    false => drag_row(ui, &mut p.0, UNBOUNDED, field),
                });
                p.1 += usize::from(r.changed());
            },
            (START, 0),
        );
        h.run();
        click_in_and_out(&mut h, "Optimal load", 0, leave, "Elsewhere");
        assert_eq!(h.state().0.to_bits(), START.to_bits(), "sized {sized} {leave:?}: value");
        assert_eq!(h.state().1, 0, "sized {sized} {leave:?}: no change reported");
    }
}

#[test]
fn drag_row_keeps_an_untouched_value() {
    drag_helper_keeps_an_untouched_value(false);
}

#[test]
fn drag_sized_row_keeps_an_untouched_value() {
    drag_helper_keeps_an_untouched_value(true);
}
