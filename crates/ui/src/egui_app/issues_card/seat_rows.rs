//! The Issues rows of the workholding that does not stand at the machined
//! stock of its setup (#8305, `camcraft_app::seat_check`): what is wrong, how
//! far it moves, and one button that seats it again. Nothing moves before
//! the button. The Fixture row of the Checks tab reads the same findings, so
//! it never says "passed" over a vise that stands in the wrong place.
//!
//! The findings can run the program simulation, so they are read once for
//! each change of the document (the #2238 frame-cost rule in
//! `crates/ui/AGENTS.md`).
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex};

use camcraft_app::seat_check::{self, Finding};

use super::checks::{CheckRow, Verdict};
use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// One finding, and whether it holds the post.
type Found = Arc<Vec<(Finding, bool)>>;

/// The one slot: the document, its revision, and what was found.
#[derive(Default)]
pub(crate) struct SeatRows {
    slot: Mutex<Option<(u64, u64, Found)>>,
}

fn found(state: &State) -> Found {
    let key = (state.history.identity(), state.doc_version);
    let read = || {
        let _span = crate::frame_cost::span("issues_seat_rows");
        let w = &state.world;
        Arc::new(seat_check::findings(w).into_iter().map(|f| { let holds = seat_check::holds(w, &f); (f, holds) }).collect::<Vec<_>>())
    };
    match state.checks_cache.seats.slot.lock() {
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
    let mut out = Vec::new();
    for (f, holds) in found(state).iter() {
        let level = match f.level {
            _ if *holds => Level::Failed,
            seat_check::Level::Hold => Level::Review,
            seat_check::Level::Unchecked | seat_check::Level::Note => Level::Note,
        };
        let name = f.fixture.clone();
        let fix = if f.seats() { Fix::SeatFixture(name.clone()) } else { Fix::ShowFixture(name.clone()) };
        out.push(IssueRow { level, cause: format!("{}.", f.text()), fix, op: None });
        if f.hang.is_some() {
            let (cause, fix) = if f.by_eye() {
                (format!("setup '{}': did you check at the machine how the part lies on '{name}'?", f.setup), Fix::ConfirmSeat(name))
            } else if f.held_unseen() {
                (format!("setup '{}': does something that is not in the model hold the part over '{name}'?", f.setup), Fix::ConfirmHeld(name))
            } else {
                (format!("setup '{}': does the part hang in the jaws of '{name}', with nothing under it?", f.setup), Fix::ConfirmHang(name))
            };
            out.push(IssueRow { level: Level::Note, cause, fix, op: None });
        }
    }
    out
}

/// The Fixture row of the Checks tab: a pass was judged against steel that
/// stands in another place on the machine, or that nobody could judge.
pub(crate) fn judged(state: &State, row: CheckRow) -> CheckRow {
    if row.verdict != Verdict::Passed && row.verdict != Verdict::Partial {
        return row;
    }
    let found = found(state);
    let first = |of: seat_check::Level| found.iter().find(|(f, _)| f.level == of).map(|(f, _)| format!("{}.", f.text()));
    match (first(seat_check::Level::Hold), first(seat_check::Level::Unchecked)) {
        (Some(cause), _) => CheckRow { verdict: Verdict::Failed, cause, ..row },
        (None, Some(cause)) => CheckRow { verdict: Verdict::Partial, cause, ..row },
        (None, None) => row,
    }
}
