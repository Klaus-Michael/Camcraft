//! #4095: the Drill page's "Deep-hole pecking" group - a decrement per peck, a minimum peck,
//! chip breaking, an advance stop, a deepened start and a pre-positioning feed - on the kit group
//! of the layout helpers (a header switch, folded by default). It is drawn for the Deep cycle,
//! and while the group is on, so that it can be turned off. Every value edits the page draft;
//! Apply rides the command history, and the command refuses a value that makes no chain by name.
//!
//! Provenance: our own widget over the group's model; the behaviour is that of the deep-hole peck
//! of the published HEIDENHAIN manuals 533 190-22 (pp. 346-348), read for behaviour only.

use super::*;
use super::super::layout::group_open;
use camcraft_app::cl::DeepPeck;
use camcraft_app::drilling::CycleChoice;

/// The group's title: the one place that names it.
pub(crate) const TITLE: &str = "Deep-hole pecking";

/// What the switch writes on: nothing shortens or breaks, a 0.2 mm chip-break hop, a 1 mm
/// advance stop, no deepened start.
pub(crate) const SEED: DeepPeck = DeepPeck {
    decrement: 0.0,
    min_peck: 0.0,
    chip_break_depth: 0.0,
    chip_break_retract: 0.2,
    advance_stop: 1.0,
    start_depth: 0.0,
    preposition_feed: None,
};

pub(super) fn rows(ui: &mut Ui, u: Unit, kind: OpType, cycle: &CycleChoice, deep: &mut Option<DeepPeck>) {
    if *cycle != CycleChoice::Deep && deep.is_none() {
        return;
    }
    let mut on = deep.is_some();
    group_open(ui, TITLE, Some(&mut on), false, |ui| {
        let Some(d) = deep.as_mut() else { return };
        prop_row_hint(ui, "Decrement per peck", "each peck after the first is this much shorter", |ui| num(ui, u, &mut d.decrement));
        prop_row_hint(ui, "Minimum peck", "a decrement never makes a peck shorter than this", |ui| num(ui, u, &mut d.min_peck));
        prop_row_hint(ui, "Chip break every", "feed this deep, hop up, feed on; 0 = no chip breaking", |ui| {
            num(ui, u, &mut d.chip_break_depth)
        });
        prop_row_hint(ui, "Retract at chip break", "how far each chip-break hop goes up", |ui| num(ui, u, &mut d.chip_break_retract));
        prop_row_hint(ui, "Advance stop", "the rapid back into the hole stops this far above the depth already cut", |ui| {
            num(ui, u, &mut d.advance_stop)
        });
        prop_row_hint(ui, "Deepened start", "the first peck counts from this far below the R plane; 0 = off", |ui| {
            num(ui, u, &mut d.start_depth)
        });
        auto_opt(ui, "Pre-positioning feed", "Plunge feed", &mut d.preposition_feed, "", auto_seed(kind, AutoField::PrepositionFeed, SeedInputs::new()), |ui, v| num_feed(ui, u, v));
        hint(ui, "the feed of the move to the deepened start; the hole is posted as plain moves");
    });
    if on != deep.is_some() {
        *deep = on.then_some(SEED);
    }
}
