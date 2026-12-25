//! The post page's Output choice and the per-operation post (#111):
//! the switch rides `SetPostOptions` (one undo unit), and a per-op
//! post asks for a folder instead of a file. A program whose setups run
//! on different machines or posts writes one file per mount (#388).
//! Provenance: our own page law (issue #111); no vendor material consulted.

use std::path::{Path, PathBuf};

use camcraft_app::posting;

use super::{ErrorScope, PostView, State};

impl State {
    pub(super) fn create_agie_inspection(
        &mut self,
        name: String,
        tool: String,
        drawing: String,
        chain: camcraft_app::geometry::sketch_chains::ChainId,
        start: [f64; 2],
        setup: Option<String>,
    ) {
        if camcraft_app::setup::active(&self.world) != setup {
            self.refuse(ErrorScope::Operation, "The active setup changed. Select the inspection opening again.".into());
            return;
        }
        match camcraft_app::commands::CreateOperation::agie_inspection(&self.world, &name, &tool, &drawing, chain, start) {
            Ok(cmd) => {
                self.history.execute(&self.world, cmd);
                self.doc_version += 1;
                self.pending.push_back(super::CommandKind::Select(Some(name.clone())));
                self.ui_target = super::UiTarget::Operation(name.clone());
                *self.status = format!("{name} created for nominal inspection with no machining condition");
            }
            Err(why) => self.refuse(ErrorScope::Operation, format!("Inspection opening refused: {why}")),
        }
    }

    pub(super) fn import_inspection_drawing(&mut self) {
        let Some(path) = crate::file_dialog::FileDialog::new().set_title("Import inspection drawing")
            .add_filter("DXF", &["dxf"]).pick_file() else { return; };
        let setup = camcraft_app::setup::active(&self.world);
        match camcraft_app::commands::ImportDxf::new(&self.world, setup.as_deref(), &path, &Default::default()) {
            Ok(cmd) => {
                let name = cmd.name().to_owned();
                self.history.execute(&self.world, cmd);
                self.doc_version += 1;
                *self.status = format!("Imported DXF drawing {name}");
            }
            Err(why) => self.refuse(ErrorScope::Operation, format!("Drawing import refused: {why}")),
        }
    }

    pub(super) fn export_agie_inspection(&mut self, name: &str) {
        let Some(path) = crate::file_dialog::FileDialog::new()
            .set_title("New Agie inspection directory • physical stock XY unknown (length and width 0)")
            .set_file_name("INSPECT")
            .save_file()
        else {
            return;
        };
        self.export_agie_inspection_to(name, &path);
    }

    pub(crate) fn export_agie_inspection_to(&mut self, name: &str, path: &Path) {
        *self.status = match camcraft_app::operation::export_agie_inspection(&self.world, name, path) {
            Ok(r) => format!(
                "{} {} • {} nominal spans • chain {} • {}",
                r.review, path.display(), r.nominal_blocks, r.chain, r.setup
            ),
            Err(why) => format!("Agie inspection export refused: {why}"),
        };
    }

    /// The Output choice: `true` writes one file per operation.
    pub(super) fn set_per_op_output(&mut self, per_op: bool) {
        // #389: routed to the active setup's own options when it has them.
        let next = camcraft_app::schema::PostOptions { per_op, ..posting::post_options(&self.world) };
        let done = if per_op { "post writes one file per operation" } else { "post writes one combined program" };
        self.route_post_options(next, done, "post options not changed", ErrorScope::Operation);
    }

    /// The program name a per-op post stamps on its files: the
    /// project's file stem, or `program` for an unsaved document.
    #[must_use]
    pub fn program_name(&self) -> String {
        self.project_path
            .as_deref()
            .and_then(Path::file_stem)
            .and_then(|s| s.to_str())
            .unwrap_or("program")
            .to_owned()
    }

    /// What a post of one file per operation into `dir` gave: the files and
    /// the earlier ones left there, or the refusal by name - writing nothing
    /// (posting's own law). The viewer shows the first file; the status line
    /// names how many were written and where. Returns whether files went out.
    pub(crate) fn show_per_op_post(&mut self, dir: PathBuf, result: Result<(Vec<posting::PostedFile>, Vec<PathBuf>), posting::Refusal>) -> bool {
        match result {
            Ok((files, leftover)) => {
                // #5955: a program went out; an earlier refusal is retired.
                self.post_refusal = None;
                self.clear_reason("Post warning");
                self.post_last_dir = Some(dir.clone());
                let lines: usize = files.iter().map(|f| f.posted.lines).sum();
                *self.status = format!(
                    "posted {} file(s), one per operation, {lines} lines in {} to {}",
                    files.len(),
                    posting::unit_word(self.units()),
                    dir.display()
                );
                if !leftover.is_empty() {
                    let names: Vec<String> = leftover
                        .iter()
                        .filter_map(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_owned))
                        .collect();
                    self.status = format!("{}; {} earlier file(s) left: {}", self.status, leftover.len(), names.join(", ")).into();
                }
                if let Some(line) = files.first().and_then(|f| f.posted.not_judged.clone()) {
                    self.warn_post(&line);
                }
                let warnings: Vec<String> = files.iter().flat_map(|f| f.posted.warnings.iter().cloned()).collect();
                self.append_post_warnings(warnings.iter().map(String::as_str));
                if let Some(first) = files.into_iter().next() {
                    let p = first.posted;
                    let not_judged = PostView::header_note(p.not_judged, &p.warnings);
                    self.post_view = Some(PostView {
                        path: first.path,
                        program: p.program,
                        line_pos: p.line_pos,
                        open: true,
                        line: 0,
                        blocks: p.blocks,
                        trace: false,
                        not_judged,
                    });
                    self.bind_post_warning();
                }
            }
            Err(err) => {
                // #6185: the line is the word; the reason is the refusal window and the Issues card.
                *self.status = camcraft_app::post_refusal_note::status_line(&err);
                self.post_refusal = Some(crate::egui_app::post_refusal::PostRefusal::new(self, dir, err));
                return false;
            }
        }
        true
    }

    /// A per-mount post's outcome (#388): the status line names the real
    /// split (#7055), every file with its setups, machine and post, and
    /// the file that the viewer shows (the first).
    pub(crate) fn show_posted_mounts(&mut self, files: Vec<posting::PostedMount>) {
        self.clear_reason("Post warning");
        let kind = posting::split_kind(&self.world);
        *self.status = posting::posted_files_note(kind, &files, posting::unit_word(self.units()));
        if let Some(line) = files.first().and_then(|f| f.posted.not_judged.clone()) {
            self.warn_post(&line);
        }
        let warnings: Vec<String> = files.iter().flat_map(|f| f.posted.warnings.iter().cloned()).collect();
        self.append_post_warnings(warnings.iter().map(String::as_str));
        if let Some(first) = files.into_iter().next() {
            let p = first.posted;
            let not_judged = PostView::header_note(p.not_judged, &p.warnings);
            self.post_view = Some(PostView {
                path: first.path,
                program: p.program,
                line_pos: p.line_pos,
                open: true,
                line: 0,
                blocks: p.blocks,
                trace: false,
                not_judged,
            });
            self.bind_post_warning();
        }
    }

    /// The post's front door: a folder when the Output is one file per
    /// operation, the program file otherwise.
    pub(super) fn post_program_dialog(&mut self) {
        if self.browser_build {
            // #1431: the browser downloads the one combined program (a
            // per-op post was refused before it got here).
            self.download_program();
            return;
        }
        // #7054: no key sees the text of a post file on the disk, so a
        // dialog that opens never shows an earlier dialog's answer.
        self.post_jobs.hold.forget();
        self.post_dialog = Some(crate::egui_app::post_dialog::PostDialogState::open(self));
    }
}
