//! Tab sections (`Settings` and `Operations`) for the desktop Post dialog (#258).
//!
//! Provenance: our own design split from `post_dialog` at the 400-line law.

use camcraft_app::schema::{BetweenSetups, EndUnits, ThreadingOutput};
use camcraft_app::{model, operation, posting, setup, setup_post_options};
use egui::{RichText, Role, TextEdit, Ui, WidgetInfo};

use super::kit_rows::{self, Row, Section, Spec};
use super::fields;
use super::layout::{Look, Seg, button, check_row, group, kit_segments, prop_row, prop_row_hint, text_field};
use super::post_dialog::PostDialogState;
use post_verdict::Verdict;
use crate::operation_state::{OperationState, Word};
use crate::state::State;

pub(crate) mod post_verdict;

/// The header's scope. One file per setup names every file in this post
/// (#7053). Any other choice keeps the active setup's line (#2292).
pub(super) fn scope_line(state: &State, dlg: &PostDialogState, post_label: &str) -> String {
    if dlg.options.between_setups == BetweenSetups::FilePerSetup
        && let Some(active) = dlg.setup_target.as_deref()
        && let Some(line) = setup_post_options::file_per_setup_scope(
            active,
            post_label,
            &setup_post_options::export_setups(&state.world),
        )
    {
        return line;
    }
    match &dlg.setup_target {
        Some(s) => format!("Setup: {s} ({post_label})"),
        None => post_label.to_string(),
    }
}

pub(super) fn draw_output_section(ui: &mut Ui, dlg: &mut PostDialogState) {
    group(ui, "Output target", None, |ui| {
        prop_row(ui, "Output folder", |ui| {
            if button(ui, "Browse…").clicked()
                && let Some(dir) = crate::file_dialog::FileDialog::new()
                    .set_title("Choose NC output folder")
                    .pick_folder()
            {
                dlg.target_dir = dir.display().to_string();
            }
            fields::named(
                text_field(
                    ui,
                    TextEdit::singleline(&mut dlg.target_dir)
                        .desired_width(210.0)
                        .hint_text("ask on Post…"),
                ),
                "Output folder",
            );
        });
        let agie = posting::agie::is_native(&dlg.post);
        if agie {
            ui.label("A new job folder will contain the AgieVision job files (ISO, SBR, SBL).");
            ui.label("AGIE_QN2 · Cold die steel 0001 · Berco Cut 0.25 mm · Requested finish: Fine Ra 0.30 µm");
            ui.label("Check the effective work quality on the AgieVision control before assigning cutting steps.");
            ui.label("The AgieVision control applies wire compensation and selects trim passes. Predrill the 2 mm start hole.");
        }
        let name_label = if agie {
            "Job folder name"
        } else if dlg.options.per_op {
            "Program prefix"
        } else {
            "Program file"
        };
        prop_row(ui, name_label, |ui| {
            fields::named(
                text_field(ui, TextEdit::singleline(&mut dlg.file_name).desired_width(210.0)),
                name_label,
            );
        });
    });
}

const NAME_HINT: &str = "What the post writes after BEGIN PGM and END PGM: the program number, or CAMCRAFT when blank. Not the file name and not the comment. With one file per setup or per operation: the first program; later ones count up (CAMCRAFT2, CAMCRAFT3 when blank)";
const COMMENT_HINT: &str = "A header comment. The Heidenhain ISO and SINUMERIK posts also use it as the program name; Heidenhain Klartext does not";

/// #7014: the `BEGIN PGM` name of the Klartext post for the typed number; `None` for another post or a
/// number the rules refuse (the Apply button refuses it by name).
fn klartext_name_text(dlg: &PostDialogState) -> Option<String> {
    let info = camcraft_app::schema::ProgramInfo { number: posting::parse_program_number(&dlg.program_number).ok()?, comment: None };
    posting::posted_program_name(&dlg.post, &info, 1).ok().flatten()
}

pub(super) fn draw_program_section(ui: &mut Ui, dlg: &mut PostDialogState) {
    group(ui, "Program", None, |ui| {
        let default_name = posting::posted_program_name(&dlg.post, &Default::default(), 1).ok().flatten();
        let number_hint = match &default_name {
            Some(name) => format!("{name} when blank (1 to 9999)."),
            None => "The post uses its own default when blank (1 to 9999).".to_owned(),
        };
        prop_row_hint(ui, "Program number", &number_hint, |ui| {
            fields::named(
                text_field(
                    ui,
                    TextEdit::singleline(&mut dlg.program_number)
                        .desired_width(90.0)
                        .hint_text(default_name.as_deref().unwrap_or("Post default")),
                ),
                "Program number",
            );
        });
        if let Some(name) = klartext_name_text(dlg) {
            prop_row_hint(ui, "Program name on control", NAME_HINT, |ui| {
                fields::named(ui.label(RichText::new(name).monospace()), "Program name on control");
            });
        }
        prop_row_hint(
            ui,
            "Program comment",
            COMMENT_HINT,
            |ui| {
                fields::named(
                    text_field(
                        ui,
                        TextEdit::singleline(&mut dlg.program_comment)
                            .desired_width(210.0)
                            .hint_text("machine name"),
                    ),
                    "Program comment",
                );
            },
        );
        if default_name.is_some() {
            let info = camcraft_app::schema::ProgramInfo {
                number: None,
                comment: Some(dlg.program_comment.clone()),
            };
            if let Ok(Some(comment)) = posting::klartext_program_comment(&info) {
                let shown = if comment.is_empty() { "(empty comment)" } else { &comment };
                prop_row(ui, "Program comment on control", |ui| {
                    super::layout::list_row_wrapped(ui, format!("Will post: {shown}"));
                });
            }
        }
        prop_row(ui, "Output", |ui| {
            let opts = [Seg::new(false, "One program"), Seg::new(true, "One file per operation")];
            kit_segments(ui, "Output", &mut dlg.options.per_op, &opts, Look::Menu);
        });
        prop_row(ui, "Between setups", |ui| {
            let opts: Vec<_> = BetweenSetups::ALL.iter().map(|b| Seg::new(*b, b.label())).collect();
            kit_segments(ui, "Between setups", &mut dlg.options.between_setups, &opts, Look::Menu);
        });
        if let Some((inch_word, mm_word)) = &dlg.end_units_words {
            prop_row(ui, "End units", |ui| {
                let inch_label = format!("Inch ({inch_word})");
                let mm_label = format!("mm ({mm_word})");
                let eu_label = |u: EndUnits| match u {
                    EndUnits::Leave => "Leave modal",
                    EndUnits::Inch => inch_label.as_str(),
                    EndUnits::Millimeters => mm_label.as_str(),
                };
                let opts = [EndUnits::Leave, EndUnits::Inch, EndUnits::Millimeters].map(|u| Seg::new(u, eu_label(u)));
                kit_segments(ui, "End units", &mut dlg.options.end_units, &opts, Look::Menu);
            });
        } else if let Some(asked) = match dlg.options.end_units {
            EndUnits::Inch => Some("Inch"),
            EndUnits::Millimeters => Some("mm"),
            EndUnits::Leave => None,
        } {
            prop_row(ui, "End units", |ui| {
                ui.label(format!("{asked} (not supported by this post)"));
                if button(ui, "Clear to Leave modal").clicked() {
                    dlg.options.end_units = EndUnits::Leave;
                }
            });
        }
        if let Some(pass) = super::post_options::pass_word(&dlg.post) {
            prop_row(ui, "Threading", |ui| {
                let passes = format!("{pass} passes");
                let th_label = |t: ThreadingOutput| match t {
                    ThreadingOutput::G32Passes => passes.as_str(),
                    ThreadingOutput::G76Cycle => "G76 cycle",
                };
                let opts = [ThreadingOutput::G32Passes, ThreadingOutput::G76Cycle].map(|t| Seg::new(t, th_label(t)));
                kit_segments(ui, "Threading", &mut dlg.options.threading, &opts, Look::Menu);
            });
        }

        labeled_check(ui, "Skip pauses and homes", &mut dlg.options.skip_stops);
        labeled_check(ui, "Smoothing", &mut dlg.options.smoothing);
        labeled_check(ui, "Explain G-code", &mut dlg.options.explain);
    });
}

fn labeled_check(ui: &mut Ui, label: &str, v: &mut bool) {
    let r = check_row(ui, label, v);
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *v, label));
}

pub(super) fn draw_operations_tab(ui: &mut Ui, state: &mut State, verdict: &Verdict) {
    ui.label(
        RichText::new(format!(
            "Post: {}",
            posting::post_ref_label(&posting::post_of(&state.world))
        ))
        .strong(),
    );
    ui.separator();
    post_verdict::show(ui, state, verdict);
    // #5960: the kit rows. A row is read-only: a click, Enter or Space
    // on it picks nothing (the kit row is a button and a Tab stop).
    let spec = Spec { id: "post_dlg_ops", heads: &OPS_HEADS, selected: None, hint: "", empty: NO_OPS };
    let _ = kit_rows::rows(ui, &spec, &[Section::plain(op_rows(state, verdict))]);
}

/// The heads of the Operations tab's table; the operation's name heads
/// each row, as it names the row.
pub(super) const OPS_HEADS: [&str; 4] = ["Operation", "Setup", "Kind", "Status"];
/// What the Operations tab says when the program has no operation.
pub(super) const NO_OPS: &str = "No operations in the program.";

/// One row for each operation, in program order.
fn op_rows(state: &State, verdict: &Verdict) -> Vec<Row> {
    setup::operation_order(&state.world)
        .into_iter()
        .filter_map(|(name, e)| {
            let op = model::operation_of(&state.world, &e)?;
            let setup_name = setup::effective(&state.world, op.setup.as_deref()).unwrap_or_else(|| "Default".to_owned());
            let status = op_status_label(state, &e, op.suppressed, verdict.passed());
            Some(Row { id: name.clone(), cells: vec![name, setup_name, op.params.kind().to_string(), status.to_owned()] })
        })
        .collect()
}

/// The Status cell: a suppressed operation says so whatever its path.
/// A current path (`OpStatus::Ok`) says Ready only when the program's
/// verification passed (#7037); until then it says Generated, a word that
/// claims no check. The other words are the path's own status.
pub(super) fn status_word(suppressed: bool, status: operation::OpStatus, program_passed: bool) -> &'static str {
    if suppressed {
        return "Suppressed";
    }
    match status {
        operation::OpStatus::Ok if program_passed => "Ready",
        operation::OpStatus::Ok => "Generated",
        operation::OpStatus::Stale => "Stale",
        operation::OpStatus::Never => "Ungenerated",
        operation::OpStatus::Failed => "Failed",
    }
}

/// The Status column of one operation (#6123): the word of the shared
/// `OperationState` (the per-change hold cache, one truth with the Browser
/// and the op page). A path the post refuses reads "Post refused" and a
/// blocked operation (a machine that cannot run it, a tool problem)
/// reads "Blocked", and a path that skipped stretches reads "Incomplete",
/// never "Ready". A current path says "Ready" only when the program's
/// verification passed (`program_passed`, #7037); see `status_word`.
pub(super) fn op_status_label(state: &State, e: &flecs_ecs::prelude::Entity, suppressed: bool, program_passed: bool) -> &'static str {
    if suppressed {
        return "Suppressed";
    }
    match OperationState::read(state, e).word {
        Word::PostRefused => "Post refused",
        Word::Blocked => "Blocked",
        Word::Incomplete => "Incomplete",
        _ => status_word(false, operation::status_of(&state.world, e), program_passed),
    }
}

#[cfg(test)]
mod program_group_tests {
    use super::{draw_program_section, PostDialogState};
    use crate::{egui_app::test_harness::Harness, state::State};
    use camcraft_app::schema::PostRef;
    use egui::{Vec2, accesskit::Role};
    use egui_kittest::kittest::{NodeT, Queryable};

    fn klartext_program(comment: &str) -> Harness<'static, PostDialogState> {
        let mut dlg = PostDialogState::open(&State::new());
        dlg.post = PostRef::Named("Heidenhain Klartext".to_owned());
        dlg.program_number.clear();
        dlg.program_comment = comment.to_owned();
        let mut h = Harness::builder()
            .with_size(Vec2::new(700.0, 900.0))
            .build_ui_state(draw_program_section, dlg);
        h.run();
        h
    }

    #[test]
    fn fix_page_n1_blank_klartext_number_names_the_actual_default() {
        let h = klartext_program("");
        let number = h.get_by_role_and_label(Role::TextInput, "Program number");
        assert_eq!(number.accesskit_node().placeholder(), Some("CAMCRAFT"));
    }

    #[test]
    fn fix_page_s5_klartext_comment_previews_the_written_text() {
        let h = klartext_program("ALLOWANCE 0,5 MM");
        assert!(h.query_by_label_contains("Will post: ALLOWANCE 0 5 MM").is_some());
        assert_eq!(h.state().program_comment, "ALLOWANCE 0,5 MM");
    }
}
