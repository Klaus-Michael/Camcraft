//! #8075: no multi-axis page calls the lean across the feed a "lag". In
//! common machining use lead and lag are the two senses of one lean
//! along the feed; the lean across it is a side tilt. Each kind that
//! shows the pose rows shows "Side tilt angle" beside "Tool lead angle",
//! and only Multi-Axis Deburr, whose lag is a true backward lean along
//! the travel (`lead - lag`), keeps "Tool lag angle". The stored field
//! stays `lag_deg`. Asserted structurally per crates/ui/AGENTS.md: labels
//! and painted text, no pixels.
//! Provenance: our own page law; no vendor material.

use super::*;
use camcraft_app::operation::{KindInfo, Section};

const OP: &str = "Pose";

/// The shell with one operation targeted. The page draws the draft, so
/// each kind's quick-add params go into the draft in turn, as
/// `every_field_lives_on_exactly_one_section` does.
fn shell() -> Harness<'static, ShellUi> {
    shell_of("Rotary Flow", "BN-0600")
}

/// The shell with one operation of `kind` on `tool`, targeted.
fn shell_of(kind: &str, tool: &str) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1600.0, 1400.0))
        .build_ui_state(frame, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    rack(st, &[tool]);
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == kind).expect("the kind lists");
    st.pending.push_back(CommandKind::CreateOperation {
        name: OP.into(),
        tool: tool.into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(index),
    });
    st.drain_actions();
    crate::actions::target(st, UiTarget::Operation(OP.into()));
    h.run_steps(2);
    h
}

/// The Passes tab of the multi-axis kind at `index`: whether it shows
/// the lead, side tilt and lag rows.
fn pose_rows(h: &mut Harness<'static, ShellUi>, index: usize) -> (bool, bool, bool) {
    let st = &mut h.state_mut().state;
    st.op_ui.params = crate::operations::quick_params(index);
    // #8249: Rotary Flow shows its tilt rows once Tilt is the choice; a
    // stated lead makes it so.
    if let OpParams::RotaryFlow { lead_deg, .. } = &mut st.op_ui.params {
        *lead_deg = 5.0;
    }
    st.op_tab = super::super::super::op_tabs::SEC_PASSES;
    h.run_steps(3);
    let one = |label: &str| match h.query_all_by_label(label).count() {
        0 => false,
        1 => true,
        n => panic!("{}: '{label}' shows {n} times", KindInfo::ALL[index].label),
    };
    (one("Tool lead angle"), one("Side tilt angle"), one("Tool lag angle"))
}

#[test]
fn each_multi_axis_kind_names_the_lean_across_the_feed_side_tilt() {
    let _g = snapshot_guard();
    let mut h = shell();
    let mut side = Vec::new();
    for (index, info) in KindInfo::ALL.iter().enumerate() {
        if info.section != Section::MultiAxis {
            continue;
        }
        let (lead, side_tilt, lag) = pose_rows(&mut h, index);
        if info.label == "Multi-Axis Deburr" {
            assert!(lead && lag && !side_tilt, "{}: a true lag along the travel keeps its name", info.label);
            continue;
        }
        assert!(!lag, "{}: no row calls the side tilt a lag", info.label);
        assert_eq!(lead, side_tilt, "{}: the side tilt row stands beside the lead row", info.label);
        if side_tilt {
            side.push(info.label);
        }
    }
    // Each kind that shows the pose rows at its quick-add values (Rotary
    // Flow with its lead stated: Tilt is its choice, #8249). Rotary
    // Guided shows them only when a project states a lean
    // (`rotary_guided_page`).
    assert_eq!(side, EXPECTED, "the kinds that show the side tilt row");
}

const EXPECTED: [&str; 11] = [
    "5-Axis Contour",
    "5-Axis Parallel",
    "Swarf",
    "Advanced Swarf",
    "Rotary Contour",
    "Rotary Parallel",
    "Rotary Offset",
    "Multi-Axis Rough",
    "5-Axis Flow",
    "Multi-Axis Contour",
    "Rotary Flow",
];

/// The painted text with the hint of `label` open on the Passes tab of
/// `kind`. The hint rides the row's hover, like every hint.
fn hint_of(kind: &str, label: &str) -> Vec<(String, egui::Pos2)> {
    let mut h = shell();
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == kind).expect("the kind lists");
    pose_rows(&mut h, index);
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(h.get_by_role_and_label(egui::accesskit::Role::Label, label).rect().center());
    h.run_steps(2);
    structural::painted(&h)
}

/// One kind of each pose editor: the 5-axis trio (`axis_editor`), the
/// rotary twins' trio (`rotary_axis_editor`) and Rotary Flow's lean rows.
const HINT_KINDS: [&str; 3] = ["5-Axis Parallel", "Rotary Parallel", "Rotary Flow"];

#[test]
fn the_side_tilt_hint_says_which_side_a_positive_value_leans_to() {
    let _g = snapshot_guard();
    for kind in HINT_KINDS {
        let text = hint_of(kind, "Side tilt angle");
        assert!(
            text.iter().any(|(t, _)| t.contains("lean across the feed") && t.contains("+ leans the spindle end to the right of the feed direction")),
            "{kind}: the side tilt hint: {text:?}"
        );
    }
}

#[test]
fn the_lead_hint_says_a_negative_lead_leans_back() {
    let _g = snapshot_guard();
    for kind in HINT_KINDS {
        let text = hint_of(kind, "Tool lead angle");
        assert!(
            text.iter().any(|(t, _)| t.contains("egative lead leans the tool back, trailing the cut")),
            "{kind}: the lead hint: {text:?}"
        );
    }
}

#[test]
fn the_deburr_lag_hint_says_it_is_a_lean_back_along_the_travel() {
    let _g = snapshot_guard();
    let text = hint_of("Multi-Axis Deburr", "Tool lag angle");
    assert!(
        text.iter().any(|(t, _)| t.contains("lean back along the travel") && t.contains("the lead minus the lag") && t.contains("Not a side tilt")),
        "the deburr lag hint: {text:?}"
    );
}

/// PR evidence for #8075: the Passes tab of 5-Axis Parallel, Rotary Flow
/// and Multi-Axis Deburr, with the hint of the second pose row open
/// ("Side tilt angle", or "Tool lag angle" where a head still has it).
/// Opt-in: writes PNGs only when `CAMCRAFT_8075_SHOTS_OUT` names a folder.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_8075_SHOTS_OUT"]
fn render_side_tilt_evidence_8075() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_8075_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_8075_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        for (case, kind, tool) in [
            ("parallel5d", "5-Axis Parallel", "BN-0600"),
            ("flow", "Rotary Flow", "BN-0600"),
            ("deburr", "Multi-Axis Deburr", "CM-0600-90"),
        ] {
            let mut h = shell_of(kind, tool);
            theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
            let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == kind).expect("the kind lists");
            pose_rows(&mut h, index);
            h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
            let row = ["Side tilt angle", "Tool lag angle"]
                .into_iter()
                .find_map(|l| h.query_by_role_and_label(egui::accesskit::Role::Label, l).map(|n| n.rect().center()))
                .expect("a second pose row");
            h.hover_at(row);
            h.run_steps(4);
            h.render().expect("render").save(out.join(format!("{tag}_{theme}_{case}.png"))).expect("save image");
        }
    }
}
