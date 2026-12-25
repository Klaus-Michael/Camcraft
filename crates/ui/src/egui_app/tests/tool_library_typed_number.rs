//! #8935: a number that is typed in one editor of the tool library never lands in
//! another one: not in the tool, the copy or the holder that takes the page
//! without a press, and not in the tool of another document tab. What was
//! typed is said when it is left behind.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::fields.
//! Provenance: our own structural tests over the AccessKit tree and the
//! document; no HSMWorks material involved.

use egui::accesskit::Role;

use super::super::tool_library_editor::{H, draft, library_window, open_in_window, tool};
use super::super::*;
use super::{TOOL, open_tool};
use crate::state::{CommandKind, ComponentAction};

/// The second tool, a copy of the first in every number.
const TWIN: &str = "Twin";
const NOT_A_NUMBER: &str = "Enter a finite number";
type Way = (&'static str, fn(&mut H));

fn status(h: &H) -> String {
    h.state().state.status.to_string()
}

fn command(h: &mut H, c: CommandKind) {
    h.state_mut().state.pending.push_back(c);
}

/// Both tools in the document, the twin in Properties, the first in the editor.
fn twins(unit: camcraft_app::units::Unit) -> H {
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1400.0)).build_ui_state(super::super::frame, ShellUi::seeded());
    h.run_steps(2);
    let same = tool(&h, TOOL);
    command(&mut h, CommandKind::AddTool { name: TWIN.into(), tool: same });
    command(&mut h, CommandKind::SetUnits(unit));
    h.run_steps(3);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Tool(TWIN.into()));
    h.run_steps(2);
    open_in_window(&mut h, TOOL);
    h
}

/// Type `text` in the field of the row `label`, and leave the keys there.
fn type_in(h: &mut H, label: &str, text: &str) {
    let at = {
        let win = library_window(h);
        let row = win.query_all_by_role_and_label(Role::Label, label).next().unwrap_or_else(|| panic!("the row {label}")).rect();
        let beside = |r: &egui::Rect| (r.center().y - row.center().y).abs() < 8.0 && r.left() > row.left();
        win.query_all_by_role(Role::SpinButton).map(|n| n.rect()).find(beside).unwrap_or_else(|| panic!("the field of {label}")).center()
    };
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.event(egui::Event::Text(text.into()));
    h.run_steps(2);
}

/// The user goes on: a press on the title row ends a field that has the keys.
fn press_beside(h: &mut H) {
    let at = library_window(h).rect().center_top() + egui::vec2(0.0, 12.0);
    h.drag_at(at);
    h.run_steps(2);
    h.drop_at(at);
    h.run_steps(3);
}

const WAYS: [Way; 4] = [
    ("Edit in tool library in Properties, by a screen reader", |h| h.get_by_label(crate::egui_app::tool_summary::EDIT_IN_LIBRARY).click_accesskit()),
    ("a door that opens the other tool", |h| h.state_mut().state.open_tool_in_library(TWIN)),
    ("DuplicateTool of an agent", |h| command(h, CommandKind::DuplicateTool(TOOL.into()))),
    ("the other tool, and back to the list", |h| {
        h.state_mut().state.open_tool_in_library(TWIN);
        h.run_steps(1);
        h.state_mut().state.close_tool_in_library();
    }),
];

#[test]
fn a_typed_number_never_lands_in_the_tool_that_takes_the_page() {
    use camcraft_app::units::Unit;
    for (unit, text) in [(Unit::Millimeters, "7.5"), (Unit::Inches, "0.31")] {
        for (way, go) in WAYS {
            let mut h = twins(unit);
            let before = tool(&h, TOOL);
            type_in(&mut h, "Diameter", text);
            go(&mut h);
            h.run_steps(3);
            assert_ne!(open_tool(&h).as_deref(), Some(TOOL), "{way}");
            assert!(status(&h).contains(&format!("{TOOL}: the number that was typed there was not applied")), "{way}: {}", status(&h));
            press_beside(&mut h);
            if open_tool(&h).is_some() {
                assert_eq!(draft(&mut h).diameter, before.diameter, "{way}, {unit:?}: the page of the other tool");
                assert!(h.state().state.unapplied_drafts().is_empty(), "{way}: nothing waits for Apply");
            }
            for name in h.state().state.tool_names() {
                assert_eq!(tool(&h, &name).diameter, before.diameter, "{way}: {name}");
            }
        }
    }
}

/// The text "abc" is refused where it was typed, and nowhere else.
#[test]
fn a_refusal_line_stays_with_its_tool() {
    let mut h = twins(camcraft_app::units::Unit::Millimeters);
    type_in(&mut h, "Diameter", "abc");
    press_beside(&mut h);
    assert!(h.query_all_by_label_contains(NOT_A_NUMBER).next().is_some(), "said on its tool");
    h.state_mut().state.open_tool_in_library(TWIN);
    h.run_steps(3);
    assert!(h.query_all_by_label_contains(NOT_A_NUMBER).next().is_none(), "nobody typed on {TWIN}");
}

/// A rename is the same tool: the number that is typed stays, and lands there.
#[test]
fn a_rename_keeps_the_number_that_is_typed() {
    let mut h = twins(camcraft_app::units::Unit::Millimeters);
    type_in(&mut h, "Diameter", "7.5");
    command(&mut h, CommandKind::RenameTool { from: TOOL.into(), to: "Renamed".into() });
    h.run_steps(3);
    press_beside(&mut h);
    assert_eq!((open_tool(&h).as_deref(), draft(&mut h).diameter), (Some("Renamed"), 7.5), "{}", status(&h));
}

/// Two tabs, each with a tool of the same numbers in the editor.
#[test]
fn a_typed_number_does_not_go_to_the_tool_of_another_tab() {
    for (label, text) in [("Diameter", "7.5"), ("Tool number", "77")] {
        let mut h = twins(camcraft_app::units::Unit::Millimeters);
        let (one, same) = (h.state().state.document_id(), tool(&h, TOOL));
        crate::actions::new_document(&mut h.state_mut().state);
        h.run_steps(3);
        let two = h.state().state.document_id();
        command(&mut h, CommandKind::AddTool { name: "In tab 2".into(), tool: same.clone() });
        h.run_steps(3);
        h.state_mut().state.open_tool_in_library("In tab 2");
        h.run_steps(3);
        crate::actions::activate_document(&mut h.state_mut().state, one);
        h.run_steps(3);
        type_in(&mut h, label, text);
        crate::actions::activate_document(&mut h.state_mut().state, two);
        h.run_steps(3);
        assert_eq!(open_tool(&h).as_deref(), Some("In tab 2"));
        press_beside(&mut h);
        assert_eq!((draft(&mut h).diameter, draft(&mut h).number), (same.diameter, 1), "{label}: {}", status(&h));
    }
}

/// Two holders of the document with the same numbers.
#[test]
fn a_typed_length_never_lands_in_the_holder_that_takes_the_page() {
    let mut h = twins(camcraft_app::units::Unit::Millimeters);
    let shipped = format!("{}holder:BT30 ER20", camcraft_app::component_library::BUILTIN_PREFIX);
    let ids: Vec<String> = (0..2)
        .map(|_| {
            h.state_mut().state.queue_component(ComponentAction::CopyAsUser { id: shipped.clone() });
            h.run_steps(3);
            h.state().state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()).map(|d| d.id.clone()).unwrap_or_else(|| panic!("the copy: {}", status(&h)))
        })
        .collect();
    let gauge = |h: &H| h.state().state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()).and_then(|d| d.shape).map(|s| s.gauge_len);
    crate::egui_app::tool_library_dialog::component_edit::open(&mut h.state_mut().state, &ids[0]);
    h.run_steps(3);
    let was = gauge(&h);
    type_in(&mut h, crate::egui_app::tool_library_dialog::holder_form::GAUGE, "77");
    crate::egui_app::tool_library_dialog::component_edit::open(&mut h.state_mut().state, &ids[1]);
    h.run_steps(3);
    press_beside(&mut h);
    assert_eq!(gauge(&h), was, "the second holder keeps its length: {}", status(&h));
    assert!(status(&h).contains("the number that was typed there was not applied"), "{}", status(&h));
}
