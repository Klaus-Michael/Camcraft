//! #6571: the detail card of the post library: the selected post's name, what
//! its manifest states and the three tabs "Options", "Capabilities" and "Used
//! by", on the kit's sections and value rows. It reads the entry and queues
//! nothing. A post that did not load shows its reason in the card: it is the
//! script's own diagnostic, not a state of the document.
//! Provenance: our own layout over `camcraft_app::post_library` and the
//! SolidCraft kit; no HSMWorks material involved.

use egui::Ui;
use solidcraft_ui_kit::{CheckStatus, StatusTone, Text, check_status_line, section, status_line, text, value_row};

use camcraft_app::post_library::{PostEntry, PostSource};

use super::rows::{BUILT_IN, MISSING, REFUSED, Row, USER_SCRIPT};

/// What the card says with no post picked.
pub(crate) const NOTHING: &str = "Select a post to see what it declares.";

/// The state word of the row without its mark of the default.
fn word(row: &Row) -> &str {
    row.cells[super::rows::STATE].split(" (").next().unwrap_or_default()
}

/// The card's head: name, description, source, verdict, the reason that the
/// post cannot be used for the setup, if it cannot (`why`), and the reason
/// that it does not match the machine, if it does not (`mismatch`).
pub(super) fn head(ui: &mut Ui, e: &PostEntry, row: &Row, why: Option<&str>, mismatch: Option<&str>) {
    text(ui, &e.name, Text::Heading("post-name"));
    if !e.description.is_empty() {
        text(ui, &e.description, Text::Note("post-about"));
    }
    text(ui, &source(e), Text::Note("post-file"));
    let (line, status) = match word(row) {
        REFUSED | MISSING => (word(row).to_owned(), CheckStatus::Error),
        BUILT_IN => ("Shipped with CamCraft - its script loads".to_owned(), CheckStatus::Ok),
        USER_SCRIPT => ("Your own script - it loads".to_owned(), CheckStatus::Ok),
        other => (other.to_owned(), CheckStatus::Ok),
    };
    check_status_line(ui, "post-verdict", &line, status);
    if let Some(problem) = &e.problem {
        status_line(ui, problem, StatusTone::Dim);
    }
    if let Some(why) = why.filter(|_| e.problem.is_none()) {
        status_line(ui, why, StatusTone::Dim);
    }
    if let Some(mismatch) = mismatch.filter(|_| !row.missing) {
        status_line(ui, mismatch, StatusTone::Warning);
    }
}

fn source(e: &PostEntry) -> String {
    match &e.source {
        PostSource::Builtin => "Shipped post".to_owned(),
        PostSource::File(p) => p.display().to_string(),
        PostSource::Session => "Held by this session only".to_owned(),
    }
}

/// The tab `tab` of [`super::pane::TABS`].
pub(super) fn tab(ui: &mut Ui, e: &PostEntry, row: &Row, tab: usize) {
    match tab {
        0 => options(ui, e),
        1 => capabilities(ui, e, row),
        _ => used_by(ui, row),
    }
}

fn options(ui: &mut Ui, e: &PostEntry) {
    if e.options.is_empty() {
        let words = if e.problem.is_some() { "The post did not load: its options are not known." } else { "This post declares no options." };
        text(ui, words, Text::Note("post-no-options"));
        return;
    }
    section(ui, ("post-options", &e.id), "Declared by the post", true, |ui| {
        for o in &e.options {
            let label = if o.title.is_empty() { &o.key } else { &o.title };
            value_row(ui, label, if o.description.is_empty() { &o.key } else { &o.description });
        }
    });
}

fn capabilities(ui: &mut Ui, e: &PostEntry, row: &Row) {
    let said = |s: &str| if s.is_empty() { "not stated".to_owned() } else { s.to_owned() };
    section(ui, ("post-capabilities", &e.id), "What the manifest states", true, |ui| {
        value_row(ui, "Serves", &said(&row.cells[super::rows::SERVES]));
        value_row(ui, "File extension", &said(&e.extension));
        value_row(ui, "Program units", &said(&e.units));
        value_row(ui, "Declared options", &e.options.len().to_string());
    });
}

fn used_by(ui: &mut Ui, row: &Row) {
    if row.used_by.is_empty() {
        text(ui, "No setup uses this post.", Text::Note("post-unused"));
        return;
    }
    section(ui, ("post-used", &row.id), "Setups that use it", true, |ui| {
        for s in &row.used_by {
            value_row(ui, "Setup", s);
        }
    });
}
