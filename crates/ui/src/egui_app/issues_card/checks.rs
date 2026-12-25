//! The Checks tab of the Issues card (#5504, revD slice 10b): one row for
//! each check of the program - collision (tool, holder and rapids against
//! the part and the stock), machine travel, and fixture - with its result
//! as a glyph and a word: passed, failed, did not run, or (Fixture only) partly
//! checked, when a body was skipped (#6372). "Did not run" and "partly checked" are
//! never shown as passed: a check passes only when it judged every
//! operation (each has a current toolpath) and found nothing. The results
//! read live warnings (the same laws the post gate runs), the gate's
//! stock-sim clause for a collision
//! row that would pass (#6238: a gouge only the sim finds is stored on no
//! toolpath) and the machine's limit check
//! (`posting::machine_checks`, the status line's machine vote). The post
//! gate itself stays the one binding verdict; this tab never lifts it.
//! Provenance: our own code, specced from the revD mockups of 2026-11-29
//! (our design notes); no HSMWorks material involved.

use camcraft_app::{model, program_entry};
use egui::{RichText, Ui};

use super::check_class::{CheckClass, class};
use crate::egui_app::colorvision;
use crate::egui_app::theme::Tokens;
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// The checks, in the order the tab lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Check {
    Collision,
    Travel,
    Fixture,
}

impl Check {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Check::Collision => "Collision",
            Check::Travel => "Machine travel",
            Check::Fixture => "Fixture",
        }
    }
}

/// A check's result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Passed,
    Failed,
    DidNotRun,
    /// #6372: judged, no hit, but at least one body was not checked. Words and
    /// look only: no gate reads this word (the post gate reads the document).
    Partial,
}

impl Verdict {
    /// The result as a word, never as a colour alone.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Verdict::Passed => "passed",
            Verdict::Failed => "failed",
            Verdict::DidNotRun => "did not run",
            Verdict::Partial => "partly checked",
        }
    }

    pub(crate) fn glyph(self) -> &'static str {
        match self {
            Verdict::Passed => "\u{2714}",
            Verdict::Failed => "\u{2716}",
            Verdict::DidNotRun => "\u{25cb}",
            Verdict::Partial => "\u{25d0}",
        }
    }
}

/// One Checks row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CheckRow {
    pub(crate) check: Check,
    pub(crate) verdict: Verdict,
    /// What it found, or why it did not run.
    pub(crate) cause: String,
}

/// What the operations' toolpaths say: how many there are, how many have a
/// current path, and the operations whose path a check convicts.
#[derive(Default)]
struct Paths {
    ops: usize,
    /// Suppressed operations: out of the program, so not judged (#6583).
    suppressed: usize,
    current: usize,
    /// The setup of each operation the checks judged (#6372).
    judged_setups: Vec<Option<String>>,
    collision: Vec<String>,
    fixture: Vec<String>,
}

fn paths(state: &State) -> Paths {
    let w = &state.world;
    let mut p = Paths::default();
    for (name, e) in program_entry::sequence(w) {
        if !model::is_operation(w, &e) || program_entry::is_entry(w, &e) {
            continue;
        }
        // A suppressed operation is out of the program: it does not count as
        // judged, but a hit on its path still fails the row.
        let suppressed = camcraft_app::active_program::is_suppressed(w, &e);
        if suppressed {
            p.suppressed += 1;
        } else {
            p.ops += 1;
        }
        let word = OperationState::read(state, &e).word;
        if !matches!(word, Word::UpToDate | Word::Review | Word::PostRefused | Word::Incomplete) {
            continue;
        }
        // One exhaustive classification (`check_class`): every warning that
        // stops the post fails a row or leaves its operation unjudged.
        // #6123: the live warnings, as the op word and the post read them.
        let live = camcraft_app::operation::first_traverse_entity_warnings(w, &e);
        let any = |c: CheckClass| live.iter().any(|x| x.blocks_post() && class(x) == c);
        let (hit, fix, unjudged) = (any(CheckClass::Collision), any(CheckClass::Fixture), any(CheckClass::Unjudged));
        if !unjudged && !suppressed {
            p.current += 1;
            p.judged_setups.push(model::operation_of(w, &e).and_then(|o| o.setup));
        }
        if hit {
            p.collision.push(name.clone());
        }
        if fix {
            p.fixture.push(name);
        }
    }
    p
}

/// "Contour1", "Contour1, Pocket1", "Contour1 and 3 more".
fn names(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a}, {b}"),
        [a, rest @ ..] => format!("{a} and {} more", rest.len()),
    }
}

const SUPPRESSED_CAUSE: &str = "Every operation is suppressed: nothing to check.";

/// Why a check that found nothing still did not judge everything, if so.
fn coverage(p: &Paths) -> Option<String> {
    if p.ops == 0 && p.suppressed > 0 {
        Some(SUPPRESSED_CAUSE.to_owned())
    } else if p.ops == 0 {
        Some("No operation to check.".to_owned())
    } else if p.current == 0 {
        Some("No operation has a current toolpath.".to_owned())
    } else if p.current < p.ops {
        Some(format!("{} of {} operations have no current toolpath.", p.ops - p.current, p.ops))
    } else {
        None
    }
}

fn from_hits(check: Check, hits: &[String], p: &Paths, what: &str) -> CheckRow {
    if !hits.is_empty() {
        return CheckRow { check, verdict: Verdict::Failed, cause: format!("{what} in {}.", names(hits)) };
    }
    match coverage(p) {
        Some(why) => CheckRow { check, verdict: Verdict::DidNotRun, cause: why },
        None => CheckRow { check, verdict: Verdict::Passed, cause: format!("Every operation judged; no {what}.") },
    }
}

/// #6238: a collision row that would pass is judged by the post gate's
/// stock-sim clause too (`posting::sim_clause`, the same run the gate
/// reads), as the stored warnings never carry a gouge only the sim finds.
/// A refusal the sim could not judge did not run; any other refusal (a
/// gouge, a cut into a kept part) fails the row with the gate's own text.
/// The sim runs only when every operation is judged and clean, and only
/// when the cached rows' inputs change: its one reading is shared with the
/// Issues card's sim rows (`sim_rows`).
fn with_sim(state: &State, row: CheckRow) -> CheckRow {
    if row.verdict != Verdict::Passed {
        return row;
    }
    let check = row.check;
    let sim = super::sim_rows::clause(state).unwrap_or_else(|| std::sync::Arc::new(camcraft_app::posting::sim_clause(&state.world)));
    let sim = camcraft_app::posting::SimClause::clone(&sim);
    match sim.problem {
        Some(p) if p.starts_with(camcraft_app::posting::NOT_JUDGED) => {
            CheckRow { check, verdict: Verdict::DidNotRun, cause: format!("The post gate refuses: {p}.") }
        }
        Some(p) => CheckRow { check, verdict: Verdict::Failed, cause: format!("The post gate refuses: {p}.") },
        None => match sim.not_judged {
            Some(line) => CheckRow { cause: format!("{} Note: {line}.", row.cause), ..row },
            None => row,
        },
    }
}

/// #7058: a passing collision row names the housing gaps the source
/// reports. The Checks tab read no `fixture_housing` line, so a pass could
/// sit beside an unchecked spindle housing without saying so. The note is
/// the source's own coverage line (`fixture_housing::housing_not_judged`,
/// the same line the post verdict shows), appended as a note; the verdict
/// stays the row's own.
fn with_housing(state: &State, row: CheckRow) -> CheckRow {
    if row.verdict != Verdict::Passed {
        return row;
    }
    match camcraft_app::fixture_housing::housing_not_judged(&state.world) {
        Some(line) => CheckRow { cause: format!("{} Note: {line}.", row.cause), ..row },
        None => row,
    }
}

/// The machine travel row: the machine's limit check over the program.
fn travel_row(state: &State, p: &Paths) -> CheckRow {
    let check = Check::Travel;
    // #6583: no program (no operation, or all suppressed) is no input, not a
    // refusal of the check: the row did not run, whatever the machine is.
    if let Some(why) = camcraft_app::active_program::membership(&state.world).refusal() {
        let cause = if why == camcraft_app::active_program::NO_OPERATIONS { "No operation to check." } else { SUPPRESSED_CAUSE };
        return CheckRow { check, verdict: Verdict::DidNotRun, cause: cause.to_owned() };
    }
    let checks = camcraft_app::posting::machine_checks(&state.world);
    if checks.is_empty() {
        return CheckRow { check, verdict: Verdict::DidNotRun, cause: "No machine: the travel limits are not known.".to_owned() };
    }
    let (mut problems, mut notes) = (Vec::new(), Vec::new());
    for (_, c) in checks {
        match c {
            Ok(c) => {
                problems.extend(c.problems);
                notes.extend(c.notes);
            }
            Err(err) => return CheckRow { check, verdict: Verdict::Failed, cause: format!("The check refused: {err}.") },
        }
    }
    if let Some(first) = problems.first() {
        let more = if problems.len() > 1 { format!(" (+{} more)", problems.len() - 1) } else { String::new() };
        return CheckRow { check, verdict: Verdict::Failed, cause: format!("{first}{more}") };
    }
    // Each setup is judged against its own machine: a setup with none was
    // not judged, so the program's travel did not run for it.
    let (missing, setups) = setups_without_machine(state);
    if missing > 0 {
        let cause = format!("{missing} of {setups} setups have no machine: their travel was not checked.");
        return CheckRow { check, verdict: Verdict::DidNotRun, cause };
    }
    if let Some(why) = coverage(p) {
        return CheckRow { check, verdict: Verdict::DidNotRun, cause: why };
    }
    if !notes.is_empty() {
        return CheckRow { check, verdict: Verdict::DidNotRun, cause: format!("Within limits, but not judged: {}.", notes.join("; ")) };
    }
    CheckRow { check, verdict: Verdict::Passed, cause: "Every move is within the machine's limits.".to_owned() }
}

/// How many setups have no machine to judge them against, of how many (the
/// implicit setup counts as one). A named machine that did not load is no
/// machine: nothing judged that setup.
fn setups_without_machine(state: &State) -> (usize, usize) {
    let w = &state.world;
    let names = camcraft_app::setup::names(w);
    let ctxs: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    let missing = ctxs.iter().filter(|ctx| camcraft_app::setup_mount::machine_of(w, **ctx).1.is_none()).count();
    (missing, ctxs.len())
}

/// #6238: whether the collision row passes on the live warnings alone
/// (every operation judged, no hit): only then does the stock sim judge it.
pub(crate) fn collision_passes(state: &State) -> bool {
    let p = paths(state);
    from_hits(Check::Collision, &p.collision, &p, "collision").verdict == Verdict::Passed
}

/// The three rows, in order.
#[cfg(test)]
pub(crate) fn collect(state: &State) -> Vec<CheckRow> {
    collect_covered(state).0
}

/// The rows and the bodies the Fixture row covered (#6372).
pub(crate) fn collect_covered(state: &State) -> (Vec<CheckRow>, super::fixture_cover::Coverage) {
    let p = paths(state);
    let collision = with_housing(state, with_sim(state, from_hits(Check::Collision, &p.collision, &p, "collision")));
    let travel = travel_row(state, &p);
    let fixture = if p.fixture.is_empty() && setups_without_machine(state).0 > 0 {
        CheckRow { check: Check::Fixture, verdict: Verdict::DidNotRun, cause: "No machine: no fixture to check against.".to_owned() }
    } else {
        from_hits(Check::Fixture, &p.fixture, &p, "fixture collision")
    };
    let cover = super::fixture_cover::of(state, &p.judged_setups, fixture.verdict);
    // #6372: a pass that skipped a body is "partly checked", never "passed".
    let fixture = match cover.partial_cause() {
        Some(cause) if fixture.verdict == Verdict::Passed => CheckRow { verdict: Verdict::Partial, cause, ..fixture },
        _ => fixture,
    };
    let fixture = super::seat_rows::judged(state, fixture); // #8305
    let fixture = super::gap_rows::judged(state, fixture); // #8329
    (vec![collision, travel, fixture], cover)
}

/// The tab's label: "Checks", or "Checks · 1 failed".
pub(crate) fn label(rows: &[CheckRow]) -> String {
    let failed = rows.iter().filter(|r| r.verdict == Verdict::Failed).count();
    if failed > 0 { format!("Checks \u{b7} {failed} failed") } else { "Checks".to_owned() }
}

/// Draw the Checks tab's rows.
pub(crate) fn draw(ui: &mut Ui, state: &State, rows: &[CheckRow], pal: &Tokens) {
    let inks = colorvision::text_inks(ui, &state.session_prefs);
    for row in rows {
        let ink = match row.verdict {
            Verdict::Passed => pal.text,
            Verdict::Failed => inks.error,
            Verdict::DidNotRun | Verdict::Partial => inks.warn,
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} {}", row.verdict.glyph(), row.verdict.word())).color(ink).strong());
            ui.label(RichText::new(row.check.title()).color(pal.text).strong());
            if row.check == Check::Fixture {
                let cover = &state.checks_cache.cover;
                ui.label(RichText::new(format!("({})", cover.cover().short())).color(pal.text_dim)).on_hover_text(cover.names_text());
            }
            let cause = egui::Label::new(RichText::new(row.cause.as_str()).color(pal.text_dim));
            let cause = if row.verdict == Verdict::Failed { cause.wrap() } else { cause.truncate() };
            ui.add(cause).on_hover_text(row.cause.as_str());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_passes_only_when_it_judged_every_operation() {
        let some = Paths { ops: 3, current: 2, ..Paths::default() };
        let all = Paths { ops: 3, current: 3, ..Paths::default() };
        let none = Paths::default();
        assert_eq!(from_hits(Check::Collision, &[], &some, "collision").verdict, Verdict::DidNotRun);
        assert_eq!(from_hits(Check::Collision, &[], &none, "collision").verdict, Verdict::DidNotRun);
        assert_eq!(from_hits(Check::Collision, &[], &all, "collision").verdict, Verdict::Passed);
        let hit = from_hits(Check::Collision, &["Pocket1".to_owned()], &some, "collision");
        assert_eq!(hit.verdict, Verdict::Failed, "a hit fails the check even when others did not run");
        assert!(hit.cause.contains("Pocket1"), "{hit:?}");
    }
}
