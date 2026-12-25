//! #6120: UI tests for the Tool Library's visible "New indexable mill…" path.
//! Verifies that the button is reachable in the Tool Library header, opens the
//! modal seeded with starter bodies and inserts, creates a normal tool in the
//! document without editing files, and refuses incomplete or incompatible seats
//! by name.

use camcraft_app::model;
use egui_kittest::kittest::Queryable;

use super::tool_library_components::{lib_dir, shell};
use super::tool_library_editor::{click_window_button, draft, library_window, tool};
use crate::egui_app::tool_library_dialog::indexable_mill;

#[test]
fn new_indexable_mill_button_creates_tool_in_document() {
    let dir = lib_dir("indexable-create");
    let mut h = shell(&dir);
    h.state_mut().state.open_tool_library();
    h.run_steps(2);

    // The "New indexable mill…" button is visible in the Tool Library window.
    click_window_button(&mut h, indexable_mill::OPEN);
    h.run_steps(2);

    // Draft is open and seeded with a built-in body and compatible insert.
    {
        let draft = h
            .state()
            .state
            .tool_library
            .as_ref()
            .and_then(|v| v.indexable_mill.as_ref())
            .expect("indexable mill modal is open");
        assert!(!draft.body_id.is_empty());
        assert!(draft.group_insert_id.is_some());
    }

    // Set a custom name and 4 seats, then click "Create indexable mill".
    {
        let draft = h
            .state_mut()
            .state
            .tool_library
            .as_mut()
            .and_then(|v| v.indexable_mill.as_mut())
            .expect("draft");
        draft.name = "MyIndexable25".into();
        draft.seat_count = 4;
    }
    h.run_steps(2);

    let create_btn = h.get_by_label(indexable_mill::CREATE);
    create_btn.click();
    h.run_steps(2);

    // The new tool appears in the document with 4 effective teeth and indexable facts.
    let world = &h.state().state.world;
    let entity =
        model::find_by_name(world, "MyIndexable25").expect("MyIndexable25 created in document");
    let tool = model::tool_of(world, &entity).expect("tool def");
    assert_eq!(tool.flutes, Some(4));
    assert!(tool.indexable.is_some(), "indexable facts recorded on tool");
    assert!(
        camcraft_app::tool_assembly::assembly_of(world, &entity).is_some(),
        "physical assembly recorded"
    );
    assert!(
        h.state()
            .state
            .tool_library
            .as_ref()
            .and_then(|v| v.indexable_mill.as_ref())
            .is_none(),
        "modal closes after creation"
    );
    let _ = library_window(&h);
}

#[test]
fn new_indexable_mill_refuses_incomplete_and_incompatible_seats() {
    let dir = lib_dir("indexable-refuse");
    let mut h = shell(&dir);
    h.state_mut().state.open_tool_library();
    h.state_mut().state.open_indexable_mill();
    h.step();

    // Unassigned insert (incomplete seat) shows refusal and commit fails by name.
    {
        let draft = h
            .state_mut()
            .state
            .tool_library
            .as_mut()
            .and_then(|v| v.indexable_mill.as_mut())
            .expect("draft");
        draft.group_insert_id = None;
    }
    h.step();
    let err = h
        .state_mut()
        .state
        .commit_indexable_mill()
        .expect_err("refuse unassigned seat");
    assert!(err.contains("incomplete"), "{err}");

    // Incompatible insert (SEHT 1204 on APMT 1135 body) is refused by name.
    {
        let draft = h
            .state_mut()
            .state
            .tool_library
            .as_mut()
            .and_then(|v| v.indexable_mill.as_mut())
            .expect("draft");
        draft.group_insert_id = Some("builtin:insert:SEHT120408".into());
    }
    h.step();
    let err = h
        .state_mut()
        .state
        .commit_indexable_mill()
        .expect_err("refuse incompatible insert");
    assert!(err.contains("does not fit"), "{err}");
}

/// #6302 (slice G4): the pickers are kit rows. The body picker shows the
/// body, a pointer pick of another insert writes the draft, and the rows
/// keep their labels.
#[test]
fn the_insert_picker_is_a_kit_dropdown_that_writes_the_draft() {
    use egui::accesskit::Role;
    let dir = lib_dir("indexable-g4");
    let mut h = shell(&dir);
    h.state_mut().state.open_tool_library();
    h.run_steps(2);
    click_window_button(&mut h, indexable_mill::OPEN);
    h.run_steps(2);
    let draft = |h: &super::tool_library_editor::H| {
        h.state().state.tool_library.as_ref().and_then(|v| v.indexable_mill.clone()).expect("the modal is open")
    };
    let first = draft(&h);
    // Choose "None (unassigned)" in the shared insert picker by pointer.
    h.get_by(|n| n.role() == Role::ComboBox && n.value().is_some_and(|v| v.starts_with("APMT"))).click();
    h.run_steps(2);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("None (unassigned)")).click();
    h.run_steps(2);
    let after = draft(&h);
    assert!(first.group_insert_id.is_some() && after.group_insert_id.is_none(), "the pick clears the shared insert");
}

/// #6302 (slice G4): every value of the modal's rows starts at one x: the
/// label column is one width for all rows, and no picker is wider than its
/// column (a wider one grew the modal and moved the later rows).
#[test]
fn the_value_fields_of_the_modal_start_at_one_x() {
    use egui::accesskit::Role;
    let dir = lib_dir("indexable-g4-x");
    let mut h = shell(&dir);
    h.state_mut().state.open_tool_library();
    h.run_steps(2);
    click_window_button(&mut h, indexable_mill::OPEN);
    h.run_steps(4);
    let x = |n: egui_kittest::Node<'_>| n.rect().min.x;
    let name = x(h.get_by_role_and_label(Role::TextInput, "Tool name"));
    let body = x(h.get_by(|n| n.role() == Role::ComboBox && n.value().is_some_and(|v| v.starts_with("Square"))));
    let seats = x(h.get_by(|n| n.role() == Role::SpinButton && n.value().is_some_and(|v| v.starts_with('3'))));
    let insert = x(h.get_by(|n| n.role() == Role::ComboBox && n.value().is_some_and(|v| v.starts_with("APMT"))));
    for (what, v) in [("Cutter body", body), ("Seat count", seats), ("Insert", insert)] {
        assert!((v - name).abs() < 0.5, "{what} starts at {v}, Tool name at {name}");
    }
}

fn draft_of(h: &super::tool_library_editor::H) -> crate::state::IndexableMillDraft {
    h.state().state.tool_library.as_ref().and_then(|v| v.indexable_mill.clone()).expect("the modal is open")
}

/// The words of the per-seat pickers, top to bottom.
fn seat_picks(h: &super::tool_library_editor::H) -> Vec<String> {
    use egui::accesskit::Role;
    let mut v: Vec<_> = h
        .query_all_by(|n| {
            n.role() == Role::ComboBox && n.value().is_some_and(|v| v.starts_with("Use group insert") || v.starts_with("Unassigned"))
        })
        .map(|n| (n.rect().min.y, n.value().unwrap_or_default()))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|(_, t)| t).collect()
}

/// #6302 (slice G4), through the real page: a typed seat count lands in
/// the draft and gives one per-seat picker for each seat; the tick shows
/// and hides them; a pointer pick on the second seat changes that seat
/// only.
#[test]
fn the_seat_count_the_tick_and_a_per_seat_pick_write_the_draft() {
    use egui::accesskit::Role;
    let dir = lib_dir("indexable-g4-seats");
    let mut h = shell(&dir);
    h.state_mut().state.open_tool_library();
    h.run_steps(2);
    click_window_button(&mut h, indexable_mill::OPEN);
    h.run_steps(3);
    assert_eq!(draft_of(&h).seat_count, 3);
    h.get_by(|n| n.role() == Role::SpinButton && n.value().is_some_and(|v| v.starts_with('3'))).click();
    h.run_steps(2);
    h.get_by(|n| n.role() == Role::SpinButton && n.value().is_some_and(|v| v.starts_with('3'))).type_text("4");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let d = draft_of(&h);
    assert_eq!(d.seat_count, 4, "the typed seat count lands in the draft");
    assert!(!d.show_overrides && d.overrides.is_empty());
    assert!(seat_picks(&h).is_empty(), "no per-seat pickers before the tick");

    h.get_by_role_and_label(Role::CheckBox, "Per-seat insert overrides").click();
    h.run_steps(3);
    assert!(draft_of(&h).show_overrides, "the tick lands in the draft");
    assert_eq!(seat_picks(&h), vec!["Use group insert"; 4], "one picker for each seat");

    // A pick on the second seat changes that seat only.
    {
        let mut c: Vec<_> = h
            .query_all_by(|n| n.role() == Role::ComboBox && n.value().is_some_and(|v| v.starts_with("Use group insert") || v.starts_with("Unassigned")))
            .collect();
        c.sort_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y));
        c.swap_remove(1).hover();
    }
    h.run_steps(2);
    {
        let mut c: Vec<_> = h
            .query_all_by(|n| n.role() == Role::ComboBox && n.value().is_some_and(|v| v.starts_with("Use group insert") || v.starts_with("Unassigned")))
            .collect();
        c.sort_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y));
        c.swap_remove(1).click();
    }
    h.run_steps(4);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("Unassigned (incomplete)")).click();
    h.run_steps(3);
    assert_eq!(seat_picks(&h), vec!["Use group insert", "Unassigned (incomplete)", "Use group insert", "Use group insert"]);
    let d = draft_of(&h);
    assert_eq!(d.overrides.len(), 1, "one seat is overridden: {:?}", d.overrides);
    assert_eq!(d.overrides[0].1, None, "the seat is left unassigned");
    assert!(d.overrides[0].0.ends_with('2'), "the second seat: {}", d.overrides[0].0);

    h.get_by_role_and_label(Role::CheckBox, "Per-seat insert overrides").click();
    h.run_steps(3);
    assert!(!draft_of(&h).show_overrides && seat_picks(&h).is_empty(), "the tick hides the pickers");
}

/// #6302 (slice G4): the seat count drags one seat for each pixel, as the
/// drag value it replaces (the kit field takes the step as an input).
#[test]
fn the_seat_count_drags_one_seat_for_each_pixel() {
    use egui::accesskit::Role;
    let dir = lib_dir("indexable-g4-drag");
    let mut h = shell(&dir);
    h.state_mut().state.open_tool_library();
    h.run_steps(2);
    click_window_button(&mut h, indexable_mill::OPEN);
    h.run_steps(3);
    let from = h.get_by(|n| n.role() == Role::SpinButton && n.value().is_some_and(|v| v.starts_with('3'))).rect().center();
    h.event(egui::Event::PointerMoved(from));
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
    for dx in [10.0, 20.0, 30.0, 40.0, 50.0, 60.0] {
        h.event(egui::Event::PointerMoved(from + egui::vec2(dx, 0.0)));
        h.run_steps(1);
    }
    let to = from + egui::vec2(60.0, 0.0);
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(2);
    let n = draft_of(&h).seat_count;
    assert!(n >= 20, "a drag of 60 px adds about 50 seats, up to the limit (3 -> {n}); a step of 0.1 adds about 5");
}

/// #8054: the report's case in the editor. A 50 mm diameter typed on a
/// mill made from the 25 mm body is refused on Apply with the reason; the
/// document's tool keeps its diameter, and the draft keeps the typed number.
#[test]
fn a_diameter_outside_the_body_range_is_refused_on_apply() {
    let dir = lib_dir("indexable-diameter");
    let mut h = shell(&dir);
    let name = make_mill_25(&mut h);
    let before = tool(&h, &name);
    assert_eq!(before.diameter, 25.0);
    draft(&mut h).diameter = 50.0;
    h.run_steps(2);
    click_window_button(&mut h, "Apply");
    assert_eq!(tool(&h, &name), before, "the refused edit changes nothing");
    let status = h.state().state.status.clone();
    assert!(status.starts_with("tool not updated: ") && status.contains("indexable cutter body"), "{status}");
    assert_eq!(draft(&mut h).diameter, 50.0, "the typed number stays in the draft");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The modal's default mill (the 25 mm shoulder body), open in the editor.
pub(super) fn make_mill_25(h: &mut super::tool_library_editor::H) -> String {
    h.state_mut().state.open_tool_library();
    h.run_steps(2);
    click_window_button(h, indexable_mill::OPEN);
    h.run_steps(2);
    h.get_by_label(indexable_mill::CREATE).click();
    h.run_steps(2);
    let name = h
        .state()
        .state
        .tool_names()
        .into_iter()
        .find(|n| tool(h, n).indexable.is_some())
        .expect("the indexable mill is in the document");
    h.state_mut().state.open_tool_in_library(&name);
    h.run_steps(3);
    name
}
