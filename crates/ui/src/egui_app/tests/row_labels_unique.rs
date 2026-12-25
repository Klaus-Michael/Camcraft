//! #7529: one label for each row of a group. In "Tool and cutting data"
//! the feed field and the suggestion's feed read-out were both labelled
//! "Feed", and "Spindle speed" stood beside a suggestion row called
//! "Spindle": two rows of one group carried one label, so a reader of the
//! pane and a screen reader could not tell them apart. This pins the rule
//! on the drawn page: every row of the group carries a label of its own.
//! Gate map: covers ui::egui_app::feeds_page (the suggestion read-outs).
//! Provenance: our own test; no vendor material involved.
//!
//! # The row read is a layout proxy, and why there is no name-based route
//!
//! A row whose control is an input is reachable by name: the seam gives the
//! control the row's label as its accessible name and then turns that into a
//! `labelled_by` relation to the label's own node (`layout/row_name.rs`,
//! `layout/kit_row.rs::link_names`). A read-out row is not: its control is a
//! plain text label (`list_row`, `list_row_wrapped`, `readout`) that carries
//! its value as its name, so `link_names` finds no control named by the
//! row's text and writes no `labelled_by` back to the row's caption. Both
//! rows that #7529 renamed - "Suggested feed" and "Suggested spindle speed" -
//! are read-out rows, so a name-based read would not see the very rows
//! this pin exists for. Nor has the drawn tree a node for a group of its
//! own: the header is a button and its body is drawn in a sibling ui, so no
//! subtree can be found under the header's name either. So this test reads
//! the pane's leftmost text column - the group's one label column, with
//! every other group folded - as the group's row labels. It reads a position
//! to find the names and asserts only the names: no position or size is
//! pinned here (`crates/ui/AGENTS.md`, behaviour tests and positions).

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::contour_page::contour;
use crate::egui_app::op_tabs::SEC_FEEDS;
use crate::state::CommandKind;
use camcraft_app::operation::OpType;
use camcraft_app::tools::WorkMaterial;

const KIND: OpType = OpType::Contour;

/// The rows of the group that #7529 names: the two fields whose labels the
/// suggestion's read-outs once repeated, and the two read-outs themselves.
const WANTED: [&str; 4] = ["Feed", "Spindle speed", "Suggested feed", "Suggested spindle speed"];

/// The labels of the rows of the group "Tool and cutting data", with the
/// top of the row each one labels.
///
/// A row's label is the pane's leftmost text: it stands in the group's one
/// label column, and the row's value, read-out or result stands to its
/// right in the control column. So the leftmost column of the drawn pane is
/// the set of row labels of the open group (every other group is folded).
/// This is the layout proxy that the module doc comment above explains.
fn row_labels(h: &super::pane_fold::H) -> Vec<(String, f32)> {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let rows: Vec<(String, f32, f32)> = pane
        .children_recursive()
        .filter(|n| n.accesskit_node().role() == Role::Label)
        .filter_map(|n| {
            let text = n.accesskit_node().value().map(|v| v.to_string())?;
            let r = n.rect();
            Some((text, r.left(), r.top()))
        })
        .collect();
    let left = rows.iter().map(|(_, x, _)| *x).fold(f32::INFINITY, f32::min);
    assert!(left.is_finite(), "the group draws no text at all: {:?}", rows.iter().map(|(t, ..)| t).collect::<Vec<_>>());
    rows.into_iter()
        .filter(|(_, x, _)| (*x - left).abs() < 1.0)
        .map(|(text, _, top)| (text, top))
        .collect()
}

#[test]
fn every_row_label_in_tool_and_cutting_data_is_unique() {
    let mut h = contour();
    // #7529: the suggestion rows exist only while the document states a
    // workpiece material - without one the group says why it has no
    // suggestion and draws no such row, and this test would prove nothing.
    h.state_mut().state.pending.push_back(CommandKind::SetWorkMaterial(Some(WorkMaterial::MildSteel)));
    h.run_steps(3);
    let why = camcraft_app::cutting::suggest(&h.state().state.world, "Contour1").err();
    assert!(why.is_none(), "the pin needs a live suggestion to have the rows in question: {why:?}");
    {
        let st = &mut h.state_mut().state;
        st.op_groups.show_only(KIND, SEC_FEEDS);
        st.op_tab = SEC_FEEDS;
    }
    h.run_steps(3);

    let labels = row_labels(&h);
    let drawn: Vec<&str> = labels.iter().map(|(t, _)| t.as_str()).collect();

    // Fact one: each row of the group is drawn, under its own label, so the
    // rule below cannot pass on an empty or partial label column. On the
    // #7529 regression - a suggestion row reverted to "Feed" - this is the
    // check that fires first, by name; `drawn` in its message also shows
    // the "Feed" that now stands on two rows.
    let missing: Vec<&str> = WANTED.into_iter().filter(|w| !drawn.contains(w)).collect();
    assert!(
        missing.is_empty(),
        "each of {WANTED:?} is one row of \"Tool and cutting data\": missing {missing:?} of {drawn:?}"
    );

    // Fact two: no two rows of the group carry the one label.
    let mut twice: Vec<(String, f32, f32)> = Vec::new();
    for (i, (text, top)) in labels.iter().enumerate() {
        for (other, other_top) in &labels[i + 1..] {
            if text == other && (top - other_top).abs() >= 1.0 {
                twice.push((text.clone(), *top, *other_top));
            }
        }
    }
    assert!(
        twice.is_empty(),
        "one label for each row of \"Tool and cutting data\": {twice:?} labels two rows; drawn {drawn:?}"
    );
}

/// Before/after evidence of the "Tool and cutting data" group in dark and
/// light themes as `<tag>_<theme>.png`. Opt-in: writes PNGs only when
/// `CAMCRAFT_7529_SHOTS_OUT` names a folder; asserts nothing.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7529_SHOTS_OUT"]
fn render_row_labels_evidence_7529() {
    use super::{Harness, ShellUi, ThemeRef, UiTarget, Vec2, frame, theme_set};
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_7529_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_7529_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1060.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(3);
        crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
        h.run_steps(3);
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        h.state_mut().state.pending.push_back(CommandKind::SetWorkMaterial(Some(WorkMaterial::MildSteel)));
        h.run_steps(3);
        {
            let st = &mut h.state_mut().state;
            st.op_groups.show_only(KIND, SEC_FEEDS);
            st.op_tab = SEC_FEEDS;
        }
        h.run_steps(6);
        h.render().expect("render").save(out.join(format!("{tag}_{theme}.png"))).expect("save image");
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
        h.run_steps(1);
    }
}
