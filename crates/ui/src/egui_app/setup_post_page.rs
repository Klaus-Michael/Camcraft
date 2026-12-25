//! A setup's own post options and tool-list export rows (#389), drawn on
//! the setup's Post and Tool list pages. The options follow the
//! document's until the setup takes its own (`SetupOwnPostOptions`, one
//! undoable command); the export queues the dialog arm and writes a file,
//! nothing enters the history (the setup-sheet law).
//! Provenance: our own page law (issues #389, #1526); no vendor material consulted.

use egui::{RichText, Ui};

use camcraft_app::setup_post_options;

use crate::state::{CommandKind, State};

/// A kit note line.
fn kit_note(ui: &mut Ui, key: &str, words: &str) {
    solidcraft_ui_kit::text(ui, words, solidcraft_ui_kit::Text::Note(key));
}

/// The own / follow-the-document choice of a setup's post options.
pub(super) fn options_ownership(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let Some(name) = ctx else {
        kit_note(ui, "post-opts-none", "A document without setups posts with the document's post options.");
        return;
    };
    solidcraft_ui_kit::section_heading(ui, "Post options");
    let owns = setup_post_options::own(&state.world, Some(name)).is_some()
        || setup_post_options::script_own(&state.world, Some(name)).is_some();
    let mut pick = owns;
    super::setup_pages::own_choice(
        ui,
        (name, "post options"),
        &mut pick,
        ["Use the document's post options".to_owned(), "This setup has its own post options".to_owned()],
    );
    if pick != owns {
        state.pending.push_back(CommandKind::SetupOwnPostOptions { setup: name.to_owned(), own: pick });
    }
    let note = if owns {
        "Skip pauses and homes, Output and Threading above are this setup's own."
    } else {
        "Skip pauses and homes, Output and Threading above are the document's, shared by every setup that follows it."
    };
    kit_note(ui, "post-opts-note", note);
    // #1526: say by name where an option changed on this page lands.
    kit_note(ui, "post-opts-target", &options_target_line(name, state.post_options_target().as_deref() == Some(name)));
}

/// Where a post option changed on setup `name`'s page lands (#1526, the
/// #1515 page line): `own` - that setup's own options, nothing else
/// moves; else the document's, named as such.
pub(super) fn options_target_line(name: &str, own: bool) -> String {
    if own {
        format!("A post option changed on this page is {name}'s own - no other setup changes.")
    } else {
        "A post option changed on this page sets the document's post options - every setup without its own uses them."
            .to_owned()
    }
}

/// The setup's own tool-list export row.
pub(super) fn tool_list_export(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    ui.horizontal(|ui| {
        let why = state.browser_refusal_of(&CommandKind::ToolListExportDialog(None));
        if crate::browser_files::button(ui, why, "Export tool list…", "") {
            state.pending.push_back(CommandKind::ToolListExportDialog(ctx.map(str::to_owned)));
        }
        ui.label(RichText::new("(this setup's tools: CSV or text)").weak());
    });
}

/// #4590: the setup's sheet job report export row.
pub(super) fn sheet_report_export(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    ui.horizontal(|ui| {
        let why = state.browser_refusal_of(&CommandKind::SheetReportExport { setup: None, path: None });
        if crate::browser_files::button(ui, why, "Export job report…", "") {
            state.pending.push_back(CommandKind::SheetReportExport { setup: ctx.map(str::to_owned), path: None });
        }
        ui.label(RichText::new("(pierces, lengths and cycle time: CSV, HTML or JSON)").weak());
    });
}
