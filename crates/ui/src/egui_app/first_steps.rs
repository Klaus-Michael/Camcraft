//! The first setup steps of a new document (#7017): ONE list that the
//! Browser footer and the Properties pane both draw, so the two guides
//! cannot differ. Each step names the control that does it; the Machine
//! step has a button that opens the Machines window.
//! Provenance: our own UI design (revD mockups, #5498); no HSMWorks material.

use std::sync::LazyLock;

use egui::Ui;

use super::layout::note;
use crate::state::State;

/// One first step: what to set and where the control is.
pub(crate) struct Step {
    pub name: &'static str,
    pub control: &'static str,
}

/// The steps, in the order to do them. The ribbon has no Machine button, and
/// machine selection moves out of Properties (#6570), so the Machine step
/// says what to do and has the "Choose machine..." button.
pub(crate) const STEPS: [Step; 4] = [
    Step { name: "Machine", control: "choose the machine for the setup" },
    Step { name: "Stock", control: "Setup ribbon, Stock" },
    Step { name: "Origin (WCS)", control: "Setup ribbon, Origin" },
    Step { name: "Tools", control: "Setup ribbon, Tools" },
];

/// The heading of the guide in both panes.
pub(crate) const HEADING: &str = "Set up first";

/// The text of each step, built once.
static LINES: LazyLock<[String; 4]> = LazyLock::new(|| {
    let mut n = 0;
    STEPS.each_ref().map(|s| {
        n += 1;
        format!("{n}. {} ({})", s.name, s.control)
    })
});

/// The text of the steps, one line each.
pub(crate) fn lines() -> &'static [String; 4] {
    &LINES
}

/// The button of the Machine step: it opens the Machines window.
pub(crate) const CHOOSE_MACHINE: &str = "Choose machine...";

/// Draw the guide: the heading and the steps. The Machine step has a button
/// that opens the Machines window for the active setup (#6570). The operations
/// follow in the Properties pane and in the program order of the Browser.
pub(crate) fn guide(ui: &mut Ui, state: &mut State) {
    ui.strong(HEADING);
    for (i, line) in lines().iter().enumerate() {
        note(ui, line.as_str());
        if i == 0 && super::layout::button(ui, CHOOSE_MACHINE).on_hover_text("Open the Machines window for the active setup").clicked() {
            let setup = camcraft_app::setup::active(&state.world).unwrap_or_default();
            state.open_machines_window(&setup);
        }
    }
}
