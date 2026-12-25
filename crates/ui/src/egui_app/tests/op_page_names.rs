//! #1119 slice 3: every input on every operation page tab has an
//! accessible name - the visible row label (`labelled_by`) or a
//! plain-English name. The walk retypes the draft through each kind of
//! the registry, as `every_registry_kind_gets_its_tab_bar` does, and
//! opens each tab the kind has. An input that a check box or a choice
//! hides is not reached here; its row names it through the same seam.
//! Provenance: our own accessibility law over the AccessKit tree.

use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

// #6888: the Auto row wiring walk, a sibling page walk. Declared here, not
// in the 400-line-plus `tests.rs`.
#[path = "auto_row_wiring.rs"]
mod auto_row_wiring;

fn is_input(role: Role) -> bool {
    matches!(role, Role::SpinButton | Role::TextInput | Role::MultilineTextInput | Role::ComboBox | Role::Slider)
}

/// The inputs of the Properties pane with no name, or with one label
/// named twice (a screen reader reads it twice), as "role on row", and
/// the number of inputs seen. The row is the nearest text left of the
/// input.
fn unnamed_in_properties(h: &Harness<'static, ShellUi>) -> (Vec<String>, usize) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let texts: Vec<(egui::Rect, String)> = pane
        .children_recursive()
        .filter(|n| n.accesskit_node().role() == Role::Label)
        .filter_map(|n| {
            let node = n.accesskit_node();
            let b = node.bounding_box()?;
            let r = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
            node.value().map(|v| (r, v.to_string()))
        })
        .collect();
    let (mut bad, mut seen) = (Vec::new(), 0);
    for n in pane.children_recursive() {
        let node = n.accesskit_node();
        if !is_input(node.role()) {
            continue;
        }
        seen += 1;
        let ids: Vec<_> = node.labelled_by().map(|l| l.id()).collect();
        let mut once = ids.clone();
        once.sort();
        once.dedup();
        let named = !ids.is_empty() || node.label().is_some_and(|l| !l.is_empty());
        if named && once.len() == ids.len() {
            continue;
        }
        let row = node.bounding_box().and_then(|b| {
            let (y, left) = ((b.y0 + b.y1) as f32 / 2.0, b.x0 as f32);
            texts
                .iter()
                .filter(|(r, _)| (r.center().y - y).abs() < 9.0 && r.right() <= left + 1.0)
                .min_by(|a, b| (left - a.0.right()).total_cmp(&(left - b.0.right())))
                .map(|(_, t)| t.clone())
        });
        let why = if named { "named twice by one label" } else { "no name" };
        bad.push(format!("{:?} on {:?}: {why}", node.role(), row.unwrap_or_default()));
    }
    (bad, seen)
}

#[test]
fn every_operation_page_tab_names_every_input() {
    let mut harness = shell_harness();
    harness.run();
    let secs = super::super::op_tabs::SECTIONS;
    let mut bad: Vec<String> = Vec::new();
    let mut seen = 0;
    for (ki, k) in camcraft_app::operation::KindInfo::ALL.iter().enumerate() {
        let cur = harness.state().state.op_ui.params.clone();
        let retyped = crate::operations::retype(&cur, ki);
        let kind = retyped.kind();
        if crate::op_groups::plan_b(kind) {
            continue; // #5502: every_input_of_the_six_groups_has_one_name
        }
        harness.state_mut().state.op_ui.params = retyped;
        for (si, sname) in secs.iter().enumerate() {
            if !super::super::op_tabs::has_section(kind, si) {
                continue;
            }
            harness.state_mut().state.op_tab = si;
            harness.run();
            let (b, s) = unnamed_in_properties(&harness);
            seen += s;
            bad.extend(b.into_iter().map(|b| format!("{} / {sname}: {b}", k.label)));
        }
    }
    assert!(seen > 500, "the walk reached only {seen} inputs");
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} operation page inputs have no single name:\n{}", bad.len(), bad.join("\n"));
}

/// #5502: the plan-B Contour page with all six groups open names every
/// input once (the walk above skips plan-B kinds).
#[test]
fn every_input_of_the_six_groups_has_one_name() {
    let mut harness = shell_harness();
    harness.run();
    let kind = harness.state().state.op_ui.params.kind();
    assert!(crate::op_groups::plan_b(kind), "the seed's operation is the Contour pilot");
    for (sec, _) in super::super::op_page::GROUPS {
        harness.state_mut().state.op_groups.set_open(kind, sec, true);
    }
    harness.run();
    harness.run();
    let (bad, seen) = unnamed_in_properties(&harness);
    assert!(seen > 20, "the walk reached only {seen} inputs");
    assert!(bad.is_empty(), "{} Contour inputs have no single name:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn the_rename_field_is_named_by_its_name_row() {
    // #1119: the rename field takes the "Name" line above it as its name.
    let mut harness = shell_harness();
    harness.run();
    // #5502: Rename is in the Contour page's more-menu.
    harness.get_by_label(super::super::op_page::MENU_NAME).click();
    harness.run();
    harness.get_by_label("Rename").click();
    harness.run();
    let pane = harness.get_by_role_and_label(Role::Pane, "Properties");
    let named = pane
        .children_recursive()
        .filter(|n| n.accesskit_node().role() == Role::TextInput)
        .filter(|n| n.accesskit_node().labelled_by().any(|l| l.value().is_some_and(|v| v == "Name")))
        .count();
    assert_eq!(named, 1, "one text field is named by the Name row");
}

/// #5962 slice 2: every tab of every operation page draws its fields last
/// in their rows, so each field fills the rest of the control column and no
/// row is kept at the old width (a row with controls after a field is
/// clipped on its first frame).
#[test]
fn no_operation_page_row_has_controls_after_a_field() {
    let mut harness = shell_harness();
    harness.run();
    let secs = super::super::op_tabs::SECTIONS;
    let mut bad: Vec<String> = Vec::new();
    let mut tabs = 0;
    for (ki, k) in camcraft_app::operation::KindInfo::ALL.iter().enumerate() {
        let cur = harness.state().state.op_ui.params.clone();
        let retyped = crate::operations::retype(&cur, ki);
        let kind = retyped.kind();
        harness.state_mut().state.op_ui.params = retyped;
        for (si, sname) in secs.iter().enumerate() {
            if !super::super::op_tabs::has_section(kind, si) {
                continue;
            }
            harness.state_mut().state.op_tab = si;
            harness.run();
            tabs += 1;
            let kept = super::super::layout::fill_book_len(&harness.ctx);
            if kept > 0 {
                bad.push(format!("{} / {sname}: {kept} row(s)", k.label));
            }
        }
    }
    assert!(tabs > 50, "the walk reached only {tabs} tabs");
    assert!(bad.is_empty(), "rows with controls after a field:\n{}", bad.join("\n"));
}
