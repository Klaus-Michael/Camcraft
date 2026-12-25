//! #5955: a failed import is told twice, as SolidCraft tells it: a row in
//! the Issues card that stays until an import lands or the document is
//! switched, and the kit's `Confirm` notice with the details and OK,
//! because the user started the import and waits for its result. OK ends
//! the notice, never the row; the row's "Show details" opens it again.
//! Provenance: our own UI law (failures go to the Issues card) over the
//! SolidCraft kit's public `Confirm`.

use egui::Id;
use solidcraft_ui_kit::{Action, Confirm, Tone};

use crate::state::State;

mod lead;

/// The notice's title.
pub(crate) const TITLE: &str = "Import failed";

/// One failed import: the file and the importer's reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportFailure {
    /// The file's name, as the user picked it.
    pub file: String,
    /// The importer's reason, whole.
    pub reason: String,
    /// The notice stands.
    pub(crate) notice_open: bool,
}

impl ImportFailure {
    pub(crate) fn new(file: String, reason: String) -> Self {
        Self { file, reason, notice_open: true }
    }

    /// The Issues card's cause sentence. A STEP solid refused for a gap leads
    /// with its readings (#7019), and the whole reason stays in the notice;
    /// each other failure gives its reason whole.
    pub(crate) fn cause(&self) -> String {
        if let Some(lead) = lead::lead(&self.reason) {
            return format!("Import of {} failed: {} The document is unchanged.", self.file, lead.sentence());
        }
        let reason = self.reason.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        format!("Import of {} failed: {}. The document is unchanged.", self.file, reason.trim_end_matches('.'))
    }
}

/// The notice: the kit's `Confirm` (warning tone) with the file, the
/// reason and OK.
pub(crate) fn notice(ctx: &egui::Context, state: &mut State) {
    let Some(failure) = state.import_failure_mut().as_mut().filter(|f| f.notice_open) else {
        return;
    };
    super::icons::ensure_kit_icons();
    let (closed, action) = Confirm::new(Id::unique("import-failure"), "status_warning", TITLE)
        .tone(Tone::Warning)
        .actions("OK", "", None)
        .show(ctx, true, |ui| {
            super::kit_prompt::message(ui, format!("{} could not be imported. The document is unchanged.", failure.file));
            match lead::lead(&failure.reason) {
                // #7019: the readings and the advice first; the kernel's
                // diagnostic, whole, one click away.
                Some(lead) => {
                    super::kit_prompt::message(ui, lead.sentence());
                    super::kit_prompt::message(ui, lead::ADVICE);
                    egui::CollapsingHeader::new("Kernel diagnostic")
                        .id_salt("import-failure-diagnostic")
                        .show(ui, |ui| super::kit_prompt::message(ui, failure.reason.clone()));
                }
                None => super::kit_prompt::message(ui, failure.reason.clone()),
            }
        });
    if closed || action != Action::None {
        failure.notice_open = false;
    }
}
