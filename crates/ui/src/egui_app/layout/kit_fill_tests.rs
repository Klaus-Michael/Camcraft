//! #5962 slice 2: the seam's fields fill a kit row's control column, the
//! row runs left to right, and the other controls of a row keep their room.
//! Provenance: our own tests over the seam's kit row adapter.

use camcraft_app::units::Unit;
use egui::accesskit::Role;
use egui::{Rect, Vec2};
use egui_kittest::kittest::Queryable;

use crate::egui_app::fields;
use crate::egui_app::test_harness::Harness;

const PANE: Vec2 = Vec2::new(600.0, 200.0);

#[derive(Default)]
struct Form {
    value: f64,
    text: String,
    auto: bool,
    gone: bool,
    pane: Option<Rect>,
}

fn pane(h: &Harness<'_, Form>) -> Rect {
    h.state().pane.unwrap_or(Rect::NOTHING)
}

/// A field alone in a row fills the control column, a text row as well;
/// a field outside a kit row keeps its own width; a row with one field
/// keeps no entry. Typing in the kit text field still edits the text.
#[test]
fn a_lone_field_fills_the_control_column() {
    let mut h = Harness::builder().with_size(PANE).build_ui_state(
        |ui, f: &mut Form| {
            f.pane = Some(ui.max_rect());
            super::super::prop_row(ui, "Stepdown", |ui| fields::num(ui, Unit::Millimeters, &mut f.value));
            super::super::text_row(ui, "Vendor", &mut f.text, "kit_fill_vendor", 120.0);
            ui.horizontal(|ui| fields::num_named(ui, Unit::Millimeters, &mut f.value, "Loose"));
        },
        Form::default(),
    );
    h.run();
    let right = pane(&h).right();
    for name in ["Stepdown", "Vendor"] {
        let r = h.get_by_label(name).rect();
        assert!((r.right() - right).abs() <= 2.0, "{name} {r:?} reaches the column's end {right}");
        assert!(r.width() > super::super::CTRL_W * 2.0, "{name} {r:?} fills half of a 600-point row");
    }
    let loose = h.get_by_label("Loose").rect();
    assert!((loose.width() - super::super::CTRL_W).abs() <= 1.0, "outside a kit row the field keeps CTRL_W: {loose:?}");
    assert_eq!(super::book_len(&h.ctx), 0, "a row with one field keeps no entry");
    h.get_by_role_and_label(Role::TextInput, "Vendor").click();
    h.run();
    h.get_by_role_and_label(Role::TextInput, "Vendor").type_text("Acme");
    h.run();
    assert_eq!(h.state().text, "Acme", "the kit text field edits the row's text");
}

/// The row runs left to right in the order the page draws (the kit's and
/// the Tab order): a toggle drawn first sits left of its field, and the
/// field takes only the room left, inside the pane.
#[test]
fn controls_run_left_to_right_in_draw_order() {
    let mut h = Harness::builder().with_size(PANE).build_ui_state(
        |ui, f: &mut Form| {
            f.pane = Some(ui.max_rect());
            super::super::prop_row(ui, "Feed per tooth", |ui| {
                ui.checkbox(&mut f.auto, "Auto");
                fields::num(ui, Unit::Millimeters, &mut f.value);
            });
        },
        Form::default(),
    );
    // The field takes only the room left, from the first frame on.
    h.step();
    let first = h.get_by_label("Feed per tooth").rect();
    assert!(first.right() <= pane(&h).right() + 0.5, "on the first frame the field {first:?} stays in the pane");
    // A row that fitted asks for no frame more than a page without fields.
    let steps = h.run();
    let mut plain = Harness::builder().with_size(PANE).build_ui(|ui| {
        super::super::prop_row(ui, "Feed per tooth", |ui| ui.label("Auto"));
    });
    plain.step();
    assert_eq!(steps, plain.run(), "the fitted row repaints no more than a plain row");
    let toggle = h.get_by_role_and_label(Role::CheckBox, "Auto").rect();
    let field = h.get_by_label("Feed per tooth").rect();
    assert!(toggle.right() <= field.left(), "the toggle {toggle:?} sits left of the field {field:?}");
    assert!(field.right() <= pane(&h).right() + 0.5, "the field {field:?} stays in the pane");
}

/// A field drawn before another control keeps its own width from the next
/// frame on, so that control keeps its room, and the row settles (no
/// repaint each frame). The row's entry goes when the row is gone.
#[test]
fn a_field_before_another_control_leaves_it_its_room() {
    let mut h = Harness::builder().with_size(PANE).build_ui_state(
        |ui, f: &mut Form| {
            f.pane = Some(ui.max_rect());
            if !f.gone {
                super::super::prop_row(ui, "Clearance", |ui| {
                    fields::num(ui, Unit::Millimeters, &mut f.value);
                    let _ = ui.button("Pick");
                });
            }
            // The page's other rows stay (the book prunes when a row draws).
            super::super::prop_row(ui, "Retract", |ui| fields::num(ui, Unit::Millimeters, &mut f.value));
        },
        Form { gone: true, ..Form::default() },
    );
    h.run();
    // The row appears on a still screen: its first frame runs past the
    // column, so it must ask for the frame that puts it right. `run` also
    // fails when the row asks for a repaint on every frame.
    h.state_mut().gone = false;
    super::REPAINTS.with(|n| n.set(0));
    h.run();
    assert_eq!(super::REPAINTS.with(std::cell::Cell::get), 1, "the clipped row asks for the next frame, once");
    let field = h.get_by_label("Clearance").rect();
    let pick = h.get_by_role_and_label(Role::Button, "Pick").rect();
    assert!(pick.right() <= pane(&h).right() + 0.5, "the button {pick:?} stays in the pane");
    assert!(field.right() <= pick.left(), "the field {field:?} ends before the button {pick:?}");
    assert!((field.width() - super::super::CTRL_W).abs() <= 1.0, "the field keeps its own width: {field:?}");
    assert_eq!(super::book_len(&h.ctx), 1, "the row is kept as one with controls after its field");
    h.state_mut().gone = true;
    h.run();
    assert_eq!(super::book_len(&h.ctx), 0, "the entry of a row that is gone is dropped");
}

/// Two fields of one row (the first has a control after it) keep their
/// own width, and the button after them stays in the pane.
#[test]
fn several_fields_keep_their_own_width() {
    let mut h = Harness::builder().with_size(PANE).build_ui_state(
        |ui, f: &mut Form| {
            f.pane = Some(ui.max_rect());
            super::super::prop_row(ui, "Point", |ui| {
                fields::num_narrow(ui, Unit::Millimeters, &mut f.value);
                fields::num_narrow(ui, Unit::Millimeters, &mut f.value);
                let _ = ui.button("Pick");
            });
        },
        Form::default(),
    );
    h.run();
    let fields: Vec<Rect> = h.query_all_by_role(Role::SpinButton).map(|n| n.rect()).collect();
    let pick = h.get_by_role_and_label(Role::Button, "Pick").rect();
    assert_eq!(fields.len(), 2, "two number fields: {fields:?}");
    assert!((fields[0].width() - fields[1].width()).abs() <= 1.0, "equal widths: {fields:?}");
    assert!(fields[0].width() < super::super::CTRL_W, "the narrow fields keep their own width: {fields:?}");
    assert!(fields[1].right() <= pick.left() && pick.right() <= pane(&h).right() + 0.5, "{fields:?} {pick:?}");
}

/// A choice in a kit row keeps its options in the order given, left to
/// right (the order the radio pair showed on screen before #6302).
#[test]
fn a_choice_row_keeps_its_options_in_order() {
    let mut h = Harness::builder().with_size(PANE).build_ui_state(
        |ui, f: &mut Form| {
            let opts = [super::super::Seg::new(true, "Right hand"), super::super::Seg::new(false, "Left hand")];
            super::super::prop_row(ui, "Hand", |ui| super::super::kit_segments(ui, "Hand", &mut f.auto, &opts, super::super::Look::Fill));
        },
        Form::default(),
    );
    h.run();
    let first = h.get_by_role_and_label(Role::Button, "Right hand").rect();
    let second = h.get_by_role_and_label(Role::Button, "Left hand").rect();
    assert!(first.right() <= second.left() + 0.5, "Right hand {first:?} sits left of Left hand {second:?}");
}

/// A filled field after a toggle still takes a click, typing and Enter
/// (the Auto rows' shape): the toggle is turned off first, with the
/// pointer left on it, and the row has a hint.
#[test]
fn a_filled_field_after_a_toggle_takes_typing() {
    let mut h = Harness::builder().with_size(PANE).build_ui_state(
        |ui, f: &mut Form| {
            let mut v = (!f.auto).then_some(f.value);
            // #6888: the seed comes from the app's law, as every page's does.
            let seed = camcraft_app::operation::auto_seed(
                camcraft_app::operation::OpType::Drill,
                camcraft_app::operation::AutoField::BreakThrough,
                camcraft_app::operation::SeedInputs::new(),
            );
            super::super::auto_opt(ui, "Break-through", "Default", &mut v, "1 mm", seed, |ui, x| fields::num(ui, Unit::Millimeters, x));
            super::super::hint(ui, "how far a through hole runs past the part bottom");
            f.auto = v.is_none();
            f.value = v.unwrap_or(f.value);
        },
        Form { value: 1.0, auto: true, ..Form::default() },
    );
    h.run();
    h.get_by_role_and_label(Role::CheckBox, "Default").click();
    h.run_steps(2);
    assert!(!h.state().auto, "the toggle is off");
    h.get_by_role_and_label(Role::SpinButton, "Break-through").click();
    h.run();
    h.query_all_by(|n| n.is_focused()).next().expect("the clicked field has the focus").type_text("2.5");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().value, 2.5, "the typed value is committed on Enter");
}

/// A long read-out before a field (a height's echo) is cut in a narrow
/// pane, so the field keeps its narrowest width and the row stays in its
/// column.
#[test]
fn a_long_echo_before_a_field_leaves_the_field_its_room() {
    let mut h = Harness::builder().with_size(Vec2::new(260.0, 120.0)).build_ui_state(
        |ui, f: &mut Form| {
            f.pane = Some(ui.max_rect());
            super::super::prop_row(ui, "Offset", |ui| {
                super::super::readout_before_field(ui, "= Z 57.000 in G54, from the top of the stock");
                fields::num(ui, Unit::Millimeters, &mut f.value);
            });
        },
        Form::default(),
    );
    h.run();
    let field = h.get_by_role_and_label(Role::SpinButton, "Offset").rect();
    assert!(field.width() >= super::FIELD_MIN_W - 1.0, "the field keeps its narrowest width: {field:?}");
    assert!(field.right() <= pane(&h).right() + 0.5, "the row stays in its column: {field:?}");
    assert_eq!(super::book_len(&h.ctx), 0, "nothing follows the field");
}

/// Two fields with nothing after them: the second field is the control
/// after the first, so both keep their own width and the row stays in its
/// column.
#[test]
fn two_fields_without_a_control_keep_their_own_width() {
    let mut h = Harness::builder().with_size(PANE).build_ui_state(
        |ui, f: &mut Form| {
            f.pane = Some(ui.max_rect());
            super::super::prop_row(ui, "Corner", |ui| {
                fields::num(ui, Unit::Millimeters, &mut f.value);
                fields::num(ui, Unit::Millimeters, &mut f.value);
            });
        },
        Form::default(),
    );
    h.run();
    let fields: Vec<Rect> = h.query_all_by_role(Role::SpinButton).map(|n| n.rect()).collect();
    assert_eq!(fields.len(), 2, "two number fields: {fields:?}");
    for r in &fields {
        assert!((r.width() - super::super::CTRL_W).abs() <= 1.0, "each keeps CTRL_W: {fields:?}");
        assert!(r.right() <= pane(&h).right() + 0.5, "the row stays in its column: {fields:?}");
    }
    assert_eq!(super::book_len(&h.ctx), 1, "the row is kept");
}

/// A still frame takes no new row into the book (the only insert that
/// allocates), with a kept row and filling rows on screen; the open row
/// lives in a cell, not in egui's temp memory.
#[test]
fn a_still_frame_takes_no_new_row() {
    let mut h = Harness::builder().with_size(PANE).build_ui_state(
        |ui, f: &mut Form| {
            super::super::prop_row(ui, "Clearance", |ui| {
                fields::num(ui, Unit::Millimeters, &mut f.value);
                let _ = ui.button("Pick");
            });
            super::super::prop_row(ui, "Retract", |ui| fields::num(ui, Unit::Millimeters, &mut f.value));
            super::super::text_row(ui, "Vendor", &mut f.text, "kit_fill_still", 120.0);
        },
        Form::default(),
    );
    h.run();
    super::NEW_ROWS.with(|n| n.set(0));
    h.run_steps(5);
    assert_eq!(super::NEW_ROWS.with(std::cell::Cell::get), 0, "a still frame takes no new row");
    assert_eq!(super::book_len(&h.ctx), 1, "the kept row stays, nothing else is added");
    assert!(super::OPEN.with(std::cell::Cell::get).is_none(), "no row stays open after a frame");
}
