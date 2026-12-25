//! The Jobs tab of the Issues card (#5504, revD slice 10b): one row for the
//! running generation (its operation, the time, the live percent of #4444
//! as a bar, or the step count and a sweeping bar when no total is known,
//! and Cancel), one row for each waiting generation (Cancel takes it out of
//! the queue), then the failed and refused operations, then the end of
//! each recent job. The failed and refused rows come from the one operation
//! state (#5488, #4480 `Word::Failed`), the same source as the Issues tab,
//! so the two tabs agree: an input edit, an undo, a delete or a good run
//! clears both at once. A failure that no state records (the worker
//! stopped, or the result was discarded) stays until the operation
//! generates again. A generated or cancelled job shows its end for a few
//! seconds only (`gen_worker::ended`). The card header shows
//! the running job on every tab ("Calculating Contour1 · 0:42", the bar,
//! Cancel), and the folded Issues pill shows it after its counts.
//! Cancel uses the cancel flag of #4444 (`GenJobs::cancel_running`): the
//! worker stops at its next cancel point and lands nothing; the old path
//! stays. Unlike the view overlay's Cancel, the waiting jobs go on. No
//! command and no project data: the queue is view state.
//! Provenance: our own code, specced from the revD mockups of 2026-11-29
//! (our design notes); no HSMWorks material involved.

use camcraft_app::{model, program_entry};
use egui::{Align, Layout, RichText, Sense, Ui, Vec2};

use crate::egui_app::colorvision;
use crate::egui_app::theme::Tokens;
use crate::egui_app::view_notices::post_card::post_row;
use crate::gen_worker::GenProgress;
use crate::gen_worker::ended::JobEnd;
use crate::operation_state::{OperationState, Word};
use crate::post_job::{PostEnd, PostProgress};
use crate::state::State;

/// The name of each Cancel button (one per row and the header's).
pub(crate) const CANCEL: &str = "Cancel";
/// The bar's width in row heights, and its height in item gaps.
const BAR_ROWS: f32 = 5.0;
const BAR_GAPS: f32 = 1.5;
/// The sweeping bar (no total known): one pass in this many seconds, the
/// segment this share of the track (as the view overlay's bar, #4444).
const SWEEP_SECS: f64 = 1.6;
const SWEEP_SHARE: f32 = 0.25;

/// What a Jobs row shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum JobKind {
    /// The generation on the worker, with its live progress.
    Running(GenProgress),
    /// Waiting in the queue, its place from 1.
    Queued(usize),
    /// The post that is checked or waits (#7054).
    Post(PostProgress),
    /// The last post ended so, how many seconds ago.
    PostEnded(PostEnd, f64),
    /// Ended, generated or cancelled, how many seconds ago (a short log
    /// item).
    Ended(JobEnd, f64),
    /// Failed or refused: it stands until its cause goes, never by a timer.
    Standing(Standing),
}

/// A standing failed or refused row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Standing {
    /// `Failed` or `Refused`.
    pub(crate) end: JobEnd,
    /// The cause, from the operation state (or the worker, when unrecorded).
    pub(crate) why: String,
    /// The Issues tab lists it too (it comes from the operation state).
    pub(crate) in_issues: bool,
}

/// One Jobs row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct JobRow {
    /// The operation's name.
    pub(crate) name: String,
    pub(crate) kind: JobKind,
}

/// What a click in the tab asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum JobAsk {
    /// Cancel the post in work (#7054).
    CancelPost,
    /// Cancel the running generation (the #4444 cancel).
    CancelRunning,
    /// Take this operation out of the queue.
    Unqueue(String),
}

/// The standing row of one operation, from its one state: the rows the
/// Issues tab lists as failed (#5503 `operation_row`).
fn standing_of(st: OperationState) -> Option<Standing> {
    let (end, why) = match st.word {
        Word::Failed => (JobEnd::Failed, st.failure.unwrap_or_else(|| "its generation was refused".to_owned())),
        Word::PostRefused => (JobEnd::Refused, format!("the post refuses its toolpath: {}", st.refusal_line().unwrap_or_default())),
        Word::Blocked => (JobEnd::Refused, st.blocked.unwrap_or_else(|| "the tool law refuses it".to_owned())),
        // #5942: an incomplete path is current and posts; it is no failed job.
        Word::Never | Word::Stale | Word::Incomplete | Word::Review | Word::UpToDate => return None,
    };
    Some(Standing { end, why, in_issues: true })
}

/// The rows: the running job, the queue in order, the standing failed and
/// refused operations (program order, then the unrecorded failures), then
/// the recent ends.
pub(crate) fn collect(state: &State) -> Vec<JobRow> {
    let w = &state.world;
    let mut out = Vec::new();
    if let Some(p) = state.post_progress() {
        out.push(JobRow { name: p.name.clone(), kind: JobKind::Post(p) });
    } else if let Some((end, ago)) = state.post_jobs.ended() {
        out.push(JobRow { name: "Post".into(), kind: JobKind::PostEnded(end, ago) });
    }
    if let Some(p) = state.gen_progress() {
        out.push(JobRow { name: p.name.clone(), kind: JobKind::Running(p) });
    }
    for (i, name) in state.gen_jobs.queued().into_iter().enumerate() {
        out.push(JobRow { name, kind: JobKind::Queued(i + 1) });
    }
    let mut standing = Vec::new();
    for (name, e) in program_entry::sequence(w) {
        if model::is_operation(w, &e)
            && !program_entry::is_entry(w, &e)
            && let Some(s) = standing_of(OperationState::read(state, &e))
        {
            out.push(JobRow { name: name.clone(), kind: JobKind::Standing(s) });
            standing.push(name);
        }
    }
    for lost in state.gen_jobs.lost() {
        // One row for each operation; a deleted one has none.
        if standing.contains(&lost.name) || model::find_by_name(w, &lost.name).is_none() {
            continue;
        }
        let s = Standing { end: JobEnd::Failed, why: lost.why.clone(), in_issues: false };
        out.push(JobRow { name: lost.name.clone(), kind: JobKind::Standing(s) });
    }
    for e in state.gen_jobs.ended() {
        out.push(JobRow { name: e.name, kind: JobKind::Ended(e.end, e.at.elapsed().as_secs_f64()) });
    }
    out
}

/// The counts of the tab: jobs in work (running and waiting), and the
/// standing failed and refused rows, each counted in its own word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct JobCounts {
    pub(crate) active: usize,
    pub(crate) failed: usize,
    pub(crate) refused: usize,
}

impl JobCounts {
    pub(crate) fn of(rows: &[JobRow]) -> Self {
        let mut c = Self::default();
        for r in rows {
            match &r.kind {
                JobKind::Post(_) | JobKind::Running(_) | JobKind::Queued(_) => c.active += 1,
                JobKind::Standing(s) if s.end == JobEnd::Refused => c.refused += 1,
                JobKind::Standing(_) => c.failed += 1,
                JobKind::PostEnded(..) | JobKind::Ended(..) => {}
            }
        }
        c
    }

    /// "Jobs 1", "Jobs 0 · 1 failed", "Jobs 0 · 1 failed · 1 refused": a
    /// failed or refused job is never only a colour.
    pub(crate) fn label(self) -> String {
        let mut out = format!("Jobs {}", self.active);
        for (n, word) in [(self.failed, "failed"), (self.refused, "refused")] {
            if n > 0 {
                out.push_str(&format!(" \u{b7} {n} {word}"));
            }
        }
        out
    }
}

/// "0:42", "12:05": the time a job has run.
pub(crate) fn clock(secs: f64) -> String {
    let s = if secs.is_finite() { secs.max(0.0) as u64 } else { 0 };
    format!("{}:{:02}", s / 60, s % 60)
}

/// "Calculating Contour1 · 0:42 · 42 %" (the amount only when known), and
/// "(2 of 3)" when more jobs wait.
pub(crate) fn running_text(p: &GenProgress) -> String {
    let count = if p.total > 1 { format!(" ({} of {})", p.index, p.total) } else { String::new() };
    let amount = p.amount_text();
    let amount = if amount.is_empty() { amount } else { format!(" \u{b7} {amount}") };
    format!("Calculating {}{count} \u{b7} {}{amount}", p.label, clock(p.secs))
}

/// The live bar: filled to the percent, or a sweeping segment when no total
/// is known. Drawn from the theme's track and accent.
fn bar(ui: &mut Ui, p: &GenProgress, pal: &Tokens) {
    let size = Vec2::new(pal.row_height * BAR_ROWS, pal.item_spacing_y * BAR_GAPS);
    let (track, _) = ui.allocate_exact_size(size, Sense::hover());
    let r = track.height() * 0.5;
    ui.painter().rect_filled(track, r, pal.overlay_track);
    let fill = match p.percent {
        Some(pc) => egui::Rect::from_min_size(track.min, Vec2::new(track.width() * f32::from(pc.min(100)) / 100.0, size.y)),
        None => {
            let seg = track.width() * SWEEP_SHARE;
            let phase = (p.secs / SWEEP_SECS).fract() as f32;
            let x0 = track.min.x + phase * (track.width() + seg) - seg;
            ui.ctx().request_repaint();
            egui::Rect::from_min_max(egui::pos2(x0.max(track.min.x), track.min.y), egui::pos2((x0 + seg).min(track.max.x), track.max.y))
        }
    };
    if fill.width() > 0.0 {
        ui.painter().rect_filled(fill, r, pal.accent);
    }
}

/// The header's readout at the right of the tab row, while a job runs:
/// text, bar, Cancel. Returns whether Cancel was clicked.
pub(crate) fn header(ui: &mut Ui, p: &GenProgress, pal: &Tokens) -> bool {
    let clicked = ui.button(CANCEL).on_hover_text(format!("Stop generating {}; its old toolpath stays", p.label)).clicked();
    bar(ui, p, pal);
    ui.label(RichText::new(running_text(p)).color(pal.accent));
    ui.ctx().request_repaint();
    clicked
}

/// Draw the Jobs tab's rows. Returns what a click asked for.
pub(crate) fn draw(ui: &mut Ui, state: &State, pal: &Tokens) -> Option<JobAsk> {
    let rows = collect(state);
    if rows.is_empty() {
        ui.label(RichText::new("No job runs or waits.").color(pal.text_dim));
        return None;
    }
    let inks = colorvision::text_inks(ui, &state.session_prefs);
    let mut ask = None;
    for row in &rows {
        // #7054: the post’s row shares the card’s layout.
        if let JobKind::Post(p) = &row.kind {
            if post_row(ui, p, CANCEL) {
                ask = Some(JobAsk::CancelPost);
            }
            continue;
        }
        ui.horizontal(|ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                match &row.kind {
                    JobKind::Running(p) => {
                        if ui.button(CANCEL).on_hover_text("Stop this generation; its old toolpath stays, the waiting jobs go on").clicked() {
                            ask = Some(JobAsk::CancelRunning);
                        }
                        bar(ui, p, pal);
                    }
                    JobKind::Queued(_) => {
                        if ui.button(CANCEL).on_hover_text("Take it out of the queue").clicked() {
                            ask = Some(JobAsk::Unqueue(row.name.clone()));
                        }
                    }
                    JobKind::Post(_) | JobKind::PostEnded(..) | JobKind::Ended(..) | JobKind::Standing(_) => {}
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let (word, ink, rest) = match &row.kind {
                        JobKind::Running(p) => {
                            let amount = p.amount_text();
                            let amount = if amount.is_empty() { amount } else { format!(" \u{b7} {amount}") };
                            ("\u{25b6} running", pal.accent, format!("{} \u{b7} {}{amount}", p.label, clock(p.secs)))
                        }
                        JobKind::Queued(n) => ("\u{23f8} waiting", pal.text_dim, format!("{} \u{b7} place {n} in the queue", row.name)),
                        JobKind::Post(_) => return, // drawn above
                        JobKind::PostEnded(end, ago) => {
                            let (glyph, word, ink, what) = match end {
                                PostEnd::Written => ("\u{2714}", "posted", pal.text, "the program is written"),
                                PostEnd::Cancelled => ("\u{25a0}", "cancelled", pal.text_dim, "nothing was written"),
                                PostEnd::Refused => ("\u{2716}", "refused", inks.error, "nothing was written - see Issues"),
                            };
                            return draw_ended(ui, glyph, word, ink, &ended_text(&row.name, what, *ago), false, pal);
                        }
                        JobKind::Ended(end, ago) => {
                            let (glyph, ink, what) = match end {
                                JobEnd::Cancelled => ("\u{25a0}", pal.text_dim, "the old toolpath stays"),
                                _ => ("\u{2714}", pal.text, "new toolpath"),
                            };
                            return draw_ended(ui, glyph, end.word(), ink, &ended_text(&row.name, what, *ago), false, pal);
                        }
                        JobKind::Standing(s) => {
                            return draw_ended(ui, "\u{2716}", s.end.word(), inks.error, &standing_text(&row.name, s), true, pal);
                        }
                    };
                    ui.label(RichText::new(word).color(ink).strong());
                    ui.add(egui::Label::new(RichText::new(rest).color(pal.text)).truncate());
                });
            });
        });
    }
    ask
}

/// The words of a short log item: "Contour1 · new toolpath · 0:03 ago".
fn ended_text(name: &str, what: &str, ago: f64) -> String {
    format!("{name} \u{b7} {what} \u{b7} {} ago", clock(ago))
}

/// The words of a standing row: "Contour1 · no new toolpath: <why> - see
/// Issues". An unrecorded failure has no Issues row, so its row carries
/// the whole cause and sends nowhere.
pub(crate) fn standing_text(name: &str, s: &Standing) -> String {
    let what = match s.end {
        JobEnd::Failed => format!("no new toolpath: {}", s.why),
        _ => s.why.clone(),
    };
    if s.in_issues { format!("{name} \u{b7} {what} - see Issues") } else { format!("{name} \u{b7} {what}") }
}

/// An ended row: glyph and word in their ink, then the words. A failed or
/// refused row wraps its whole cause and is never cut (as the Issues
/// rows); a short log item keeps one line.
fn draw_ended(ui: &mut Ui, glyph: &str, word: &str, ink: egui::Color32, rest: &str, whole: bool, pal: &Tokens) {
    ui.label(RichText::new(format!("{glyph} {word}")).color(ink).strong());
    let words = egui::Label::new(RichText::new(rest).color(pal.text));
    ui.add(if whole { words.wrap() } else { words.truncate() }).on_hover_text(rest);
}

/// Run what the tab asked for.
pub(crate) fn apply(state: &mut State, ask: JobAsk) {
    match ask {
        JobAsk::CancelPost => state.cancel_post(),
        JobAsk::CancelRunning => {
            if state.gen_jobs.batch.is_some() {
                // A "Regenerate all" batch: the existing cancel of the
                // whole batch; nothing was written, the old paths stay.
                state.cancel_generation();
            } else if let Some(name) = state.gen_jobs.cancel_running() {
                *state.status = format!("generation of {name} cancelled - its old toolpath stays");
            }
        }
        JobAsk::Unqueue(name) => {
            if state.gen_jobs.unqueue(&name) {
                *state.status = format!("generation of {name} taken out of the queue - its old toolpath stays");
            }
        }
    }
}

/// The folded pill's words for the running job: "Generating Contour1 42 %".
pub(crate) fn pill_text(state: &State) -> Option<String> {
    let p = state.gen_progress()?;
    let amount = p.amount_text();
    Some(if amount.is_empty() { format!("Generating {}", p.label) } else { format!("Generating {} {amount}", p.label) })
}
