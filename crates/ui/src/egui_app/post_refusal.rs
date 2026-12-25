//! #265: a refused post keeps its reason on screen.
//!
//! The refusal is kept in [`State::post_refusal`] until a later post
//! succeeds or the document is switched (New, Open). An edit does not lift
//! it: the words say the document has changed since, so the reason is
//! never presented as current when it may not be. #5955: it shows as a kit
//! toast over the view with no lifetime and no close (it never times out
//! and never hides), its whole text stays in the Issues card, and its
//! Details are the kit's `Confirm` notice with OK.
//! Provenance: our own UI law (AGENTS.md: refusals are visible) over the
//! SolidCraft kit's public toast and `Confirm`.

use std::path::PathBuf;

use camcraft_app::posting::Refusal;
use egui::{Id, RichText, ScrollArea};
use solidcraft_ui_kit::{Action, Confirm, Tone};

use crate::state::State;

mod summary;
pub(crate) mod words;

/// The notice's title, the words the toast starts with.
pub(crate) const TITLE: &str = "Post refused";
/// The note once the document has changed after the refusal.
pub(crate) const CHANGED_NOTE: &str = "The document has changed since this post was refused - post again to check it.";
/// How tall the findings grow before they scroll, so a refusal that names
/// many blocked moves stays a notice that fits the window.
const REASON_MAX_HEIGHT: f32 = 240.0;
/// The longest cause the toast shows; the whole text is in Details and in
/// the Issues card.
pub(crate) const TOAST_CAUSE_CHARS: usize = 160;

/// One refused post: the reason the gate gave, and what it judged.
#[derive(Clone, Debug)]
pub struct PostRefusal {
    /// The file the post would have written. The gate writes nothing on
    /// refusal, so a program already at this path is unchanged.
    pub path: PathBuf,
    /// The gate's reason. The status line says only "Post refused"; the
    /// reason is here and in the Issues card.
    pub reason: String,
    /// [`State::doc_version`] when the post was refused. Once the
    /// document moves on, the reason may no longer hold.
    pub doc_version: u64,
    summary: Option<summary::Summary>,
    /// The Details notice stands (the toast's Details, the Issues card's
    /// "Show refusal").
    pub(crate) details_open: bool,
}

impl PostRefusal {
    pub(crate) fn new(state: &State, path: PathBuf, refusal: impl Into<Refusal>) -> Self {
        let refusal = refusal.into();
        let summary = summary::from_refusal(&state.world, &refusal);
        Self { path, reason: refusal.reason, doc_version: state.doc_version, summary, details_open: false }
    }

    /// Open the Details notice (the Issues card's "Show refusal", #5503).
    pub(crate) fn recall(&mut self) {
        self.details_open = true;
    }

    fn file(&self) -> String {
        self.path.file_name().map_or_else(|| self.path.display().to_string(), |n| n.to_string_lossy().into_owned())
    }

    /// The whole reason in the words that the window shows ([`words::shop_text`]).
    pub(crate) fn shown(&self) -> String {
        words::shop_text(&self.reason)
    }

    /// The toast's words: the cause (the summary's, else the reason's
    /// first line, cut), where nothing was written, and the changed note.
    pub(crate) fn toast_text(&self, doc_version: u64) -> String {
        let cause = self
            .summary
            .as_ref()
            .and_then(|s| s.cause.clone())
            .unwrap_or_else(|| self.shown().lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_owned());
        let cause = if cause.chars().count() > TOAST_CAUSE_CHARS {
            format!("{}\u{2026}", cause.chars().take(TOAST_CAUSE_CHARS).collect::<String>())
        } else {
            cause
        };
        let cause = cause.trim_end_matches('.');
        let since = if self.doc_version == doc_version { "" } else { " The document has changed since." };
        format!("{TITLE}: {cause}. Nothing was written to {}.{since}", self.file())
    }
}

/// The Details notice: the kit's `Confirm` with the cause, its fix, the
/// grouped findings and the whole gate report, and OK. OK and its close
/// end the notice, never the refusal.
pub(crate) fn details(ctx: &egui::Context, state: &mut State) {
    let doc_version = state.doc_version;
    let error_ink = super::colorvision::palette_of(&state.session_prefs).text_on(super::theme::current().ink).error;
    let Some(refusal) = state.post_refusal.as_mut().filter(|r| r.details_open) else {
        return;
    };
    super::icons::ensure_kit_icons();
    let file = refusal.file();
    let changed_since = refusal.doc_version != doc_version;
    let (closed, action) = Confirm::new(Id::unique("post-refusal"), "status_warning", TITLE)
        .tone(Tone::Danger)
        .actions("OK", "", None)
        .show(ctx, true, |ui| {
            if let Some(cause) = refusal.summary.as_ref().and_then(|summary| summary.cause.as_deref()) {
                // The kit's window cuts a plain label: every line wraps.
                ui.add(egui::Label::new(cause).wrap());
                ui.add(egui::Label::new(RichText::new(summary::FLUTE_FIX).strong()).wrap());
                ui.separator();
            }
            ScrollArea::vertical().max_height(REASON_MAX_HEIGHT).show(ui, |ui| {
                if let Some(summary) = &refusal.summary {
                    for finding in &summary.findings {
                        ui.add(egui::Label::new(RichText::new(finding).color(error_ink)).wrap());
                    }
                } else {
                    ui.add(egui::Label::new(RichText::new(refusal.shown()).color(error_ink)).wrap());
                }
                // The exact words of the gate, to copy into a report.
                ui.collapsing("Gate report", |ui| {
                    super::error_text::error_text(ui, error_ink, &refusal.reason);
                });
            });
            ui.add(egui::Label::new(format!("Nothing was written to {file}; a program already there is unchanged.")).wrap());
            if changed_since {
                ui.add(egui::Label::new(RichText::new(CHANGED_NOTE).weak()).wrap());
            }
        });
    if closed || action != Action::None {
        refusal.details_open = false;
    }
}
