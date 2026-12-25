//! #6371: the 3D Finish Parallel page says where its line spacing
//! comes from: the cusp height (Auto) or the stated stepover (an
//! override). Provenance: our own regression pins over the mill3d
//! page's draft params; no vendor material consulted.

use super::*;
use crate::egui_app::finish3d_spacing_row::spacing_note;
use camcraft_app::finishing3d::FinishPattern;

const MM: Unit = Unit::Millimeters;

/// One no-figure case: why, stepover, steep stepover, tool, cusp height.
type Case<'a> = (&'static str, Option<f64>, Option<f64>, Option<&'a camcraft_app::tools::Tool>, f64);

fn page() -> Harness<'static, ShellUi> {
    page_with("BN-0600")
}

fn page_with(tool: &str) -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &[tool]);
    crate::actions::add_operation(&mut h.state_mut().state, camcraft_app::operation::OpType::Finish3D as usize);
    h.state_mut().state.op_tab = 2; // Passes
    h.run_steps(2);
    h
}

fn stage(h: &mut Harness<'static, ShellUi>, pat: FinishPattern, step: Option<f64>) {
    if let OpParams::Finish3D { pattern, stepover, .. } = &mut h.state_mut().state.op_ui.params {
        *pattern = pat;
        *stepover = step;
    }
    h.run();
}

/// A shipped tool by name, read off the seeded demo's rack.
fn tool(name: &str) -> camcraft_app::tools::Tool {
    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &[name]);
    let st = &h.state().state;
    model::find_by_name(&st.world, name).and_then(|e| model::tool_of(&st.world, &e)).expect("the tool")
}

fn note(step: Option<f64>, tool: Option<&camcraft_app::tools::Tool>, cusp: f64) -> String {
    note_steep(step, None, tool, cusp)
}

fn note_steep(step: Option<f64>, steep: Option<f64>, tool: Option<&camcraft_app::tools::Tool>, cusp: f64) -> String {
    spacing_note(MM, FinishPattern::Parallel, (step, steep), tool, cusp).expect("a note")
}

#[test]
fn auto_spacing_names_the_cusp_height_and_the_scallop_figure() {
    // R3 ball, cusp 0.05: sqrt(8 * 3 * 0.05) = 1.095 mm on flat ground.
    let n = note(None, Some(&tool("BN-0600")), 0.05);
    assert!(n.contains("from the cusp height 0.050 mm"), "{n}");
    assert!(n.contains("1.095 mm"), "{n}");
    assert!(!n.contains("your stepover"), "{n}");
}

#[test]
fn a_stated_stepover_is_named_as_the_override() {
    let n = note(Some(0.4), Some(&tool("BN-0600")), 0.05);
    assert!(n.contains("your stepover, 0.400 mm"), "{n}");
    assert!(!n.contains("scallop law"), "an override does not read the cusp height: {n}");
}

#[test]
fn inches_convert_and_label_the_figure() {
    // 5.08 mm is 0.2 in; the cusp height 0.05 mm is not 0.050 in.
    let n = spacing_note(Unit::Inches, FinishPattern::Parallel, (Some(5.08), None), Some(&tool("BN-0600")), 0.05).expect("a note");
    assert!(n.contains("0.20000 in"), "{n}");
    assert!(!n.contains(" mm"), "{n}");
    let auto = spacing_note(Unit::Inches, FinishPattern::Parallel, (None, None), Some(&tool("BN-0600")), 0.05).expect("a note");
    assert!(auto.contains("0.00197 in"), "the cusp height is converted: {auto}");
}

/// The shown figure must be one the generator would cut. Each case below
/// is one the generator refuses; the note then names the source only,
/// with no figure and no reason (the reason is the Issues card's).
#[test]
fn no_figure_where_the_generator_would_refuse() {
    let ball = tool("BN-0600");
    let end_mill = tool("EM-0600-4FL");
    let none = camcraft_app::tools::Tool { diameter: 0.0, ..ball.clone() };
    let t = Some(&ball);
    let cases: [Case<'_>; 11] = [
        ("cusp at a quarter of the ball (validate scallop ceiling)", None, None, t, 1.5),
        ("stated stepover at the ball diameter", Some(7.0), None, t, 0.05),
        ("a flat end mill", None, None, Some(&end_mill), 0.05),
        ("a flat end mill with a stated stepover", Some(0.4), None, Some(&end_mill), 0.05),
        ("no tool", None, None, None, 0.05),
        ("a zero diameter", None, None, Some(&none), 0.05),
        ("a zero cusp height", None, None, t, 0.0),
        ("a NaN stated stepover", Some(f64::NAN), None, t, 0.05),
        // The leftover Steep stepover of another pattern: hidden on this page,
        // but the generator refuses it for Parallel too.
        ("a steep stepover past the ball diameter", None, Some(6.5), t, 0.05),
        ("a zero steep stepover", None, Some(0.0), t, 0.05),
        ("a NaN steep stepover", Some(0.4), Some(f64::NAN), t, 0.05),
    ];
    for (why, step, steep, t, cusp) in cases {
        let n = note_steep(step, steep, t, cusp);
        assert!(!n.chars().any(|c| c.is_ascii_digit()), "{why}: a figure shows: {n}");
        assert!(n.starts_with(if step.is_some() { "Spacing: your stepover" } else { "Spacing: from the cusp height." }), "{why}: {n}");
        for word in ["refus", "not valid", "failed", "cannot"] {
            assert!(!n.contains(word), "{why}: a reason on the page: {n}");
        }
    }
}

#[test]
fn only_parallel_has_the_note() {
    for pat in [FinishPattern::Waterline, FinishPattern::Scallop, FinishPattern::Geodesic, FinishPattern::Flow] {
        assert!(spacing_note(MM, pat, (None, None), None, 0.05).is_none(), "{pat:?}");
    }
}

#[test]
fn the_page_note_follows_the_pattern_and_the_override() {
    let mut h = page();
    stage(&mut h, FinishPattern::Parallel, None);
    assert!(h.query_by_label_contains("Spacing: from the cusp height").is_some(), "auto on Parallel");
    stage(&mut h, FinishPattern::Parallel, Some(0.4));
    assert!(h.query_by_label_contains("Spacing: your stepover").is_some(), "override on Parallel");
    assert!(h.query_by_label_contains("Spacing: from the cusp height").is_none());
    // Switch to a pattern with its own law and back: the note goes and returns.
    stage(&mut h, FinishPattern::Geodesic, Some(0.4));
    assert!(h.query_by_label_contains("Spacing:").is_none(), "Geodesic has no Parallel note");
    stage(&mut h, FinishPattern::Parallel, Some(0.4));
    assert!(h.query_by_label_contains("Spacing: your stepover").is_some(), "back on Parallel");
}

#[test]
fn a_saved_override_restores_after_save_and_reopen() {
    let mut h = page();
    stage(&mut h, FinishPattern::Parallel, Some(0.4));
    h.get_by_label("Apply").scroll_to_me();
    h.run();
    h.get_by_label("Apply").click();
    h.run();
    let text = camcraft_app::project::save_text(&h.state().state.world).expect("save");
    let world = camcraft_app::world::new_world();
    camcraft_app::project::open(&world, &text).expect("reopen");
    let op = model::find_by_name(&world, "3D Finish1").and_then(|e| model::operation_of(&world, &e)).expect("the op");
    let OpParams::Finish3D { pattern, stepover, tolerance, .. } = op.params else { panic!("kind drift") };
    assert_eq!((pattern, stepover), (FinishPattern::Parallel, Some(0.4)));
    let n = note(stepover, Some(&tool("BN-0600")), tolerance);
    assert!(n.contains("your stepover, 0.400 mm"), "{n}");
}

#[test]
fn the_page_shows_no_figure_for_a_flat_end_mill() {
    let mut h = page_with("EM-0600-4FL");
    stage(&mut h, FinishPattern::Parallel, None);
    // The bare sentence is the one without a figure.
    assert!(h.query_by_label_contains("Spacing: from the cusp height.").is_some(), "the source note, no figure");
    assert!(h.query_by_label_contains("by the scallop law").is_none(), "no figure for a tool the generator refuses");
}

#[test]
fn a_still_frame_builds_no_note_and_a_changed_input_builds_one() {
    let mut h = page();
    stage(&mut h, FinishPattern::Parallel, None);
    let builds = |h: &Harness<'static, ShellUi>| h.state().state.frame_cache.spacing_note.builds();
    let first = builds(&h);
    assert!(first >= 1, "the first frame builds the note");
    h.run_steps(5);
    assert_eq!(builds(&h), first, "a still frame builds nothing");
    stage(&mut h, FinishPattern::Parallel, Some(0.4));
    assert_eq!(builds(&h), first + 1, "a changed stepover builds one note");
    h.run_steps(3);
    assert_eq!(builds(&h), first + 1, "and the frames after it read the cache");
}

/// Each input of the cache key rebuilds the note when it changes: a key
/// that drops one would keep a stale note.
#[test]
fn each_input_of_the_cache_key_rebuilds_the_note() {
    use crate::egui_app::finish3d_spacing_row::SpacingNoteCache;
    let ball = tool("BN-0600");
    let end_mill = camcraft_app::tools::Tool { diameter: ball.diameter, ..tool("EM-0600-4FL") };
    let wide = camcraft_app::tools::Tool { diameter: 8.0, ..ball.clone() };
    let base = (MM, FinishPattern::Parallel, (None, None), Some(&ball), 0.05);
    type In<'a> = (Unit, FinishPattern, (Option<f64>, Option<f64>), Option<&'a camcraft_app::tools::Tool>, f64);
    let changes: [(&str, In<'_>); 7] = [
        ("unit", (Unit::Inches, base.1, base.2, base.3, base.4)),
        ("pattern", (base.0, FinishPattern::Geodesic, base.2, base.3, base.4)),
        ("stepover", (base.0, base.1, (Some(0.4), None), base.3, base.4)),
        ("steep stepover", (base.0, base.1, (None, Some(6.5)), base.3, base.4)),
        ("diameter", (base.0, base.1, base.2, Some(&wide), base.4)),
        ("ball-nose", (base.0, base.1, base.2, Some(&end_mill), base.4)),
        ("cusp height", (base.0, base.1, base.2, base.3, 0.1)),
    ];
    for (name, next) in changes {
        let mut cache = SpacingNoteCache::default();
        let _ = cache.read(base.0, base.1, base.2, base.3, base.4);
        let _ = cache.read(base.0, base.1, base.2, base.3, base.4);
        assert_eq!(cache.builds(), 1, "{name}: the same inputs read the cache");
        let _ = cache.read(next.0, next.1, next.2, next.3, next.4);
        assert_eq!(cache.builds(), 2, "{name}: a changed input builds the note again");
    }
}
