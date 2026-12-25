//! Browser file-menu structural checks for #1431.
//! Provenance: our own tests over our own shell; no vendor material.
//! Gate map (M4.4): covers ui::egui_app::fixture_menu.

use super::*;

#[test]
fn browser_fixture_file_rows_are_disabled_with_reasons() {
    let _g = snapshot_guard();
    for browser in [true, false] {
        let mut h = shell_harness();
        h.state_mut().state.browser_build = browser;
        h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        h.run_steps(2);
        // #5952: the kit menu opens on a secondary click of the node.
        h.get_by_label("Browser: Fixtures").click_secondary();
        h.run_steps(3);
        for (label, reason) in [
            ("Import fixture…", crate::browser_files::NEEDS_PICKER),
            ("Save fixture to library…", crate::browser_files::NO_LIBRARY),
            ("Insert from library…", crate::browser_files::NO_LIBRARY),
        ] {
            let row = h.get_by_label(label);
            assert_eq!(row.accesskit_node().is_disabled(), browser, "{label}");
            let center = row.rect().center();
            if browser {
                h.ctx.all_styles_mut(|s| { s.interaction.tooltip_delay = 0.0; s.interaction.show_tooltips_only_when_still = false; });
                h.hover_at(center);
                h.run_steps(4);
                assert!(painted(&h).iter().any(|(t, _)| t == reason), "{label} explains its refusal");
                button_at(&mut h, egui::PointerButton::Primary, center, true);
                button_at(&mut h, egui::PointerButton::Primary, center, false);
                assert!(h.state().state.tree_menu.is_some(), "disabled row cannot choose a command");
            }
        }
        assert!(!h.get_by_label("Add built-in vise…").accesskit_node().is_disabled());
    }
}
