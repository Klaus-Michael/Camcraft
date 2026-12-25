//! #2501, #6571: the document's post section of the setup pages: the post in
//! use as one summary line with "Change..." (the picker, Refresh, Load and
//! Built-in are on the Library page of the Post process window), the
//! options of the program, and the post offer. All of it on the SolidCraft
//! kit; our own port, specced from imgui setup.rs (our code), no HSMWorks
//! material involved.

use super::*;
use solidcraft_ui_kit::{StatusTone, row, status_line};

use super::super::layout::{button, checkbox};

/// The label of the summary line's button; it brings the Library page to the front.
pub(in crate::egui_app) const CHANGE: &str = "Change...";

/// The document's post script (M3.3 A/B): setup furniture, read live off the
/// world singleton like the machine section above. The words are exactly what
/// the post resolves - one truth, so a page can never advertise a script the
/// gate did not run. A pick is a command: the Library page queues it, so
/// undo puts the previous post back.
pub(in crate::egui_app) fn post_section(ui: &mut Ui, state: &mut State) {
    let current = posting::post_of(&state.world);
    // #2380: the folder as last scanned - a removed file has no entry.
    let scan = super::super::post_pick::scan();
    // #6077: a post that does not match the mounted machine stays, and says so.
    let (_, machine) = camcraft_app::machine::of(&state.world);
    let choice = super::super::post_pick::choose(&current, &scan, machine.as_ref(), false);
    // A shipped post says what it is; a file, a missing post or a post that
    // does not match the machine says what the list calls it.
    let words = if choice.entries.iter().any(|e| e.selected && e.matches) { posting::post_label(&state.world) } else { choice.text };
    super::super::issues_card::separation_reason::post_row(ui, state, &words);
    let mut change = false;
    row(ui, "", |ui| {
        let r = button(ui, CHANGE).on_hover_text("Choose a post from the library");
        change = super::super::fields::named(r, CHANGE).clicked();
    });
    if change {
        state.post_pane.page = super::super::machines_window::Page::Library;
        super::super::post_process_window::library::show(state);
    }
    if let Some(why) = &scan.problem {
        status_line(ui, &super::super::post_pick::folder_problem(why), StatusTone::Error);
    }
    // #902: the unit the program is written in - the document's own.
    super::super::post_options::program_units_row(ui, state);
    post_offer_banner(ui, state);
    // #110: post the program straight through - every operation keeps its
    // stop or trip home, the post leaves them all out. A command.
    let skip = posting::post_options(&state.world).skip_stops;
    let mut want = skip;
    checkbox(ui, &mut want, "Skip pauses and homes").on_hover_text(
        "post without any operation's optional stop, program stop or trip home - the operations keep their choices",
    );
    if want != skip {
        state.pending.push_back(CommandKind::SetSkipStops(want));
    }
    // #111: one combined program, or one standalone file per operation
    // (a folder at post time). A command, like the switch above.
    let per_op = posting::post_options(&state.world).per_op;
    let mut pick = per_op;
    let rows = [(false, "One program".to_owned(), None), (true, "One file per operation".to_owned(), None)];
    row(ui, "Output", |ui| {
        super::super::layout::kit_choice(ui, "post_output", &mut pick, &rows, 140.0)
            .on_hover_text("one file per operation writes each operation as its own standalone program into a folder, so it can be rerun on its own")
    });
    if pick != per_op {
        state.pending.push_back(CommandKind::SetPerOpOutput(pick));
    }
    super::super::post_options::explain_switch(ui, state);
    // #258: the program's number and comment, each one undoable command.
    super::super::program_info::program_rows(ui, state);
    super::super::post_options::threading_picker(ui, state);
    super::super::post_options::smoothing_switch(ui, state);
    super::super::post_options::end_units_picker(ui, state);
    super::super::post_options::between_setups_picker(ui, state);
    super::super::post_options::wcs_rotation_picker(ui, state);
}

/// The post offer (M13.5 B): when the mounted machine's kind is not
/// served by the document's registry post, one warning line names
/// what the current post serves and the registry's default for the
/// mount, with the switch a button away - the SAME `SelectPost`
/// command the combo queues, so undo puts the previous post back.
/// Never a switch on the mount itself: the banner offers, the user
/// chooses. The law (`posting::post_offer`) lives in app; this only
/// draws it.
fn post_offer_banner(ui: &mut Ui, state: &mut State) {
    let Some(offer) = posting::post_offer(&state.world) else {
        return;
    };
    let Some(name) = posting::post_name(&offer.post).map(str::to_owned) else {
        return;
    };
    // #2374: the machine's own post, or the post for the mount's kind.
    let line = match offer.why {
        posting::OfferWhy::Machine => format!("the machine names {name} as its post; switch to it?"),
        posting::OfferWhy::Kind(serves) => format!("the current post serves a {serves}; switch to {name}?"),
    };
    super::super::layout::status_banner(ui, "post_offer", &line, super::super::layout::Tone::Warn, &[]);
    if button(ui, "Switch post").clicked() {
        state.pending.push_back(match offer.post {
            PostRef::Builtin => CommandKind::SelectPostBuiltin,
            PostRef::Named(n) => CommandKind::SelectPostNamed(n),
            // A file post is never the registry's default (post_offer
            // only ever names one), so there is nothing to queue.
            PostRef::File(_) => return,
        });
    }
}
