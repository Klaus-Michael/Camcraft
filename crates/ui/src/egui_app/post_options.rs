//! The post's user options (issue #34): a lathe post's thread output -
//! "Threading: G76 cycle / G32 passes" (Fanuc Lathe) or "G76 cycle / G33
//! passes" (Tormach PathPilot Lathe, #612) - and the Tormach PathPilot's end
//! units (#596), each shown under the post picker while its post is the
//! document's, and per-operation smoothing (#616) for every mill post. A
//! pick queues the
//! undoable `SetPostOptions`; the widget only reads the singleton. The
//! document's unit (#902) - display and posted program - is one row,
//! "Program units", shown on the Post page only, queuing `SetUnits`.
//! Provenance: our own panel; the choice's meaning is the post's
//! (assets/posts/fanuc-lathe.cps, assets/posts/tormach-lathe.cps).

use camcraft_app::posting;
use camcraft_app::schema::{EndUnits, PostOptions, PostRef, ThreadingOutput};
use camcraft_app::units::Unit;
use egui::Ui;

use solidcraft_ui_kit::{StatusTone, row, status_line, with_row_label_tooltip};

use super::layout::{Look, Seg, button, checkbox, kit_choice, kit_segments};

use crate::state::{CommandKind, State};

/// Least width of a post option dropdown; it grows to its longest row.
const COMBO_W: f32 = 140.0;

/// #1390: the document and setup pages share the existing undoable
/// post-options routing; unsupported posts retain the engine's refusal.
pub(super) fn explain_switch(ui: &mut Ui, state: &mut State) {
    let now = posting::post_options(&state.world);
    let mut want = now.explain;
    checkbox(ui, &mut want, "Explain G-code (add a comment to each block)")
        .on_hover_text("Add a comment to each block with Explain G-code. The program gets longer.");
    super::layout::consequence_wide(ui, "The program gets longer.");
    if want != now.explain {
        state.pending.push_back(CommandKind::SetPostOptions(PostOptions { explain: want, ..now }));
    }
}

/// The pass word a lathe post writes when it does not write the cycle:
/// G32 (Fanuc) or G33 (LinuxCNC / PathPilot); `None` for a post with no
/// threading option.
pub(super) fn pass_word(post: &PostRef) -> Option<&'static str> {
    match post {
        PostRef::Named(n) if n == "Fanuc Lathe" || n == "Haas Lathe" || n == "Doosan Puma Lathe" => {
            Some("G32")
        }
        PostRef::Named(n) if n == "Tormach PathPilot Lathe" => Some("G33"),
        _ => None,
    }
}

/// The threading row, when the document posts through a lathe post
/// that reads the option.
pub(super) fn threading_picker(ui: &mut Ui, state: &mut State) {
    let Some(pass) = pass_word(&posting::post_of(&state.world)) else {
        return;
    };
    let now = posting::post_options(&state.world);
    let passes = format!("{pass} passes");
    let label = |t: ThreadingOutput| match t {
        ThreadingOutput::G32Passes => passes.clone(),
        ThreadingOutput::G76Cycle => "G76 cycle".to_owned(),
    };
    let rows: Vec<_> = [ThreadingOutput::G76Cycle, ThreadingOutput::G32Passes].into_iter().map(|t| (t, label(t), None)).collect();
    let mut value = now.threading;
    row(ui, "Threading", |ui| {
        kit_choice(ui, "post_threading", &mut value, &rows, COMBO_W)
            .on_hover_text(format!("How a thread posts: one G76 multi-pass cycle the control runs, or every pass as {pass} moves"))
    });
    let pick = (value != now.threading).then_some(value);
    if let Some(t) = pick {
        state.pending.push_back(CommandKind::SetPostOptions(PostOptions { threading: t, ..now }));
    }
}

/// Per-operation smoothing (#616): off by default (no smoothing words);
/// on, each operation states its finish or rough tolerance and the post
/// writes its control's mode. Not offered for the lathe post, which
/// writes none.
pub(super) fn smoothing_switch(ui: &mut Ui, state: &mut State) {
    if matches!(posting::post_of(&state.world), PostRef::Named(ref n) if posting::LATHE_POSTS.contains(&n.as_str())) {
        return;
    }
    let now = posting::post_options(&state.world);
    let mut want = now.smoothing;
    checkbox(ui, &mut want, "Smoothing per operation").on_hover_text(
        "write the control's smoothing mode per operation: finishing ops ask their tolerance, roughing ops a looser one from the stock they leave (G64 P, G5.1, G187, CYCLE832, G62) - needs the control's smoothing option on some machines",
    );
    if want != now.smoothing {
        state.pending.push_back(CommandKind::SetPostOptions(PostOptions { smoothing: want, ..now }));
    }
}

/// The end-units row (#596, #2189), when the document posts through a
/// post declaring `endUnits` words (e.g. `G20`/`G21` or `G700`/`G710`):
/// the unit the control is left in after program end. "Program's unit"
/// is the default and posts the program unchanged.
pub(super) fn end_units_picker(ui: &mut Ui, state: &mut State) {
    let words = posting::end_units_words(&posting::post_of(&state.world))
        .ok()
        .flatten();
    let now = posting::post_options(&state.world);
    let Some((inch_word, mm_word)) = words else {
        if let Some(asked) = match now.end_units {
            EndUnits::Inch => Some("Inch"),
            EndUnits::Millimeters => Some("mm"),
            EndUnits::Leave => None,
        } {
            status_line(ui, &format!("End in: {asked} (not supported by this post)"), StatusTone::Warning);
            if button(ui, "Reset to Program's unit").clicked() {
                state.pending.push_back(CommandKind::SetPostOptions(PostOptions { end_units: EndUnits::Leave, ..now }));
            }
        }
        return;
    };
    let inch_label = format!("Inch ({inch_word})");
    let mm_label = format!("mm ({mm_word})");
    let label = |u: EndUnits| match u {
        EndUnits::Leave => "Program's unit",
        EndUnits::Inch => inch_label.as_str(),
        EndUnits::Millimeters => mm_label.as_str(),
    };
    let rows: Vec<_> = [EndUnits::Leave, EndUnits::Inch, EndUnits::Millimeters].into_iter().map(|u| (u, label(u).to_owned(), None)).collect();
    let mut value = now.end_units;
    row(ui, "End in", |ui| {
        kit_choice(ui, "post_end_units", &mut value, &rows, COMBO_W)
            .on_hover_text("the unit the control is left in after the program: M30 does not reset the unit word on these controls, so a mm program on an inch-run control leaves the DRO and MDI in mm unless the unit word is written before program end")
    });
    let pick = (value != now.end_units).then_some(value);
    if let Some(u) = pick {
        state.pending.push_back(CommandKind::SetPostOptions(PostOptions { end_units: u, ..now }));
    }
}

/// #1532: what the program does where it changes setup - pause (the
/// default), an optional stop, run straight on, or one file per setup.
/// Queues the same `SetPostOptions` command as the pickers above.
pub(super) fn between_setups_picker(ui: &mut Ui, state: &mut State) {
    let now = posting::post_options(&state.world);
    let rows: Vec<_> = camcraft_app::schema::BetweenSetups::ALL.into_iter().map(|b| (b, b.label().to_owned(), None)).collect();
    let mut value = now.between_setups;
    row(ui, "Between setups", |ui| {
        kit_choice(ui, "post_between_setups", &mut value, &rows, COMBO_W)
            .on_hover_text("where the program moves on to the next setup the part has to be re-clamped: pause there with a comment naming the next setup, stop only with the optional-stop switch on, run straight on (several vises on one table), or write each setup as its own program")
    });
    let pick = (value != now.between_setups).then_some(value);
    if let Some(b) = pick {
        state.pending.push_back(CommandKind::SetPostOptions(PostOptions { between_setups: b, ..now }));
    }
}

/// #760: post Setup/table XY without controller rotation (Bake, the default),
/// or transform into WCS coordinates and emit controller rotation (`G68`/`ROT`).
pub(super) fn wcs_rotation_picker(ui: &mut Ui, state: &mut State) {
    let now = posting::post_options(&state.world);
    let rows: Vec<_> = camcraft_app::schema::WcsRotationOutput::ALL.into_iter().map(|r| (r, r.label().to_owned(), None)).collect();
    let mut value = now.wcs_rotation;
    row(ui, "WCS rotation", |ui| {
        kit_choice(ui, "post_wcs_rotation", &mut value, &rows, COMBO_W).on_hover_text(
            "Bake posts table XY coordinates relative to the work offset origin. Do not enter a rotation on the control. Control posts rotated WCS coordinates with G68/G69 or ROT RPL=/ROT; do not enter an additional rotation on the control.",
        )
    });
    let pick = (value != now.wcs_rotation).then_some(value);
    if let Some(r) = pick {
        state.pending.push_back(CommandKind::SetPostOptions(PostOptions { wcs_rotation: r, ..now }));
    }
}

/// The document's unit (#902), straight off the world singleton: one
/// setting for every number shown and for the program every post
/// writes (G21 / G20, Heidenhain G71 / G70, 840D G710 / G700). A click
/// queues the undoable `SetUnits`; there is no mirror to keep in step.
pub(super) fn program_units_row(ui: &mut Ui, state: &mut State) {
    let label = "Program units";
    with_row_label_tooltip(ui, UNITS_HINT, |ui| {
        row(ui, label, |ui| units_segments(ui, state, label));
    });
}

fn units_segments(ui: &mut Ui, state: &mut State, label: &str) {
    let mut u = state.units();
    let opts = [Seg::new(Unit::Millimeters, Unit::Millimeters.label()), Seg::new(Unit::Inches, Unit::Inches.label())];
    if kit_segments(ui, label, &mut u, &opts, Look::Inline) {
        state.pending.push_back(CommandKind::SetUnits(u));
    }
}

const UNITS_HINT: &str = "the document's unit: every number shown, and the unit every post writes the program in (G21 mm / G20 inch, or the control's own word) - the machine file does not choose it";
