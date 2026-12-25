//! The Issues rows of a fixture that is modelled with a gap over the one
//! under it (#8329, `camcraft_app::fixture_stack`): the distance, and one
//! button for a gap that is right. The Fixture row of the Checks tab reads
//! the same findings, so it never says "passed" over a stack that stands
//! lower on the machine.
//!
//! The faces are read once for each change of the document (the #2238
//! frame-cost rule in `crates/ui/AGENTS.md`).
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex};

use camcraft_app::commands::ConfirmFixtureGap;
use camcraft_app::fixture_stack::{self, Gap};

use super::checks::{CheckRow, Verdict};
use super::rows::{Fix, IssueRow, Level};
use crate::state::{ErrorScope, State};

type Found = Arc<Vec<Gap>>;

/// The one slot: the document, its revision, and its open gaps.
#[derive(Default)]
pub(crate) struct GapRows {
    slot: Mutex<Option<(u64, u64, Found)>>,
}

fn found(state: &State) -> Found {
    let key = (state.history.identity(), state.doc_version);
    let read = || {
        let _span = crate::frame_cost::span("issues_gap_rows");
        Arc::new(fixture_stack::gaps(&state.world).into_iter().filter(|g| !g.confirmed).collect::<Vec<_>>())
    };
    match state.checks_cache.gaps.slot.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((id, docs, f)) if (*id, *docs) == key => Arc::clone(f),
            _ => {
                let f = read();
                *slot = Some((key.0, key.1, Arc::clone(&f)));
                f
            }
        },
        Err(_) => read(),
    }
}

pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let row = |g: &Gap| IssueRow { level: Level::Failed, cause: format!("{}.", g.text()), fix: Fix::ConfirmGap(g.fixture.clone()), op: None };
    found(state).iter().map(row).collect()
}

/// The Fixture row: a pass read the lower fixture in the wrong place.
pub(crate) fn judged(state: &State, row: CheckRow) -> CheckRow {
    if row.verdict != Verdict::Passed && row.verdict != Verdict::Partial {
        return row;
    }
    match found(state).first() {
        Some(g) => CheckRow { verdict: Verdict::Failed, cause: format!("{}.", g.text()), ..row },
        None => row,
    }
}

impl State {
    /// The "Gap is right" button: one `ConfirmFixtureGap`, one undo step.
    pub(crate) fn confirm_fixture_gap(&mut self, name: &str) {
        match ConfirmFixtureGap::new(&self.world, name) {
            Ok(command) => {
                self.land_fixture_edit(command);
                *self.status = format!("{name}: the gap under it is confirmed");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("gap not confirmed: {err}")),
        }
    }
}
