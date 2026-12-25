//! #5994: Simulate fold vs Issues reveal order in one settle frame.
//! Provenance: our own regression test; nothing from vendor material.

use super::*;

/// #5994: in one settle frame, `fold_issues_on_simulate` runs before
/// `issues_view.reveal`, so a simulation that starts in the same frame as a
/// pending reveal leaves the Issues card unfolded.
#[test]
fn reveal_in_the_same_frame_as_simulate_keeps_issues_open() {
    let mut h = armed(Vec2::new(1366.0, 768.0));
    let sim = h.state_mut().state.sim.take();
    h.run_steps(3);
    h.state_mut().dock.unfold(&Tab::Issues);
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Issues));
    {
        let ui = h.state_mut();
        ui.state.sim = sim;
        ui.state.issues_view.reveal = Some("Pocket1".into());
    }
    h.run_steps(3);
    assert!(
        !h.state().dock.is_folded(&Tab::Issues),
        "reveal runs after the Simulate fold in settle, so the Issues card stays open"
    );
}
