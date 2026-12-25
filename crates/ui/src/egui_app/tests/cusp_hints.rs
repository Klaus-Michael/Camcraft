//! #8163: the Cusp height hint of every ball finish kind states the cusp
//! as approximate. The auto stepover is the small-cusp law
//! `s = sqrt(8 r tol)` (`scallop_stepover`), whose exact cusp is above
//! `tol` for every `tol > 0` (#5907): the hint must not say that the cusp
//! "stays within" the cusp height. Asserted on the painted hover text of
//! each page's Cusp height row, per crates/ui/AGENTS.md. No pixels.
//! Provenance: our own page law; no vendor material.

use super::*;
use super::rotary_flow_page::{opened_with_ball, painted_texts};
use super::super::dialog_tests::page;
use camcraft_app::operation::OpType;

/// The kinds whose Passes tab draws a Cusp height row with the scallop
/// hint: 3D Finish, the three 5D finishes, Rotary Flow, the two swarf
/// kinds (`swarf_editor`) and the two rotary ball kinds (`rotary_editor`).
const KINDS: [OpType; 9] = [
    OpType::Finish3D,
    OpType::Contour5D,
    OpType::Parallel5D,
    OpType::Flow5D,
    OpType::RotaryFlow,
    OpType::Swarf,
    OpType::AdvancedSwarf,
    OpType::RotaryContour,
    OpType::RotaryParallel,
];

/// The hover texts painted over `kind`'s Cusp height row.
fn cusp_row_texts(kind: OpType) -> Vec<String> {
    let mut h = page(opened_with_ball(kind));
    h.run();
    h.ctx
        .style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(h.get_by_role_and_label(egui::accesskit::Role::Label, "Cusp height").rect().center());
    h.run_steps(2);
    painted_texts(&h)
}

#[test]
fn every_cusp_height_hint_states_the_cusp_as_approximate() {
    let mut wrong = Vec::new();
    for kind in KINDS {
        let texts = cusp_row_texts(kind);
        let hint: Vec<&String> = texts
            .iter()
            .filter(|t| t.contains("highest ridge") || t.contains("finish budget"))
            .collect();
        assert_eq!(hint.len(), 1, "{kind:?}: one cusp hint is painted; painted: {texts:?}");
        let hint = hint[0];
        // The small-cusp stepover leaves more than the cusp height, so no
        // hint may promise that the cusp stays within it.
        let promises = hint.contains("stays within") || hint.contains("stay within");
        let approximate = hint.contains("about the cusp height") && hint.contains("a little more at a coarse cusp height");
        if promises || !approximate {
            wrong.push(format!("{kind:?}: {hint}"));
        }
    }
    assert!(wrong.is_empty(), "each cusp hint states the cusp as approximate; wrong:\n{}", wrong.join("\n"));
}
