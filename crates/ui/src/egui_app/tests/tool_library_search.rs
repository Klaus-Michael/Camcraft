//! #4335 (U9 of #3663): the tool list's one search box. In each source
//! (Document, My library, Catalog) it finds by one term, by two terms
//! (AND), by a diameter, shows the "no match" text for no match, and Esc
//! clears it; the count follows. The part number (#898) is matched too.
//! State keeps the rows and the hits: a still frame builds nothing, and a
//! changed tool or a changed text builds once. The search is view state:
//! it queues no command.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::tool_library_editor::{H, library_window};
use super::*;
use crate::egui_app::tool_library_dialog::components;
use crate::egui_app::tool_library_dialog::list::{self, NO_MATCH};
use crate::egui_app::tool_library_dialog::list_header::{PLACEHOLDER, SEARCH};
use crate::state::ToolSource;

// #7024: the Holder and Gauge cells of a Document row.
#[path = "tool_library_search/holder_cells.rs"]
mod holder_cells;

/// The window open on `source`, with no tool open in the editor.
fn open_on(source: ToolSource) -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Tools").click();
    h.run_steps(2);
    h.state_mut().state.close_tool_in_library();
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.source = source;
    }
    h.run_steps(3);
    h
}

/// Type `text` into the search box in place of what it holds.
fn search(h: &mut H, text: &str) {
    library_window(h).get_by_role_and_label(Role::TextInput, SEARCH).click();
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.run();
    library_window(h).get_by_role_and_label(Role::TextInput, SEARCH).type_text(text);
    h.run_steps(3);
}

/// Esc in the focused search box.
fn escape(h: &mut H) {
    library_window(h).get_by_role_and_label(Role::TextInput, SEARCH).click();
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

fn has(h: &H, label: &str) -> bool {
    library_window(h).query_all_by_label(label).next().is_some()
}

fn quiet(h: &H) {
    let st = &h.state().state;
    assert!(st.pending.is_empty(), "the search queues no command");
}

#[test]
fn the_search_box_has_its_name_and_placeholder_and_holds_between_sources() {
    let mut h = open_on(ToolSource::Catalog);
    let node = library_window(&h).get_by_role_and_label(Role::TextInput, SEARCH).accesskit_node().placeholder().map(str::to_owned);
    assert_eq!(node.as_deref(), Some(PLACEHOLDER));
    search(&mut h, "ball");
    super::tool_library_editor::click_window_button(&mut h, "Document");
    assert_eq!(h.state().state.tool_search, "ball", "one search for each source");
    quiet(&h);
}

#[test]
fn catalog_search_by_one_term_two_terms_a_diameter_no_match_and_esc() {
    let mut h = open_on(ToolSource::Catalog);
    let total = h.state_mut().state.tool_hits(ToolSource::Catalog, "").rows.len();
    assert!(has(&h, &list::count_text(total, total)), "the count shows all {total} tools");
    search(&mut h, "ball");
    assert!(has(&h, "BN-0600") && has(&h, "BN-1000") && !has(&h, "EM-0600-4FL"), "one term: the type");
    search(&mut h, "6 ball");
    assert!(has(&h, "BN-0600") && !has(&h, "BN-1000") && !has(&h, "EM-0600-4FL"), "two terms combine");
    search(&mut h, "Ø10");
    assert!(has(&h, "BN-1000") && !has(&h, "BN-0600"), "a diameter");
    search(&mut h, "no such tool");
    assert!(has(&h, NO_MATCH) && has(&h, &list::count_text(0, total)), "no match: the text and 0 of {total}");
    escape(&mut h);
    assert!(h.state().state.tool_search.is_empty(), "Esc clears the box");
    assert!(has(&h, "BN-0600") && has(&h, "EM-0600-4FL") && has(&h, &list::count_text(total, total)));
    quiet(&h);
}

#[test]
fn document_search_by_name_type_diameter_part_number_no_match_and_esc() {
    let mut h = open_on(ToolSource::Document);
    let Some(name) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    let mut tool = super::tool_library_editor::tool(&h, &name);
    // #898: a part number on the tool; the list reads it after the command.
    tool.catalog.part_number = Some("PN-4711-X".into());
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name: name.clone(), tool: tool.clone() });
    h.run_steps(3);
    let u = h.state().state.units();
    let d = list::compact(tool.diameter, u);
    let kind = crate::egui_app::browser_tree::kind_name(tool.kind);
    search(&mut h, &name.to_lowercase());
    assert!(has(&h, &name), "one term: the name");
    search(&mut h, &format!("{d} {kind}"));
    assert!(has(&h, &name), "two terms: the diameter {d} and the type {kind}");
    search(&mut h, "pn-4711");
    assert!(has(&h, &name), "the part number");
    search(&mut h, &format!("{name} 987.5"));
    assert!(has(&h, NO_MATCH) && !has(&h, &name), "a second term that does not match");
    escape(&mut h);
    assert!(has(&h, &name) && h.state().state.tool_search.is_empty(), "Esc clears the box");
    quiet(&h);
}

#[test]
fn my_library_search_by_name_two_terms_no_match_and_esc() {
    let mut h = open_on(ToolSource::Library);
    let lib = h.state_mut().state.component_library();
    let Some((name, kind)) = lib.all.first().map(|c| (c.component.name().to_owned(), components::kind_text(&c.component).to_lowercase())) else {
        panic!("the built-in component library is not empty");
    };
    let total = lib.all.len();
    assert!(has(&h, &components::count_text(total, total)), "the count shows all {total} components");
    let word = name.split_whitespace().next().unwrap_or_default().to_lowercase();
    search(&mut h, &word);
    assert!(has(&h, &name), "one term: the name");
    search(&mut h, &format!("{word} {kind}"));
    assert!(has(&h, &name), "two terms: the name and the kind");
    search(&mut h, "no such component");
    assert!(has(&h, &components::count_text(0, total)) && has(&h, "No component matches the filters."), "no match: 0 of {total}");
    escape(&mut h);
    assert!(has(&h, &name) && has(&h, &components::count_text(total, total)), "Esc clears the box");
    quiet(&h);
}

#[test]
fn a_still_frame_builds_no_hits_and_a_change_builds_once() {
    let mut h = open_on(ToolSource::Document);
    h.run_steps(2);
    let b = h.state().state.tool_list.builds();
    h.run_steps(3);
    assert_eq!(h.state().state.tool_list.builds(), b, "a still frame reads and builds nothing");
    h.state_mut().state.tool_search = "zz".into();
    h.run_steps(3);
    let b1 = h.state().state.tool_list.builds();
    assert_eq!((b1.reads, b1.hits), (b.reads, b.hits + 1), "a new text builds the hits once, without a read");
    let Some(name) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    let mut tool = super::tool_library_editor::tool(&h, &name);
    tool.diameter += 1.0;
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name, tool });
    h.run_steps(3);
    let b2 = h.state().state.tool_list.builds();
    assert!(b2.reads > b1.reads && b2.hits == b1.hits + 1, "a changed tool reads and builds once: {b1:?} -> {b2:?}");
    h.run_steps(3);
    assert_eq!(h.state().state.tool_list.builds(), b2, "and then holds");
}

/// #5960: the list is the SolidCraft kit's table; a click on the Name head
/// sorts the rows A to Z, a second Z to A, a third back to the listed
/// order. The order is view state: no command lands or queues.
#[test]
fn the_name_head_sorts_the_rows_and_lands_no_command() {
    let mut h = open_on(ToolSource::Document);
    let Some(seeded) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    // A second tool whose name sorts first.
    let tool = super::tool_library_editor::tool(&h, &seeded);
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: "AA-sort".into(), tool });
    h.run_steps(3);
    let listed = h.state().state.tool_names();
    assert!(listed.len() >= 2, "the document has two tools: {listed:?}");
    let done = h.state().state.history.done_len();
    let order = |h: &H| -> Vec<String> {
        let mut at: Vec<(f32, String)> = listed
            .iter()
            .map(|n| {
                let top = library_window(h).query_all_by_label(n).next().map_or(f32::MAX, |node| node.rect().top());
                (top, n.clone())
            })
            .collect();
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        at.into_iter().map(|(_, n)| n).collect()
    };
    let mut az = listed.clone();
    az.sort_by(|a, b| solidcraft_ui_kit::natural_cmp(a, b).then_with(|| a.cmp(b)));
    let za: Vec<String> = az.iter().rev().cloned().collect();
    let click_name = |h: &mut H| {
        let Some(head) = library_window(h).query_all_by_role_and_label(Role::Button, "Name").next() else {
            panic!("the Name head is a sort button");
        };
        head.click();
        h.run_steps(3);
    };
    let first = order(&h);
    click_name(&mut h);
    assert_eq!(order(&h), az, "one click: A to Z");
    click_name(&mut h);
    assert_eq!(order(&h), za, "two clicks: Z to A");
    click_name(&mut h);
    assert_eq!(order(&h), first, "three clicks: the listed order");
    assert_eq!(h.state().state.history.done_len(), done, "the sort lands no command");
    quiet(&h);
}

/// The name cell of the row `name` (the kit's row is a button named by
/// the tool too).
fn name_cell<'t>(h: &'t H, name: &'t str) -> egui_kittest::Node<'t> {
    library_window(h)
        .query_all_by_label(name)
        .find(|n| n.accesskit_node().role() != Role::Button)
        .unwrap_or_else(|| panic!("the row {name} has its name cell"))
}

/// The tool open in the window's editor, if any.
fn editing(h: &H) -> Option<String> {
    h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).map(|e| e.draft.name.clone())
}

/// #5960: the Document row's name is the kit's name cell. A click on it,
/// and Enter on it with the keyboard, open the tool in this window's
/// editor (#3893); that is view state, so no command lands.
#[test]
fn a_click_or_enter_on_a_document_row_name_opens_the_tool_in_the_editor() {
    let mut h = open_on(ToolSource::Document);
    let Some(name) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    let done = h.state().state.history.done_len();
    assert_eq!(editing(&h), None, "the list shows no editor");
    name_cell(&h, &name).click();
    h.run_steps(3);
    assert_eq!(editing(&h).as_deref(), Some(name.as_str()), "a click on the name opens {name}");
    h.state_mut().state.close_tool_in_library();
    h.run_steps(3);
    name_cell(&h, &name).focus();
    h.run_steps(2);
    h.input_mut().events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
    assert_eq!(editing(&h).as_deref(), Some(name.as_str()), "Enter on the focused name opens {name}");
    assert_eq!(h.state().state.history.done_len(), done, "opening the editor lands no command");
    quiet(&h);
}

/// #5960: the kit table's sideways area takes the vertical scroll target;
/// a row below the fold that takes the keyboard (as Tab gives it) still
/// scrolls into the list's view (`Table::reveal_row`).
#[test]
fn a_focused_row_below_the_fold_scrolls_into_view() {
    let mut h = open_on(ToolSource::Catalog);
    let hits = h.state_mut().state.tool_hits(ToolSource::Catalog, "");
    let Some(name) = hits.hits.last().and_then(|i| hits.rows.get(*i)).map(|r| r.name.clone()) else {
        panic!("the catalog lists tools");
    };
    let win = library_window(&h).rect();
    let before = name_cell(&h, &name).rect();
    assert!(!win.contains(before.center()), "the last row {name} starts below the fold: {before:?} in {win:?}");
    let Some(row) = library_window(&h).query_all_by_role_and_label(Role::Button, &name).next() else {
        panic!("the row {name} is the kit's row button");
    };
    row.focus();
    h.run_steps(4);
    assert!(library_window(&h).query_all_by_role_and_label(Role::Button, &name).next().is_some_and(|n| n.is_focused()), "the row has the keyboard");
    let after = name_cell(&h, &name).rect();
    assert!(win.contains(after.center()), "the focused row {name} scrolled into view: {after:?} in {win:?}");
    quiet(&h);
}

/// #6537: the Catalog Add button holds a catalog speed above the mounted
/// machine's spindle maximum (10000 rpm here) to it, with the feed scaled,
/// and the status line says so.
#[test]
fn the_catalog_add_button_holds_the_speed_to_the_machine_and_says_so() {
    const TOOL: &str = "EM-0300-2FL";
    let catalog_rpm = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map_or(0.0, |(_, t)| t.rpm);
    assert!(catalog_rpm > 10000.0, "the catalog tool starts above the limit: {catalog_rpm}");
    let mut h = open_on(ToolSource::Catalog);
    h.state_mut().state.pending.push_back(crate::state::CommandKind::LoadBuiltinMachine("Tormach 770MX (ML)".into()));
    h.state_mut().state.tool_search = TOOL.to_owned();
    h.run_steps(3);
    library_window(&h).get_by_role_and_label(Role::Button, crate::egui_app::tool_library_dialog::list::ADD).click();
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.status.contains("catalog speed 15000 rpm held to the") && !st.status.contains("will be held"), "{}", st.status);
    let tool = super::tool_library_editor::tool(&h, TOOL);
    assert_eq!((tool.rpm, tool.feed), (10000.0, 600.0));
}
