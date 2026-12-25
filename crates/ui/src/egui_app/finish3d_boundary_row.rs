//! The 3D Finish Feeds tab (#5591): the operation's feeds and climb
//! box, then the boundary pass rows (the on/off box and the pass's own
//! feed). They edit the page draft; Apply sends the undoable
//! `EditOperationParams`. Split out of `mill3d_page.rs` (the 400-line law).
//!
//! Provenance: our own page code over the operation parameter model; no
//! vendor material consulted.

use camcraft_app::finishing3d::FinishPattern;

use super::fields::*;

/// The box's label.
pub(crate) const BOUNDARY_PASS_LABEL: &str = "Boundary pass first";

/// What the box does: the row's hint.
const BOUNDARY_PASS_HINT: &str = "one pass around the edge of the raster before its lines, so the first line cuts only its stepover. Turn it on when the roughing left material at the edge";

/// Why the box does nothing on another pattern: the consequence line.
pub(crate) const BOUNDARY_PASS_PARALLEL_ONLY: &str =
    "The boundary pass runs on the Parallel pattern only: with this pattern the operation is refused";

/// The Feeds tab of one 3D Finish draft: the feed, the plunge feed and
/// the climb box, then the boundary pass rows.
pub(super) fn feeds_tab(
    ui: &mut Ui,
    u: Unit,
    kind: OpType,
    pattern: FinishPattern,
    (feed, plunge_feed, climb): (&mut f64, &mut f64, &mut bool),
    boundary_pass: &mut bool,
    boundary_feed: &mut Option<f64>,
) {
    prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
    prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
    check_row(ui, "Climb milling", climb);
    rows(ui, u, kind, pattern, boundary_pass, boundary_feed, *feed);
}

/// The boundary pass rows for one 3D Finish draft.
fn rows(
    ui: &mut Ui,
    u: Unit,
    kind: OpType,
    pattern: FinishPattern,
    boundary_pass: &mut bool,
    boundary_feed: &mut Option<f64>,
    feed: f64,
) {
    check_row(ui, BOUNDARY_PASS_LABEL, boundary_pass);
    hint(ui, BOUNDARY_PASS_HINT);
    if !*boundary_pass {
        return;
    }
    if pattern != FinishPattern::Parallel {
        consequence(ui, BOUNDARY_PASS_PARALLEL_ONLY);
    }
    // #6888: the seed is the operation's own feed, from the one app law.
    let seed = auto_seed(kind, AutoField::BoundaryFeed, SeedInputs::new().feed(feed));
    auto_opt(ui, "Boundary feed", "Auto", boundary_feed, "the operation's feed", seed, |ui, f| num_feed(ui, u, f));
    hint(ui, "the feed of the boundary pass's cutting moves. Auto: the operation's feed");
}
