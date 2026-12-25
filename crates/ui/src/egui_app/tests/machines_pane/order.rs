//! The Machines list order (issue #5987): natural alphabetical order of the
//! machine name, display only.
//! Provenance: our own tests, specced from the issue; no HSMWorks material.
//!
//! Gate map (M4.4): covers ui::egui_app::machines_pane.

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use solidcraft_ui_kit::natural_cmp;

use super::{ShellUi, blank_harness, open_machines};

/// #5987: the list is in natural alphabetical order of the machine name:
/// case-insensitive, a run of digits by its value. #6570: the list orders by
/// the kit's `natural_cmp`, as the tool library does; this pins that it keeps
/// the order that the pane's own compare gave (the one difference: of two
/// equal values the shorter run stands first).
#[test]
fn natural_order_puts_770m_before_1100mx_and_ignores_case() {
    use std::cmp::Ordering::{Greater, Less};
    assert_eq!(natural_cmp("Tormach 440", "Tormach 770M"), Less);
    assert_eq!(natural_cmp("Tormach 770M", "Tormach 1100MX"), Less);
    assert_eq!(natural_cmp("Tormach 1500MX", "Tormach 1100MX"), Greater);
    assert_eq!(natural_cmp("fehlmann", "Haas"), Less);
    assert_eq!(natural_cmp("VMC 3-axis", "vmc 3-axis"), Less, "same name in another case: text order breaks the tie");
    assert_eq!(natural_cmp("vmc 3-axis", "VMC 3-axis2"), Less);
    assert_eq!(natural_cmp("T2", "T10"), Less);
    assert_eq!(natural_cmp("T007", "T8"), Less);
    assert_eq!(natural_cmp("T7", "T007"), Less, "equal values: the shorter run stands first");
    let mut names = ["Tormach 1100MX", "VMC 3-axis", "tormach 770M", "Fehlmann Picomax 55", "Tormach 440"];
    names.sort_by(|a, b| natural_cmp(a, b));
    assert_eq!(names, ["Fehlmann Picomax 55", "Tormach 440", "tormach 770M", "Tormach 1100MX", "VMC 3-axis"]);
}

/// #5987: the shown rows follow that order in every kind group, and
/// the list itself (its indices, which the selection holds) keeps load order.
#[test]
fn the_shown_rows_are_in_natural_order_in_every_kind_group() {
    let mut h = blank_harness();
    h.run_steps(10);
    open_machines(&mut h);
    let list = h.state().state.machines_pane.list.clone().expect("the catalogue was read");
    let loaded: Vec<String> = list.iter().map(|e| e.name.clone()).collect();
    let want: Vec<String> = camcraft_app::posting::MACHINES.iter().map(|(n, _)| (*n).to_owned()).collect();
    assert_eq!(loaded, want, "the sort is display only");
    let view = h.state().state.machines_pane.rows.view();
    let shown: usize = view.groups.iter().map(|g| g.rows.len()).sum();
    assert_eq!(shown, list.len(), "every machine shows once");
    for g in &view.groups {
        let names: Vec<&str> = g.rows.iter().filter_map(|r| list.get(r.index)).map(|e| e.name.as_str()).collect();
        for w in names.windows(2) {
            assert_ne!(natural_cmp(w[0], w[1]), std::cmp::Ordering::Greater, "{} before {} in group {}", w[0], w[1], g.slot);
        }
    }
    // What the frame draws: the kinds in their order, each kind's names in theirs.
    let mut last = f32::NEG_INFINITY;
    for r in view.groups.iter().flat_map(|g| &g.rows) {
        let top = h.get_by_label(&r.key).rect().top();
        assert!(top > last, "{} under the row before it", r.key);
        last = top;
    }
}

/// #6570: the table fits the narrow dock tab. The tab's own scroll bars are
/// solid ones; one of those in the table took width from its rows, and the
/// table then scrolled sideways.
#[test]
fn the_dock_table_does_not_scroll_sideways() {
    let mut h = blank_harness();
    h.run_steps(10);
    open_machines(&mut h);
    let name = |h: &Harness<'static, ShellUi>| h.get_by_role_and_label(egui::accesskit::Role::Button, "Name").rect();
    let before = name(&h);
    h.input_mut().events.push(egui::Event::PointerMoved(before.center() + egui::vec2(0.0, 60.0)));
    h.run_steps(2);
    for _ in 0..3 {
        h.input_mut().events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(-40.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Trackpad,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
    h.run_steps(10);
    assert_eq!(name(&h), before, "the heads stay");
}
