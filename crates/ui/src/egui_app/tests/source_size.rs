//! Source-size limits for the modules named in PR #4840's review.
//! Gate map: covers ui::state, ui::egui_app, ui::egui_app::shell,
//! ui::egui_app::shell_window::frame and ui::egui_app::tests.
//! Provenance: our own regression contract for the repository's 400-line law.

#[test]
fn reviewed_ui_modules_do_not_grow_past_their_existing_budgets() {
    // These modules predate the 400-line law. A change must extract a domain
    // instead of adding to them. Each new domain module must fit 400 lines.
    let existing = [
        ("state.rs", include_str!("../../state.rs"), 2_842),
        ("shell.rs", include_str!("../shell.rs"), 1_230),
        ("mod.rs", include_str!("../mod.rs"), 418),
        ("tests.rs", include_str!("../tests.rs"), 5_524),
        ("frame.rs", include_str!("../shell_window/frame.rs"), 440),
    ];
    for (name, source, limit) in existing {
        assert!(source.lines().count() <= limit, "{name} grew past {limit} lines");
    }
    let extracted = [
        ("state_viewport_pick.rs", include_str!("../../state_viewport_pick.rs")),
        ("shell/simulation.rs", include_str!("../shell/simulation.rs")),
        ("entry.rs", include_str!("../entry.rs")),
        ("gpu_meshes.rs", include_str!("gpu_meshes.rs")),
        ("frame/events.rs", include_str!("../shell_window/frame/events.rs")),
        ("mill2d_page.rs", include_str!("../mill2d_page.rs")),
        ("mill2d_pocket_page.rs", include_str!("../mill2d_pocket_page.rs")),
        ("source_size.rs", include_str!("source_size.rs")),
        ("playback_card.rs", include_str!("../playback_card.rs")),
        ("playback_card/timeline.rs", include_str!("../playback_card/timeline.rs")),
        ("playback_card/glyphs.rs", include_str!("../playback_card/glyphs.rs")),
        ("playback_card/tools.rs", include_str!("../playback_card/tools.rs")),
        ("playback_card/hover.rs", include_str!("../playback_card/hover.rs")),
        ("tests/playback_card.rs", include_str!("playback_card.rs")),
        ("tests/playback_card/keys.rs", include_str!("playback_card/keys.rs")),
        ("tests/playback_card/bare.rs", include_str!("playback_card/bare.rs")),
        ("tests/playback_card/hover.rs", include_str!("playback_card/hover.rs")),
        ("tests/playback_card/tools.rs", include_str!("playback_card/tools.rs")),
        ("trace/eye.rs", include_str!("../../trace/eye.rs")),
        ("trace/eye/pending.rs", include_str!("../../trace/eye/pending.rs")),
        ("trace/turn.rs", include_str!("../../trace/turn.rs")),
        ("op_groups.rs", include_str!("../../op_groups.rs")),
        ("heights_row.rs", include_str!("../heights_row.rs")),
        ("op_page.rs", include_str!("../op_page.rs")),
        ("op_page/plan_b.rs", include_str!("../op_page/plan_b.rs")),
        ("op_page/band.rs", include_str!("../op_page/band.rs")),
        ("op_page/groups.rs", include_str!("../op_page/groups.rs")),
        ("op_page/summary.rs", include_str!("../op_page/summary.rs")),
        ("op_page/menu.rs", include_str!("../op_page/menu.rs")),
        ("op_page/actions.rs", include_str!("../op_page/actions.rs")),
        ("state_ui_drafts.rs", include_str!("../../state_ui_drafts.rs")),
        ("state_geo_chips.rs", include_str!("../../state_geo_chips.rs")),
        ("state_tool_ui.rs", include_str!("../../state_tool_ui.rs")),
        ("state_view_types.rs", include_str!("../../state_view_types.rs")),
        ("state_new.rs", include_str!("../../state_new.rs")),
        ("state_sync.rs", include_str!("../../state_sync.rs")),
        ("state_visibility.rs", include_str!("../../state_visibility.rs")),
        ("state_ai.rs", include_str!("../../state_ai.rs")),
        ("state_theme.rs", include_str!("../../state_theme.rs")),
        ("state_project_open.rs", include_str!("../../state_project_open.rs")),
        ("suites.rs", include_str!("../suites.rs")),
    ];
    for (name, source) in extracted {
        assert!(source.lines().count() <= 400, "{name} exceeds 400 lines");
    }
}
