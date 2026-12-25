//! #6300 slice A (UI audit #6292 group A): a failure that the status line
//! used to explain now shows a state word ("... - see Issues"), and the
//! reason stands here, one entry for each area, until the same area works
//! again, the user dismisses the row, or a new document replaces it.
//! The area keys are fixed. Default machine notices follow the setup
//! that was created without a machine.
//! Provenance: our own code; no HSMWorks material involved.

use std::cell::{Ref, RefCell};
use std::collections::BTreeMap;

use camcraft_app::{model, setup, setup_mount};

use crate::state::State;

#[cfg(test)]
#[path = "status_reasons_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "status_reasons_windows_tests.rs"]
mod windows_tests;

/// The reasons of failed actions, by area ("Open", "Save", "Export", ...).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusReasons {
    by_area: BTreeMap<&'static str, String>,
    default_machine: RefCell<DefaultMachineNotices>,
    post_warning: Option<(crate::post_job::Stamp, Option<std::path::PathBuf>)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct DefaultMachineNotices {
    entries: BTreeMap<u64, DefaultMachineNotice>,
    checked_version: Option<u64>,
    #[cfg(test)]
    checks: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DefaultMachineNotice {
    setup: u64,
    name: String,
    pub(crate) reason: DefaultMachineReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DefaultMachineReason {
    Refused(String),
    ExistingOperations,
}

impl DefaultMachineNotice {
    pub(crate) fn message(&self) -> String {
        let name = &self.name;
        match &self.reason {
            DefaultMachineReason::Refused(reason) => format!("{name} has no machine: {}.", reason.trim_end_matches('.')),
            DefaultMachineReason::ExistingOperations => format!("{name} already had operations, so the default machine was not set."),
        }
    }
}

impl DefaultMachineNotices {
    fn refresh(&mut self, state: &State) {
        let (world, doc_version) = (&state.world, state.doc_version);
        if self.entries.is_empty() || self.checked_version == Some(doc_version) {
            return;
        }
        let _span = crate::frame_cost::span("issues_default_machine_notices");
        self.checked_version = Some(doc_version);
        #[cfg(test)]
        { self.checks += 1; }
        let (path, machine) = setup_mount::document_machine(world);
        if !path.is_empty() || machine.is_some() {
            // Every setup without its own machine now inherits this one.
            self.entries.clear();
            return;
        }
        let names: BTreeMap<_, _> = setup::setups(world).into_iter().map(|(name, entity)| (u64::from(entity), name)).collect();
        self.entries.retain(|_, notice| {
            let Some(name) = names.get(&notice.setup) else { return false; };
            if setup::def_of(world, name).is_none_or(|def| def.machine.is_some()) {
                return false;
            }
            notice.name.clone_from(name);
            true
        });
    }
}

/// A standing area reason or an individual setup creation event.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ReasonId {
    Area(&'static str),
    DefaultMachine(u64),
}

impl ReasonId {
    pub(crate) fn area(&self) -> Option<&'static str> {
        match self {
            Self::Area(area) => Some(area),
            Self::DefaultMachine(_) => None,
        }
    }
}

impl StatusReasons {
    /// Standing reasons by area.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.by_area.iter().map(|(&area, reason)| (area, reason.as_str()))
    }

    /// Check once per document edit or new notice. Keep only reasons that still apply.
    pub(crate) fn default_machine_notices(&self, state: &State) -> Ref<'_, BTreeMap<u64, DefaultMachineNotice>> {
        self.default_machine.borrow_mut().refresh(state);
        Ref::map(self.default_machine.borrow(), |notices| &notices.entries)
    }

    /// The reason of one area, if one stands.
    #[must_use]
    pub fn get(&self, area: &str) -> Option<&str> {
        self.by_area.get(area).map(String::as_str)
    }

    /// The areas that belong to the open document; they go with it. The
    /// others (MCP server, CLI link, panel setup, panel layout, ribbon,
    /// browser, machine and post files) belong to the window or the user:
    /// a new or opened document does not hide them.
    const DOCUMENT_AREAS: [&'static str; 8] =
        ["Open", "Save", "Export", "Drop", "Delete", "Deviate", "Post warning", "STEP import"];

    pub(crate) fn clear_document(&mut self) {
        self.by_area.retain(|area, _| !Self::DOCUMENT_AREAS.contains(area));
        *self.default_machine.get_mut() = DefaultMachineNotices::default();
        self.post_warning = None;
    }
}

/// The status line of a failure: the word, then where the reason is.
#[must_use]
pub(crate) fn word_line(word: &str) -> String {
    format!("{} - see Issues", word.trim_end_matches(['.', ':']))
}

impl State {
    /// A failed action: the status line says `word` and points at the
    /// Issues card; the reason (also logged) is the row of `area`.
    pub(crate) fn fail(&mut self, area: &'static str, word: &str, reason: impl Into<String>) {
        let reason = reason.into();
        diag_warn!("{area}: {reason}");
        *self.status = word_line(word);
        self.issues_view.reasons.by_area.insert(area, reason);
    }

    /// An interactive setup was created without the default machine.
    pub(crate) fn report_default_machine_notice(&mut self, name: &str, reason: DefaultMachineReason) {
        let Some(setup) = model::find_by_name(&self.world, name) else { return; };
        let notice = DefaultMachineNotice { setup: u64::from(setup), name: name.to_owned(), reason };
        if matches!(&notice.reason, DefaultMachineReason::Refused(_)) {
            diag_warn!("{}", notice.message());
        }
        let notices = self.issues_view.reasons.default_machine.get_mut();
        notices.entries.insert(self.doc_version, notice);
        notices.checked_version = None;
    }

    /// The same area worked: its row goes.
    pub(crate) fn clear_reason(&mut self, area: &str) {
        self.issues_view.reasons.by_area.remove(area);
        if area == POST_WARNING { self.issues_view.reasons.post_warning = None; }
    }

    /// A new or opened document starts without the failures of the old one.
    pub(crate) fn clear_reasons(&mut self) {
        self.issues_view.reasons.clear_document();
    }

    /// The user dismissed one Issues row.
    pub(crate) fn dismiss_reason(&mut self, id: ReasonId) {
        match id {
            ReasonId::Area(area) => self.clear_reason(area),
            ReasonId::DefaultMachine(event) => {
                self.issues_view.reasons.default_machine.get_mut().entries.remove(&event);
            }
        }
    }
}

impl State {
    /// The result of a write of the held settings (#6300): the files that
    /// were not kept are one row of the Issues card; the window gets the
    /// word and the refusals that name their own place.
    pub(crate) fn settings_write_result(&mut self, failed: &[String]) -> Result<(), String> {
        let (kept, others): (Vec<&String>, Vec<&String>) = failed.iter().partition(|w| w.starts_with("settings not kept"));
        if kept.is_empty() {
            self.clear_reason("Settings write");
        } else {
            let why = kept.iter().map(|w| w.as_str()).collect::<Vec<_>>().join("; ");
            self.fail("Settings write", "settings not kept", why);
        }
        let mut shown: Vec<String> = others.into_iter().cloned().collect();
        if !kept.is_empty() {
            shown.push(word_line("settings not kept"));
        }
        if shown.is_empty() { Ok(()) } else { Err(shown.join("; ")) }
    }
}

/// The area of the warnings that a post that wrote its file leaves.
const POST_WARNING: &str = "Post warning";

impl State {
    /// Whether a warning still describes the displayed file of this document.
    pub(crate) fn post_warning_current(&self) -> bool {
        self.issues_view.reasons.post_warning.as_ref().is_some_and(|(stamp, path)| {
            *stamp == self.post_stamp() && path.as_ref() == self.post_view.as_ref().map(|view| &view.path)
        })
    }

    /// Associate the warning with the file just selected by the post.
    pub(crate) fn bind_post_warning(&mut self) {
        if let Some((_, path)) = self.issues_view.reasons.post_warning.as_mut() {
            *path = self.post_view.as_ref().map(|view| view.path.clone());
        }
    }

    /// A post wrote its file with a warning (a program not judged, a
    /// non-blocking note): the status line says the word, the warning is
    /// a row of the Issues card (#6300).
    pub(crate) fn warn_post(&mut self, text: &str) {
        diag_warn!("post warning: {text}");
        let text = crate::egui_app::post_refusal::words::shop_text(text);
        let text = text.as_str();
        let word = " - WARNING - see Issues";
        if !self.status.ends_with(word) {
            let line = format!("{}{word}", *self.status);
            *self.status = line;
        }
        let stamp = self.post_stamp();
        let scope = (stamp, self.post_view.as_ref().map(|view| view.path.clone()));
        if self.issues_view.reasons.post_warning.as_ref() != Some(&scope) {
            self.clear_reason(POST_WARNING);
            self.issues_view.reasons.post_warning = Some(scope);
        }
        let entry = self.issues_view.reasons.by_area.entry(POST_WARNING).or_default();
        if !entry.split("; ").any(|e| e == text) {
            if !entry.is_empty() {
                entry.push_str("; ");
            }
            entry.push_str(text);
        }
    }
}

#[cfg(test)]
impl StatusReasons {
    /// Every stored reason, joined: tests read the reasons of the Issues
    /// card here, never from the status line.
    pub(crate) fn text(&self) -> String {
        let notices = self.default_machine.borrow();
        self.by_area.values().cloned().chain(notices.entries.values().map(DefaultMachineNotice::message))
            .collect::<Vec<_>>().join(" | ")
    }

    pub(crate) fn default_machine_notice_stats(&self) -> (usize, usize) {
        let notices = self.default_machine.borrow();
        (notices.entries.len(), notices.checks)
    }
}

#[cfg(test)]
impl State {
    /// True when the area has a stored reason that the status line does not
    /// repeat: the line has the state word only.
    pub(crate) fn area_reason_off_bar(&self, area: &str) -> bool {
        self.issues_view.reasons.get(area).is_some_and(|r| !r.is_empty() && !self.status.contains(r))
    }

    /// True when `part` is in a stored reason (the Issues row) and the
    /// status line does not repeat it.
    pub(crate) fn reason_only_in_card(&self, part: &str) -> bool {
        self.issues_view.reasons.text().contains(part) && !self.status.contains(part)
    }
}
