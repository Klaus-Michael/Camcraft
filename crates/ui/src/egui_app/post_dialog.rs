//! Floating desktop "Post" dialog (#258): target folder & file name,
//! program number & comment, built-in post switches, grouped per-post
//! `declaredOptions`, and an Operations summary tab.
//!
//! #5958: the frame is SolidCraft's kit `Window` (title row, close, footer).
//!
//! Provenance: our own design over `SetPostSettings` and `layout::form`, and
//! the kit's public `Window`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use camcraft_app::commands::PostSettingsEdit;
use camcraft_app::post::options::{DeclaredOption, OptionValue};
use camcraft_app::schema::{PostOptions, PostRef, ProgramInfo};
use camcraft_app::{posting, setup_post_options};
use egui::RichText;
use solidcraft_ui_kit::Action;

use super::post_dialog_tabs::{draw_operations_tab, draw_output_section, draw_program_section, post_verdict};
use super::post_script_options;
use crate::state::{CommandKind, State};

mod reload;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostDialogTab {
    Settings,
    Operations,
}

#[derive(Debug, Clone)]
pub struct PostDialogState {
    pub tab: PostDialogTab,
    pub setup_target: Option<String>,
    pub post: PostRef,
    pub end_units_words: Option<(String, String)>,
    pub target_dir: String,
    pub file_name: String,
    pub program_number: String,
    pub program_comment: String,
    pub options: PostOptions,
    pub schema: Vec<DeclaredOption>,
    pub baseline: BTreeMap<String, OptionValue>,
    pub values: BTreeMap<String, OptionValue>,
    pub reset_script: bool,
    pub wcs_bake_warnings: Vec<String>,
    pub error: Option<String>,
}

impl PostDialogState {
    pub fn open(state: &State) -> Self {
        let setup_target = state.post_options_target();
        // Options can follow the document while the active setup owns its post.
        // Keep the write target separate from the post whose schema is edited.
        let post = posting::post_of(&state.world);
        let end_units_words = posting::end_units_words(&post).ok().flatten();
        let schema = posting::declared_options_for_post(&post).unwrap_or_default();
        let baseline =
            setup_post_options::script_for_post(&state.world, setup_target.as_deref(), &post);
        let values = post_script_options::resolved_values(&schema, &baseline);
        let info = posting::program_info(&state.world);
        let options = match setup_target.as_deref() {
            Some(s) => setup_post_options::of(&state.world, Some(s)),
            None => setup_post_options::document(&state.world),
        };
        let mut target = crate::post_file::dialog_target(state);
        if posting::agie::is_native(&post) && !posting::agie::valid_name(&target.file_name) {
            target.file_name = "WIREJOB".into();
        }
        let mounts = camcraft_app::setup_mount::program_mounts(&state.world, true);
        let mut wcs_bake_warnings = Vec::new();
        for mount in &mounts {
            for s in &mount.setups {
                let ctx = (!s.is_empty()).then_some(s.as_str());
                if let Some(msg) = posting::bake_yaw_setup_warning(
                    &state.world,
                    ctx,
                    None,
                    Some(&mount.post),
                    None,
                ) && !wcs_bake_warnings.contains(&msg)
                {
                    wcs_bake_warnings.push(msg);
                }
            }
        }
        if mounts.is_empty()
            && let Some(msg) = posting::bake_yaw_setup_warning(
                &state.world,
                setup_target.as_deref(),
                Some(options.wcs_rotation),
                Some(&post),
                None,
            )
        {
            wcs_bake_warnings.push(msg);
        }
        Self {
            tab: PostDialogTab::Settings,
            setup_target,
            post,
            end_units_words,
            target_dir: target
                .dir
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            file_name: target.file_name,
            program_number: info.number.map_or_else(String::new, |n| n.to_string()),
            program_comment: info.comment.unwrap_or_default(),
            options,
            schema,
            baseline,
            values,
            reset_script: false,
            wcs_bake_warnings,
            error: None,
        }
    }

    fn build_edit(&self) -> Result<PostSettingsEdit, String> {
        let number = if self.program_number.trim().is_empty() {
            None
        } else {
            let n: u32 = self.program_number.trim().parse().map_err(|_| {
                "Program number must be an integer between 1 and 9999".to_owned()
            })?;
            Some(n)
        };
        let trimmed_comment = self.program_comment.trim();
        let info = ProgramInfo {
            number,
            comment: (!trimmed_comment.is_empty()).then(|| trimmed_comment.to_owned()),
        };
        posting::check_program_info(&info)?;
        let script_overrides = if self.reset_script {
            BTreeMap::new()
        } else {
            post_script_options::overrides_from_values(&self.schema, &self.values, &self.baseline)
        };
        Ok(PostSettingsEdit {
            setup: self.setup_target.clone(),
            program_info: Some(info),
            post_options: Some(self.options),
            follow_document: false,
            script_post: Some(self.post.clone()),
            script_overrides: Some(script_overrides),
            script_replace: None,
        })
    }
}

/// Draw the desktop Post dialog when open (`State::post_dialog`).
pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    super::layout::shelf_popup::sync(ctx, state);
    let Some(mut dlg) = state.post_dialog.take() else {
        return;
    };
    super::icons::ensure_kit_icons();
    // The kit window is a fixed-width card: its width in kit card units.
    let card = solidcraft_theme::Tokens::get().form_card_width.max(1.0);
    let cards = (640.0 / card).max(1.0);
    // A refusal stays visible whatever the body's scroll: it stands in the
    // footer's left slot, which the kit pins under the scrolled body.
    let error = dlg.error.clone();
    let error_ink = super::colorvision::palette_of(&state.session_prefs).text_on(ctx.global_style().visuals.panel_fill).error;
    // `fields`: Enter belongs to the text fields and never picks Post or
    // Apply. Escape closes an open picker first, then the top window.
    let id = egui::Id::unique("post-dialog");
    let (closed, answer) = super::kit_window::under_escape_rule(ctx, id, || {
        solidcraft_ui_kit::Window::new(id, "settings", "Post")
            .fields()
            .cards(cards)
            .actions("Post…", "Cancel", Some("Apply"))
            .show_with_left(
                ctx,
                true,
                |ui| body(ui, state, &mut dlg),
                |ui| {
                    if let Some(err) = &error {
                        ui.add(egui::Label::new(RichText::new(err).small().color(error_ink)).wrap());
                    }
                },
            )
    });

    if closed || answer == Action::Cancel {
        return;
    }
    let clicked_action = match answer {
        Action::Ok => Some(0),
        Action::Apply => Some(1),
        _ => None,
    };

    if let Some(action @ (0 | 1)) = clicked_action {
        let edit = match dlg.build_edit() {
            Ok(e) => e,
            Err(e) => {
                dlg.error = Some(e);
                state.post_dialog = Some(dlg);
                return;
            }
        };
        dlg.error = None;
        if action == 1 {
            remember_target(state, &dlg);
            state.post_dialog = Some(dlg);
            state.pending.push_back(CommandKind::ApplyPostDialog {
                edit,
                post_path: None,
                per_op_dir: None,
                program_prefix: None,
            });
            ctx.request_repaint();
            return;
        }
        queue_post_after_apply(state, dlg, edit);
        if !state.pending.is_empty() {
            ctx.request_repaint();
        }
        return;
    }

    state.post_dialog = Some(dlg);
}

fn remember_target(state: &mut State, dlg: &PostDialogState) {
    state.post_last_dir = (!dlg.target_dir.trim().is_empty())
        .then(|| PathBuf::from(dlg.target_dir.trim()));
    state.post_last_name = (!dlg.file_name.trim().is_empty())
        .then(|| dlg.file_name.trim().to_owned());
}

fn queue_post_after_apply(
    state: &mut State,
    mut dlg: PostDialogState,
    edit: PostSettingsEdit,
) {
    let dir_trim = dlg.target_dir.trim();
    if posting::agie::is_native(&dlg.post) {
        if !posting::agie::valid_name(&dlg.file_name) {
            dlg.error = Some("Enter a job name of up to eight uppercase letters or digits, starting with a letter".into());
            state.post_dialog = Some(dlg);
            return;
        }
        if dlg.options.per_op {
            dlg.error = Some("Choose One program to create an Agie Wire EDM job directory".into());
            state.post_dialog = Some(dlg);
            return;
        }
        let parent = if dir_trim.is_empty() {
            crate::file_dialog::FileDialog::new().set_title("Choose a parent folder for the Agie Wire EDM job").pick_folder()
        } else {
            Some(PathBuf::from(dir_trim))
        };
        if let Some(parent) = parent {
            let path = parent.join(&dlg.file_name);
            dlg.target_dir = parent.display().to_string();
            state.pending.push_back(CommandKind::ApplyPostDialog {
                edit,
                post_path: Some(path),
                per_op_dir: None,
                program_prefix: None,
            });
        }
        state.post_dialog = Some(dlg);
        return;
    }
    if dlg.options.per_op {
        let picked = if !dir_trim.is_empty() {
            Some(PathBuf::from(dir_trim))
        } else {
            crate::file_dialog::FileDialog::new()
                .set_title("Post one file per operation into")
                .pick_folder()
        };
        if let Some(dir) = picked {
            dlg.target_dir = dir.display().to_string();
            state.post_last_dir = Some(dir.clone());
            let program_prefix = Some(dlg.file_name.trim().to_owned());
            state.post_last_name = program_prefix.clone();
            state.post_dialog = Some(dlg);
            state.pending.push_back(CommandKind::ApplyPostDialog {
                edit,
                post_path: None,
                per_op_dir: Some(dir),
                program_prefix,
            });
            return;
        }
        state.post_dialog = Some(dlg);
        return;
    }
    let ext = crate::post_file::post_extension(state);
    let name_trim = dlg.file_name.trim();
    let fname = if name_trim.is_empty() {
        format!("program.{ext}")
    } else {
        name_trim.to_owned()
    };
    let picked = if !dir_trim.is_empty() {
        Some(PathBuf::from(dir_trim).join(&fname))
    } else {
        let target = crate::post_file::PostTarget {
            dir: None,
            file_name: fname,
        };
        crate::state::save_program_dialog(&target, &ext)
    };
    if let Some(path) = picked {
        state.post_last_dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(PathBuf::from);
        state.post_last_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .map(str::to_owned);
        state.post_dialog = Some(dlg);
        state.pending.push_back(CommandKind::ApplyPostDialog {
            edit,
            post_path: Some(path),
            per_op_dir: None,
            program_prefix: None,
        });
    } else {
        state.post_dialog = Some(dlg);
    }
}

/// The window's content: the tabs and the scope line, then the active tab
/// (the error stands in the footer). The kit window scrolls it and keeps its footer in place.
fn body(ui: &mut egui::Ui, state: &mut State, dlg: &mut PostDialogState) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut dlg.tab, PostDialogTab::Settings, "Settings");
        ui.selectable_value(&mut dlg.tab, PostDialogTab::Operations, "Operations");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // #2292: show the shipped post script's name in the scope
            // line, with its full path on hover. The header row must
            // stay narrow so long install paths do not push the tab
            // buttons off-screen (the path varies per checkout).
            let post_label = posting::post_ref_label(&dlg.post);
            let hover_path = posting::post_path(&dlg.post);
            let scope = super::post_dialog_tabs::scope_line(state, dlg, &post_label);
            let response = ui.label(RichText::new(scope).weak().small());
            if let Some(path) = hover_path {
                response.on_hover_text(path);
            }
        });
    });
    ui.separator();
    if !dlg.wcs_bake_warnings.is_empty() {
        let warn = super::colorvision::text_inks(ui, &state.session_prefs).warn;
        for w in &dlg.wcs_bake_warnings {
            ui.label(RichText::new(w).small().color(warn));
        }
    }

    // #3384: the floating scroll bar lies over the right edge of the
    // content. Keep a gutter, so that a right-aligned checkbox stays
    // clickable when the options overflow.
    super::layout::keep_scroll_gutter(ui, 0.0);
    let verdict = state.hold_verdict(dlg);
    match dlg.tab {
        PostDialogTab::Settings => {
            post_verdict::show(ui, state, &verdict);
            draw_output_section(ui, dlg);
            draw_program_section(ui, dlg);
            let changed = post_script_options::render_draft(
                ui,
                "post_dlg_script",
                &dlg.schema,
                &mut dlg.values,
                !dlg.baseline.is_empty(),
                true,
                &mut dlg.reset_script,
            );
            if changed && !dlg.values.iter().all(|(k, v)| {
                dlg.schema.iter().find(|d| &d.key == k).is_some_and(|d| &d.default == v)
            }) {
                dlg.reset_script = false;
            }
        }
        PostDialogTab::Operations => draw_operations_tab(ui, state, &verdict),
    }
}
