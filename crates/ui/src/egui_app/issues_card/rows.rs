//! The rows of the Issues card (#5503, revD slice 10): one row for each
//! open issue of the document, each with its level, its cause in one
//! sentence and one fix. The operation rows read the one derived operation
//! state (#5488, `OperationState`), the same source as the Browser rows,
//! the Browser pill and the Properties band, so no two surfaces disagree.
//! A row only reports: the post gate decides alone, and a row that says
//! "failed" stays until the gate passes.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::{model, program_entry, setup, setup_mount};

use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// How much a row asks of the user, in the order the card lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// The post refuses, or the tool law blocks the operation.
    Failed,
    /// The toolpath is older than its inputs.
    Stale,
    /// Current, with warnings to read before the post.
    Review,
    /// Information: a check that cannot run, an entry note.
    Note,
}

impl Level {
    /// The word beside the glyph: the level never shows as a colour alone.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Level::Failed => "failed",
            Level::Stale => "stale",
            Level::Review => "review",
            Level::Note => "note",
        }
    }
}

/// The one fix of a row: an existing command or the page that fixes the
/// cause. The card adds no command of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fix {
    /// Generate the operation again (`CommandKind::GenerateOperation`).
    Regenerate(String),
    /// Open the operation's page, where its Tool row is.
    ChooseTool(String),
    /// Open the operation's page, where its warnings are.
    Open(String),
    /// #6442: open the operation at the field its refusal names (no value written).
    Correct(String),
    /// Open the setup's Machine page (`""`: the implicit setup).
    ChooseMachine(String),
    /// Open the setup's Post page (`""`: the implicit setup, #6132).
    ChoosePost(String),
    /// #6385: open the setup's WCS page, where its work offset is picked.
    ChooseOffset(String),
    /// Open the "Post refused" details notice.
    ShowRefusal,
    /// The tool library window, where the cause is (#6300): the site's key.
    ToolLibrary(String),
    /// Select the fixture, whose page says how its steel is judged.
    ShowFixture(String),
    /// #5955: open the "Import failed" notice again.
    ShowImportFailure,
    /// Open the setup's Post page, where the separation cut length is (#6384).
    SetSeparation(String),
    /// #6238: open the Checks tab, where the stock-sim verdict is.
    ShowChecks,
    /// #6300: open the model page, where its alignment pick is.
    ShowModel(String),
    /// #6303: open the Settings window, where a pick or Apply retries the
    /// preferences write.
    OpenSettings,
    /// Remove one reason's row from Issues.
    Dismiss(crate::status_reasons::ReasonId),
    /// #6387: the geometry that the operation machines is gone. Open the
    /// operation, where the geometry is chosen again.
    Reselect(String),
    /// #6300: open the setup's Settings page, where its stock source is set.
    ShowStockSource(String),
    /// #8305: seat the fixture at the stock again; or the part hangs in it at this height. #8329: the gap under a fixture is right.
    SeatFixture(String), ConfirmHang(String), ConfirmHeld(String), ConfirmSeat(String), ConfirmGap(String),
}

impl Fix {
    /// The button's words.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Fix::Regenerate(_) => "Regenerate",
            Fix::ChooseTool(_) => "Choose tool",
            Fix::Open(_) => "Show warnings",
            Fix::Correct(_) => "Show field",
            Fix::ChooseMachine(_) => "Choose machine",
            Fix::ChoosePost(_) => "Choose post",
            Fix::ChooseOffset(_) => "Choose offset",
            Fix::ShowRefusal => "Show refusal",
            Fix::ToolLibrary(_) => "Open tool library",
            Fix::ShowFixture(_) => "Show fixture",
            Fix::ShowImportFailure => "Show details",
            Fix::SetSeparation(_) => "Set separation",
            Fix::ShowChecks => "Show checks",
            Fix::ShowModel(_) => "Show model",
            Fix::OpenSettings => "Open settings",
            Fix::Dismiss(_) => "Dismiss",
            Fix::Reselect(_) => "Choose geometry",
            Fix::ShowStockSource(_) => "Show stock source",
            Fix::SeatFixture(_) => "Seat on the stock", Fix::ConfirmHang(_) => "Part hangs here", Fix::ConfirmHeld(_) => "Held by something else", Fix::ConfirmSeat(_) => "I checked the seat", Fix::ConfirmGap(_) => "Gap is right",
        }
    }
}

/// One open issue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IssueRow {
    pub(crate) level: Level,
    /// The cause in one sentence.
    pub(crate) cause: String,
    pub(crate) fix: Fix,
    /// The operation this row is about, when `fix` alone does not name it
    /// (for example a machine misfit routing to `Fix::ChooseMachine`).
    pub(crate) op: Option<String>,
}

impl IssueRow {
    /// The operation this row is about, when it is one's.
    pub(crate) fn operation(&self) -> Option<&str> {
        self.op.as_deref().or(match &self.fix {
            Fix::Regenerate(n) | Fix::ChooseTool(n) | Fix::Open(n) | Fix::Correct(n) => Some(n.as_str()),
            Fix::ChooseMachine(_) | Fix::ChoosePost(_) | Fix::ChooseOffset(_)
            | Fix::ShowModel(_)
            | Fix::ShowRefusal
            | Fix::ShowFixture(_) | Fix::ConfirmGap(_) | Fix::SeatFixture(_) | Fix::ConfirmHang(_) | Fix::ConfirmHeld(_) | Fix::ConfirmSeat(_)
            | Fix::ShowImportFailure
            | Fix::ShowChecks
            | Fix::SetSeparation(_)
            | Fix::OpenSettings
            | Fix::Dismiss(_)
            | Fix::ToolLibrary(_)
            | Fix::ShowStockSource(_)
            // #6387: the row of a lost selection names its operation in `op`.
            | Fix::Reselect(_) => None,
        })
    }

    /// What the row is about, for its fields: the operation, the setup or
    /// the post. `None` for the implicit setup.
    pub(crate) fn subject(&self) -> Option<&str> {
        self.operation().or(match &self.fix {
            Fix::ChooseMachine(s) | Fix::ChoosePost(s) | Fix::ChooseOffset(s) | Fix::ShowStockSource(s) => Some(s.as_str()).filter(|s| !s.is_empty()),
            Fix::ShowRefusal => Some("Post"),
            Fix::ToolLibrary(site) => Some(site.as_str()),
            Fix::ShowFixture(n) | Fix::ShowModel(n) | Fix::ConfirmGap(n) | Fix::SeatFixture(n) | Fix::ConfirmHang(n) | Fix::ConfirmHeld(n) | Fix::ConfirmSeat(n) => Some(n),
            Fix::ShowImportFailure => Some("Import"),
            Fix::SetSeparation(s) => Some(s.as_str()).filter(|s| !s.is_empty()),
            Fix::ShowChecks => Some("Post"),
            Fix::OpenSettings => Some("Preferences"),
            Fix::Dismiss(id) => id.area(),
            Fix::Reselect(n) => Some(n.as_str()),
            Fix::Regenerate(_) | Fix::ChooseTool(_) | Fix::Open(_) | Fix::Correct(_) => None,
        })
    }

    /// A key that stays with the row between frames (its open state).
    pub(crate) fn key(&self) -> String {
        // Dismissible events can share the same cause, so hash the event ID as well.
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.cause.hash(&mut h);
        if let Fix::Dismiss(id) = &self.fix {
            id.hash(&mut h);
        }
        format!("{}:{}:{}:{:016x}", self.fix.label(), self.subject().unwrap_or_default(), self.level.word(), h.finish())
    }
}

fn row(level: Level, cause: String, fix: Fix) -> IssueRow {
    IssueRow { level, cause, fix, op: None }
}

fn op_row(level: Level, op: String, cause: String, fix: Fix) -> IssueRow {
    IssueRow { level, cause, fix, op: Some(op) }
}

/// The row of one operation, `None` when it needs nothing. A never
/// generated operation is no issue: generating it is the next step of the
/// work, and the Browser row says "never".
fn operation_row(state: &State, name: &str, e: &flecs_ecs::prelude::Entity) -> Option<IssueRow> {
    let w = &state.world;
    let st = OperationState::read(state, e);
    let name = name.to_owned();
    Some(match st.word {
        Word::Blocked => {
            let why = st.blocked.unwrap_or_else(|| "the tool law refuses it".to_owned());
            let fix = if st.misfit {
                let setup = model::operation_of(w, e).and_then(|op| op.setup).unwrap_or_default();
                Fix::ChooseMachine(setup)
            } else {
                Fix::ChooseTool(name.clone())
            };
            op_row(Level::Failed, name.clone(), format!("{name} failed: {why}"), fix)
        }
        Word::PostRefused => {
            let line = st.refusal_line().unwrap_or_default();
            op_row(Level::Failed, name.clone(), format!("{name}: the post refuses it - {line}.{}", crate::operation_state::chip_tail(state, e)), Fix::Open(name))
        }
        // #4480: a refused generation stands as a failure of the operation,
        // with the generator's own reason; generating again is the fix.
        Word::Failed => {
            let why = st.failure.unwrap_or_else(|| "its generation was refused".to_owned());
            let fix = super::refusal_field::fix_of(w, e, name.clone(), st.failure_field.as_deref());
            op_row(Level::Failed, name.clone(), format!("{name} failed: {why}"), fix)
        }
        Word::Stale => {
            let words = super::stale_reason_cache::words_of(state, e, &name);
            let count = st.warning_count_text();
            let tail = if count.is_empty() { String::new() } else { format!(" \u{b7} {count}") };
            let facts = format!("{} moves cached, not current{tail}", st.moves);
            // #6185: the band is the word alone; the warning lines and the
            // struck-fixture lines that it showed follow the cause here.
            let stamp = model::operation_of(w, e).and_then(|o| o.stamp);
            let lines = super::stale_lines::lines_of(state, &name, stamp, st.warnings, st.moves);
            let more: String = lines.iter().map(|l| format!("\n{l}")).collect();
            // #6387: the lead sentence and the fix come from the edit state.
            let (lead, fix) = super::edit_words::lead_and_fix(&name, &words);
            op_row(Level::Stale, name, format!("{lead} The old path shows as not current ({facts}).{more}{}", crate::operation_state::chip_tail(state, e)), fix)
        }
        // #5942, #7072: the path is correct but leaves material uncut; the line names what and where.
        Word::Incomplete => {
            let line = st.incomplete_detail().unwrap_or_default();
            row(Level::Review, format!("{name}: {line}. See the path notes.{}", crate::operation_state::chip_tail(state, e)), Fix::Open(name))
        }
        Word::Review => super::entry_lines::review_row(state, e, name, &st),
        Word::Never | Word::UpToDate => return None,
    })
}

/// The rows of the setups: a setup without a machine, or a setup whose
/// built-in post differs from its mounted machine's named post (#6132).
fn setup_rows(state: &State, out: &mut Vec<IssueRow>) {
    let w = &state.world;
    let names = setup::names(w);
    let contexts: Vec<Option<&str>> =
        if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    let many = contexts.len() > 1;
    for ctx in contexts {
        let (path, machine) = setup_mount::machine_of(w, ctx);
        if machine.is_none() && path.is_empty() {
            let which = match ctx {
                Some(n) if many => format!(" for {n}"),
                _ => String::new(),
            };
            let cause = format!("No machine{which}: travel and fixture checks did not run. They are not passed.");
            out.push(row(Level::Note, cause, Fix::ChooseMachine(ctx.unwrap_or_default().to_owned())));
            continue;
        }
        let post = setup_mount::post_of(w, ctx);
        if let Some(msg) = camcraft_app::posting::post_mismatch_warning(&machine, Some(&post), "") {
            let cause = match ctx {
                Some(n) if many => format!("{n}: {msg}"),
                _ => msg,
            };
            out.push(row(Level::Note, cause, Fix::ChoosePost(ctx.unwrap_or_default().to_owned())));
        }
    }
}

/// The row of a refused post, while its window stands.
fn refusal_row(state: &State) -> Option<IssueRow> {
    let r = state.post_refusal.as_ref()?;
    // The whole reason, its lines joined: a refusal is never cut to its
    // first line. A closing full stop goes, as the sentence adds its own.
    let shown = r.shown();
    let whole = shown.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    let whole = whole.trim_end_matches('.');
    let since = if r.doc_version == state.doc_version { "" } else { " The document has changed since." };
    Some(row(Level::Failed, format!("Post refused: {whole}. Nothing was written.{since}"), Fix::ShowRefusal))
}

/// #5955: the row of a failed import, until an import lands or the
/// document is switched.
fn import_row(state: &State) -> Option<IssueRow> {
    let f = state.import_failure().as_ref()?;
    Some(row(Level::Failed, f.cause(), Fix::ShowImportFailure))
}

/// Every open issue of the document, the most urgent first (program order within one level).
pub(crate) fn collect(state: &State) -> Vec<IssueRow> {
    let w = &state.world;
    let mut out = Vec::new();
    out.extend(refusal_row(state));
    out.extend(import_row(state));
    for (name, e) in program_entry::sequence(w) {
        if model::is_operation(w, &e) && !program_entry::is_entry(w, &e) {
            out.extend(operation_row(state, &name, &e));
        }
    }
    // #6185: the cached lines of an operation that is no longer Stale go.
    let live: Vec<String> = out.iter().filter(|r| r.level == Level::Stale).filter_map(|r| r.subject().map(str::to_owned)).collect();
    state.checks_cache.stale_lines.retain(&live);
    setup_rows(state, &mut out);
    super::fixture_box_rows::collect(state, &mut out);
    out.extend(super::seat_rows::rows(state)); // #8305
    out.extend(super::gap_rows::rows(state)); // #8329
    super::setup_refusals::collect(state, &mut out);
    super::thread_fit_rows::collect(state, &mut out);
    super::sim_rows::collect(state, &mut out);
    out.extend(super::machine_reasons::rows(state));
    out.extend(super::page_reasons::rows(state));
    out.extend(super::tool_library_reasons::rows(state));
    super::separation_reason::collect(state, &mut out);
    out.extend(super::stock_reasons::rows(state));
    super::stock_corner_row::collect(state, &mut out);
    out.extend(super::prefs_reasons::rows(state)); // #6303: a failed preferences write
    out.extend(super::status_reasons::rows(state)); // #6300 A: failed actions
    rest_pocket_draft_rows(state, &mut out);
    super::apply_reasons::collect(state, &mut out);
    out.extend(crate::egui_app::post_dialog_tabs::post_verdict::issue_row(state, &out)); // #7037: the Post dialog's hold, last
    out.sort_by_key(|r| r.level);
    out
}

/// #6846: refusal reasons for the open rest-pocket draft live in the Issues
/// card while the rest-pocket page shows only the `Refused` state word.
fn rest_pocket_draft_rows(state: &State, out: &mut Vec<IssueRow>) {
    if state.op_ui.name.is_empty() {
        return;
    }
    let camcraft_app::operation::OpParams::Pocket { strategy, rest: Some(_), links, .. } = &state.op_ui.params else {
        return;
    };
    let op = &state.op_ui.name;
    if *strategy == camcraft_app::machining2d::PocketStrategy::Adaptive {
        out.push(row(Level::Failed, camcraft_app::operation::POCKET_ADAPTIVE_RETIRED.to_owned(), Fix::Open(op.clone())));
    }
    if let Err(err) = camcraft_app::machining2d::rest_strategy(*strategy) {
        let text = match &err {
            camcraft_app::machining2d::GenError::Invalid(s)
            | camcraft_app::machining2d::GenError::Empty(s) => s.clone(),
            camcraft_app::machining2d::GenError::At { msg, .. }
            | camcraft_app::machining2d::GenError::Ghosted { msg, .. } => msg.clone(),
            other => other.to_string(),
        };
        out.push(row(Level::Failed, text, Fix::Open(op.clone())));
    }
    if links.approach.predrilled {
        out.push(row(Level::Failed, camcraft_app::operation::REST_PREDRILLED.to_owned(), Fix::Open(op.clone())));
    }
}

/// The counts of each level: the pill's text and the tab's number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    /// Failed operations: blocked, post refused, or Failed (a stored
    /// generation failure, #4480). The Browser chip shows the first two as
    /// blocked and post refused, and Failed as its own "N failed" part.
    pub(crate) failed: usize,
    /// A standing "Post refused" window, its own item: it is not one more
    /// failed operation, and it is never left out of the pill.
    pub(crate) refused: usize,
    pub(crate) stale: usize,
    pub(crate) review: usize,
    pub(crate) notes: usize,
}

impl Counts {
    pub(crate) fn from_rows(rows: &[IssueRow]) -> Self {
        let mut c = Self::default();
        for r in rows {
            match r.level {
                Level::Failed if r.fix == Fix::ShowRefusal => c.refused += 1,
                Level::Failed => c.failed += 1,
                Level::Stale => c.stale += 1,
                Level::Review => c.review += 1,
                Level::Note => c.notes += 1,
            }
        }
        c
    }

    /// The counts of a fresh collect (tests; the pill reuses its own rows).
    #[cfg(test)]
    pub(crate) fn of(state: &State) -> Self {
        Self::from_rows(&collect(state))
    }

    pub(crate) fn total(self) -> usize {
        self.failed + self.refused + self.stale + self.review + self.notes
    }

    /// "1 failed · 1 refused · 1 stale · 1 note", or empty with no issue.
    pub(crate) fn text(self) -> String {
        let note = if self.notes == 1 { "note" } else { "notes" };
        [(self.failed, "failed"), (self.refused, "refused"), (self.stale, "stale"), (self.review, "to review"), (self.notes, note)]
            .iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, word)| format!("{n} {word}"))
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }
}
