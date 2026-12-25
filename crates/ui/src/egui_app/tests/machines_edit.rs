//! The Machines pane's file editor through the real shell (issue #383):
//! a machine made from a template has its travels and coolant and
//! live-tool codes typed in and is saved to the user machines folder;
//! a refusal sits on its field and blocks the save; a shipped machine's
//! Save becomes Save As; a hand-written file keeps its unknown keys.
//! None of it touches the command queue or the history - editing a
//! machine FILE is a save with its own confirmation, not a document edit.
//! Provenance: our own tests, specced from the issue's "Done means" and
//! the egui_kittest vendored sources; no HSMWorks material involved.
//! Structural only: no golden PNG.
//!
//! Gate map (M4.4): covers ui::egui_app::machines_pane, ui::egui_app::machine_file_editor, app::machine::draft, app::machine::fields, app::machine::store.

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::machines_pane::{assert_no_commands, harness_with_user_dir, open_machines};
use super::*;
use crate::egui_app::machine_file_editor::Prompt;
use crate::egui_app::machines_pane::USE_FOR_SETUP;

/// A fresh, empty user machines folder for one test.
pub(super) fn user_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft_ui_machines_edit_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    d
}

pub(super) fn select_row(h: &mut Harness<'static, ShellUi>, name: &str) {
    let label = h
        .state()
        .state
        .machines_pane
        .list
        .as_ref()
        .and_then(|l| l.iter().find(|e| e.name == name))
        .map(super::super::machines_pane::row_label)
        .unwrap_or_else(|| panic!("the catalogue lists {name}"));
    h.get_by_label(&label).scroll_to_me();
    h.run_steps(10);
    h.get_by_label(&label).click();
    h.run_steps(2);
}

pub(super) fn press(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(4);
    h.get_by_label(label).click();
    h.run_steps(3);
}

/// Press one of the library's file actions ("Edit machine"; the ribbon has an "Edit" word too).
pub(super) fn act(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(3);
}

/// Pick `kind` in the library's "New..." menu: a blank file opens.
pub(super) fn new_blank(h: &mut Harness<'static, ShellUi>, kind: &str) {
    h.get_by_role_and_label(Role::ComboBox, "New...").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, kind).click();
    h.run_steps(3);
}

/// Replace a grid field's text the way a user does: click it, select
/// all, type.
pub(super) fn type_into(h: &mut Harness<'static, ShellUi>, field: &str, text: &str) {
    h.get_by_role_and_label(Role::TextInput, field).scroll_to_me();
    h.run_steps(6);
    h.get_by_role_and_label(Role::TextInput, field).click();
    h.run_steps(10);
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::COMMAND));
    h.input_mut().events.push(Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    h.run_steps(10);
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::NONE));
    h.get_by_role_and_label(Role::TextInput, field).type_text(text);
    h.run_steps(3);
}

pub(super) fn draft_at(h: &Harness<'static, ShellUi>, pointer: &str) -> Option<serde_json::Value> {
    h.state().state.machines_pane.editor.as_ref().and_then(|e| e.draft.value().pointer(pointer).cloned())
}

pub(super) fn prompt(h: &Harness<'static, ShellUi>) -> Option<Prompt> {
    h.state().state.machines_pane.editor.as_ref().and_then(|e| e.prompt.clone())
}

pub(super) fn read_json(p: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(p).expect("read back")).expect("json")
}

#[test]
fn a_template_machine_takes_new_travels_and_codes_and_saves_to_the_user_folder() {
    let dir = user_dir("template");
    let mut h = harness_with_user_dir(Some(dir.clone()));
    h.run_steps(10);
    open_machines(&mut h);
    select_row(&mut h, "Lathe");
    act(&mut h, "Duplicate");
    let model = h.state().state.machines_pane.editor.as_ref().map(|e| e.draft.model());
    assert_eq!(model.as_deref(), Some("TURNING CENTER 2-AXIS copy"));
    // Travels: the lathe's X turret is the first part under the bed.
    type_into(&mut h, "X travel max", "350");
    let x = "/kinematics/default/parts/0/parts/0";
    assert_eq!(draft_at(&h, &format!("{x}/travel/max")).and_then(|v| v.as_f64()), Some(350.0));
    type_into(&mut h, "Z travel min", "-700");
    assert_eq!(draft_at(&h, &format!("{x}/parts/0/travel/min")).and_then(|v| v.as_f64()), Some(-700.0));
    // Coolant code.
    type_into(&mut h, "Coolant Flood code", "M7");
    // Live-tool codes: one alone is refused on its field and blocks the save.
    type_into(&mut h, "Live tool C on", "M154");
    h.get_by_label("Validation: 1 refusal - save blocked");
    assert!(h.query_all_by_label_contains("live_tool: states 1 of the 4 words").count() >= 1);
    press(&mut h, "Save machine");
    assert_eq!(prompt(&h), None, "a blocked save asks nothing");
    for (f, c) in [("Live tool C off", "M155"), ("Live tool spindle on", "M133"), ("Live tool spindle off", "M135")] {
        type_into(&mut h, f, c);
    }
    h.get_by_label("Validation: passes");
    // Save on a never-saved copy is Save As, named from the model.
    press(&mut h, "Save machine");
    assert_eq!(prompt(&h), Some(Prompt::SaveAs));
    press(&mut h, "Write file");
    let path = dir.join("turning-center-2-axis-copy.mch");
    assert!(path.is_file(), "the machine was written to the user folder");
    let v = read_json(&path);
    assert_eq!(v.pointer(&format!("{x}/travel/max")).and_then(|v| v.as_f64()), Some(350.0));
    assert_eq!(v.pointer(&format!("{x}/parts/0/travel/min")).and_then(|v| v.as_f64()), Some(-700.0));
    let ts = "/kinematics/default/parts/0/parts/1/tool_station";
    assert_eq!(v.pointer(&format!("{ts}/coolants/0/mCode")).and_then(|v| v.as_str()), Some("M7"));
    assert_eq!(v.pointer(&format!("{ts}/live_tool/spindle_off")).and_then(|v| v.as_str()), Some("M135"));
    // The catalogue re-read lists it, selected; the editor says so.
    let st = &h.state().state.machines_pane;
    let sel = st.selected.and_then(|i| st.list.as_ref().and_then(|l| l.get(i)));
    assert_eq!(sel.map(|e| e.name.as_str()), Some("TURNING CENTER 2-AXIS copy"));
    assert!(sel.is_some_and(|e| e.is_valid()));
    h.get_by_label(&format!("Saved {}", path.display()));
    assert_no_commands(&h);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_backwards_travel_is_refused_on_its_field_and_nothing_is_written() {
    let dir = user_dir("refused");
    let mut h = harness_with_user_dir(Some(dir.clone()));
    h.run_steps(10);
    open_machines(&mut h);
    new_blank(&mut h, "Mill");
    type_into(&mut h, "X travel min", "100");
    type_into(&mut h, "X travel max", "50");
    h.get_by_label("Validation: 1 refusal - save blocked");
    // Shown under both ends of the stroke.
    assert_eq!(h.query_all_by_label("X travel: min 100 must be below max 50").count(), 2);
    press(&mut h, "Save machine");
    press(&mut h, "Save machine as...");
    assert_eq!(prompt(&h), None, "both saves are blocked");
    assert_eq!(std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0), 0, "nothing written");
    // Fixing the field unblocks it.
    type_into(&mut h, "X travel max", "150");
    h.get_by_label("Validation: passes");
    assert_no_commands(&h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// GUI-test finding on PR #478: a bare `M` in an M-code field passed
/// validation. It is refused under its field and blocks both saves.
#[test]
fn a_bare_m_code_is_refused_on_its_field_and_blocks_the_save() {
    let dir = user_dir("bare_m");
    let mut h = harness_with_user_dir(Some(dir.clone()));
    h.run_steps(10);
    open_machines(&mut h);
    select_row(&mut h, "Lathe");
    act(&mut h, "Duplicate");
    for (f, c) in [("Live tool C on", "M154"), ("Live tool C off", "M155"), ("Live tool spindle on", "M133"), ("Live tool spindle off", "M135")] {
        type_into(&mut h, f, c);
    }
    h.get_by_label("Validation: passes");
    type_into(&mut h, "Live tool C on", "M");
    h.get_by_label("Validation: 1 refusal - save blocked");
    h.get_by_label(r#"live_tool.c_axis_on: code "M" is not an M word like M8 (no number after M)"#);
    type_into(&mut h, "Coolant Flood code", "M");
    h.get_by_label("Validation: 2 refusals - save blocked");
    h.get_by_label(r#"coolant Flood: code "M" is not an M word like M8 (no number after M)"#);
    press(&mut h, "Save machine");
    press(&mut h, "Save machine as...");
    assert_eq!(prompt(&h), None, "both saves are blocked");
    assert_eq!(std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0), 0, "nothing written");
    type_into(&mut h, "Live tool C on", "M08");
    type_into(&mut h, "Coolant Flood code", "M7");
    h.get_by_label("Validation: passes");
    assert_no_commands(&h);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn editing_a_shipped_machine_saves_as_a_copy() {
    let dir = user_dir("shipped");
    let mut h = harness_with_user_dir(Some(dir.clone()));
    h.run_steps(10);
    open_machines(&mut h);
    select_row(&mut h, "VMC 3-axis");
    act(&mut h, "Edit machine");
    assert!(h.state().state.machines_pane.editor.as_ref().is_some_and(|e| e.draft.read_only));
    h.get_by_label("Shipped machine - read-only; Save As writes your own copy");
    press(&mut h, "Save machine");
    assert_eq!(prompt(&h), Some(Prompt::SaveAs), "Save on a shipped machine is Save As");
    assert_no_commands(&h);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hand_written_user_file_keeps_its_unknown_keys_through_an_edit_and_save() {
    let dir = user_dir("unknown");
    let path = dir.join("shop.mch");
    let text = r#"{
      "general": { "model": "SHOP MILL", "kind": "mill" },
      "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
        { "name": "X", "type": "linear", "travel": { "min": -100.0, "max": 100.0 } },
        { "name": "Y", "type": "linear" }, { "name": "Z", "type": "linear" }
      ] } },
      "x_shop_notes": { "probe": "OMP40" }
    }"#;
    std::fs::write(&path, text).expect("write");
    let mut h = harness_with_user_dir(Some(dir.clone()));
    h.run_steps(10);
    open_machines(&mut h);
    select_row(&mut h, "SHOP MILL");
    act(&mut h, "Edit machine");
    type_into(&mut h, "X travel max", "120");
    press(&mut h, "Save machine");
    assert_eq!(prompt(&h), Some(Prompt::Save(path.clone())), "Save over its own file asks first");
    assert_eq!(read_json(&path).pointer("/kinematics/default/parts/0/travel/max").and_then(|v| v.as_f64()), Some(100.0));
    press(&mut h, "Write file");
    let v = read_json(&path);
    assert_eq!(v.pointer("/kinematics/default/parts/0/travel/max").and_then(|v| v.as_f64()), Some(120.0));
    assert_eq!(v.pointer("/x_shop_notes/probe").and_then(|v| v.as_str()), Some("OMP40"), "unknown key kept");
    assert_no_commands(&h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Open a dropdown (a ComboBox showing `now`) and pick `to` (the
/// editor's Post field, #2374), with real pointer events like a user.
pub(super) fn pick_kind(h: &mut Harness<'static, ShellUi>, now: &str, to: &str) {
    // A dropdown below the pane's fold is scrolled into view first.
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(now)).scroll_to_me();
    h.run_steps(6);
    let combo = h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(now)).rect();
    super::machines_pane::click(h, combo.center());
    h.run_steps(10);
    // The library table can show the same word (a machine's Post column):
    // the entry to pick is the one in the popup, under the dropdown.
    let at = h
        .query_all_by_label(to)
        .map(|n| n.rect())
        .find(|r| r.min.y >= combo.max.y - 1.0 && r.center().x >= combo.min.x && r.center().x <= combo.max.x)
        .unwrap_or_else(|| panic!("no entry {to:?} under the dropdown"))
        .center();
    super::machines_pane::click(h, at);
    h.run_steps(3);
}

/// Issue #816, #6570: "New..." offers every kind, and a pick opens a blank
/// file of that kind; the menu waits while a file is open in the editor.
#[test]
fn the_new_menu_offers_every_kind_and_opens_a_blank_of_the_pick() {
    use crate::egui_app::machines_window::rows::GROUPS;
    let mut h = harness_with_user_dir(None);
    h.run_steps(10);
    open_machines(&mut h);
    for (kind, label) in GROUPS.into_iter().filter_map(|(k, l)| Some((k?, l))) {
        new_blank(&mut h, label);
        assert_eq!(draft_at(&h, "/general/kind").as_ref().and_then(|v| v.as_str()), Some(kind.word()));
        let menu = h.get_by_role_and_label(Role::ComboBox, "New...");
        assert!(menu.accesskit_node().is_disabled(), "no second draft over an open one");
        h.state_mut().state.machines_pane.editor = None;
        h.run_steps(3);
    }
    assert_no_commands(&h);
}

/// Issue #869: a blank mill's seeded Flood is removed, an Air M7 added
/// with its code, and the saved file reads back with Air M7 alone - the
/// added coolant is never dropped. A coolant added without its code is
/// refused by name and adds nothing.
#[test]
fn a_blank_mill_swaps_its_flood_for_air_m7_and_keeps_it_through_save_and_reload() {
    let dir = user_dir("air");
    let mut h = harness_with_user_dir(Some(dir.clone()));
    h.run_steps(10);
    open_machines(&mut h);
    new_blank(&mut h, "Mill");
    let list = "/kinematics/default/parts/0/parts/3/tool_station/coolants";
    assert_eq!(draft_at(&h, &format!("{list}/0/name")).and_then(|v| v.as_str().map(str::to_owned)).as_deref(), Some("Flood"));
    // A name alone is refused by name.
    type_into(&mut h, "New coolant", "Air");
    press(&mut h, "Add coolant");
    h.get_by_label("coolant Air: enter its M code (M7 air or mist, M8 flood) before adding it");
    assert_eq!(draft_at(&h, list).and_then(|v| v.as_array().map(Vec::len)), Some(1), "nothing added");
    type_into(&mut h, "New coolant code", "M7");
    press(&mut h, "Add coolant");
    press(&mut h, "Remove Coolant Flood");
    h.get_by_label("Validation: passes");
    press(&mut h, "Save machine");
    assert_eq!(prompt(&h), Some(Prompt::SaveAs));
    press(&mut h, "Write file");
    let path = dir.join("new-mill.mch");
    let text = std::fs::read_to_string(&path).expect("the machine was written");
    let m = camcraft_app::machine::parse_mch(&text).expect("the saved machine reads back");
    let coolants: Vec<(String, String)> = m.coolants.iter().map(|c| (c.name.clone(), c.m_code.clone())).collect();
    assert_eq!(coolants, [("Air".to_owned(), "M7".to_owned())], "{text}");
    assert_eq!(
        camcraft_app::operation::CoolantMode::machine_default(&m.coolants),
        camcraft_app::operation::CoolantMode::Air,
        "an Air-only machine starts its ops on Air"
    );
    assert_no_commands(&h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// #5546: the colour of the painted `label` and the fill under it.
pub(super) fn paint_of(h: &Harness<'static, ShellUi>, label: &str) -> (egui::Color32, egui::Color32) {
    let room = h.get_by_label(label).rect().expand(1.0);
    let (mut flat, mut todo): (Vec<egui::Shape>, Vec<_>) = (Vec::new(), h.output().shapes.iter().map(|s| s.shape.clone()).collect());
    while let Some(s) = todo.pop() {
        if let egui::Shape::Vec(v) = s { todo.extend(v) } else { flat.push(s) }
    }
    let text = flat.iter().find_map(|s| if let egui::Shape::Text(t) = s && t.galley.text() == label { Some(t) } else { None }).unwrap_or_else(|| panic!("{label} is not painted"));
    let at = text.visual_bounding_rect().center();
    let fill = |s: &egui::Shape| if let egui::Shape::Rect(r) = s && r.fill.a() > 0 && r.rect.contains(at) && room.contains_rect(r.rect) { Some(r.fill) } else { None };
    let under: Vec<_> = flat.iter().filter_map(fill).collect();
    assert_eq!(under.len(), 1, "one filled rect under {label}: {under:?}");
    let section = text.galley.job.sections.first().map_or(text.fallback_color, |s| s.format.color);
    (text.override_text_color.unwrap_or(if section == egui::Color32::PLACEHOLDER { text.fallback_color } else { section }), under[0])
}

/// #5546: enabled, the primary action reads 4.5:1 on its fill; disabled, it stays plain.
#[test]
fn the_primary_label_reads_at_the_body_tier_on_its_fill() {
    let mut h = harness_with_user_dir(None);
    h.run_steps(10);
    open_machines(&mut h);
    let lathe = h.state().state.machines_pane.list.as_ref().and_then(|l| l.iter().position(|e| e.name == "Lathe")).expect("listed");
    for (t, name) in [(theme::Tokens::DARK, "dark"), (theme::Tokens::LIGHT, "light")] {
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(name.to_owned()));
        h.state_mut().state.machines_pane.selected = Some(lathe);
        h.run_steps(4);
        assert!(theme::current() == t, "the frame is painted in the {name} theme");
        let (ink, fill) = paint_of(&h, USE_FOR_SETUP);
        let r = crate::egui_app::contrast::ratio(ink, fill);
        assert!(r >= crate::egui_app::contrast::BODY, "{name}: {ink:?} on {fill:?} reads {r:.2}:1");
        h.state_mut().state.machines_pane.selected = None;
        h.run_steps(4);
        let (off_ink, off_fill) = paint_of(&h, USE_FOR_SETUP);
        assert!(off_fill != fill && off_fill != t.accent && off_ink != theme::on_accent(&t), "{name}: disabled keeps the plain button");
    }
}

/// #5546: the button that starts a blank machine file reads 4.5:1 on its fill.
#[test]
fn the_new_label_reads_at_the_body_tier_on_its_fill() {
    let mut h = harness_with_user_dir(None);
    h.run_steps(10);
    open_machines(&mut h);
    for (t, name) in [(theme::Tokens::DARK, "dark"), (theme::Tokens::LIGHT, "light")] {
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(name.to_owned()));
        h.run_steps(4);
        assert!(theme::current() == t, "the frame is painted in the {name} theme");
        let (ink, fill) = paint_of(&h, "New...");
        let r = crate::egui_app::contrast::ratio(ink, fill);
        assert!(r >= crate::egui_app::contrast::BODY, "{name}: {ink:?} on {fill:?} reads {r:.2}:1");
    }
}
