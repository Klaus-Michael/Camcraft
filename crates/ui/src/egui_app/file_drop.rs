//! Drag and drop a model file onto the window (issue #1450). While a file
//! is dragged over the window the viewport wears a plain "Drop to import
//! model" hint (#1876); a single drop of a model file the Model dialog reads
//! (`crate::model_files`: `stl`, `obj`, `step`, `stp`, a Solidcraft `sc`,
//! #1456, and on the desktop each qualified native CAD format, #1876)
//! queues `CommandKind::ImportFile` - the Model
//! dialog's own import path, so the worker, the update-or-spawn decision
//! and the one undoable command are shared, not copied. Several files, an
//! unsupported extension, a folder or a path that is no file (the
//! browser hands over a bare name) is refused by name on the status line and
//! leaves the project unchanged. The hint and the drop are view state;
//! the document only changes through the import command.
//! Provenance: our own code over egui's public `RawInput` drop fields; no
//! HSMWorks material.

use std::path::{Path, PathBuf};

use egui::{Align2, FontId, Rect, Stroke, Ui};

use crate::state::{CommandKind, State};

/// The hint painted over the viewport while a file hovers (also what the
/// structural test reads).
pub(super) const HINT: &str = "Drop to import model";

use crate::model_files;

fn label(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// The one file to import, or the refusal that names why not.
pub(super) fn classify(paths: &[PathBuf]) -> Result<PathBuf, String> {
    let [path] = paths else {
        return match paths.len() {
            0 => Err(String::from("drop refused: no file was dropped")),
            n => Err(format!("drop refused: {n} files were dropped; drop one model file at a time")),
        };
    };
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !model_files::accepts(&ext) {
        return Err(format!(
            "drop refused: {} is not a model file (read: .{})",
            label(path),
            model_files::extensions().join(", .")
        ));
    }
    if !path.is_file() {
        return Err(format!("drop refused: {} is not a readable file", label(path)));
    }
    Ok(path.clone())
}

/// Once a frame: take a finished drop (queue the import or refuse it).
/// Disk paths run through `classify` -> `CommandKind::ImportFile`;
/// bare-name drops with bytes (browser drops, or in-memory drops) route
/// through `file_pick`.
pub(super) fn take_drop(ui: &Ui, state: &mut State) {
    let files = ui.ctx().input(|i| i.raw.dropped_files.clone());
    if files.is_empty() {
        return;
    }
    state.clear_reason("Drop");
    // #1863, #5148: one `.dxf` or `.svg` is a profile for the active setup's stock.
    if let [file] = files.as_slice()
        && super::dxf_drop::is_drawing(file.path())
    {
        super::dxf_drop::take(state, file);
        return;
    }
    let owner = state.document_id();
    #[cfg(not(target_arch = "wasm32"))]
    if files.len() != 1 || files[0].path().is_file() {
        let paths: Vec<PathBuf> = files.iter().map(|f| f.path().to_path_buf()).collect();
        match classify(&paths) {
            Ok(path) => state.pending.push_back(CommandKind::ImportFile(path)),
            Err(msg) => state.fail("Drop", "drop refused", msg.trim_start_matches("drop refused: ")),
        }
        return;
    }
    let [file] = files.as_slice() else {
        state.fail("Drop", "drop refused", format!(
            "{} files were dropped; drop one model file at a time",
            files.len()
        ));
        return;
    };
    let path = file.path().to_path_buf();
    let name = label(&path);
    // #1876: the browser cannot start cadmpeg; a qualified native file is
    // refused with the way out, not as "not a model file".
    #[cfg(target_arch = "wasm32")]
    if let Some(why) = camcraft_app::geometry::import::native::browser_refusal(&path) {
        state.fail("Drop", "drop refused", why.to_string());
        return;
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !model_files::accepts(&ext) {
        state.fail("Drop", "drop refused", format!(
            "{name} is not a model file (read: .{})",
            model_files::extensions().join(", .")
        ));
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    match file.bytes() {
        Ok(bytes) => match check_drop_bytes(&name, Ok(bytes)) {
            Ok(data) => deliver_model_bytes(ui.ctx(), owner, name, Ok(data)),
            Err(why) => state.fail("Drop", "drop refused", why.to_string()),
        },
        Err(why) => state.fail("Drop", "drop refused", format!("{name} is not a readable file ({why})")),
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(wf) = file.web_file()
            && let Some(why) = crate::file_pick::too_big(&name, wf.size())
        {
            state.fail("Drop", "drop refused", why.to_string());
            return;
        }
        *state.status = format!("reading {name}…");
        let file = std::sync::Arc::clone(file);
        let ctx = ui.ctx().clone();
        wasm_bindgen_futures::spawn_local(async move {
            let bytes = check_drop_bytes(&name, file.bytes_async().await);
            if let Err(why) = &bytes {
                diag_warn!("file drop: {name}: {why}");
            }
            deliver_model_bytes(&ctx, owner, name, bytes);
        });
    }
}

fn check_drop_bytes(name: &str, bytes: Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    bytes.and_then(|data| match crate::file_pick::too_big(name, data.len() as f64) {
        Some(why) => Err(why),
        None => Ok(data),
    })
}

fn deliver_model_bytes(
    ctx: &egui::Context,
    owner: crate::state::DocumentId,
    name: String,
    bytes: Result<Vec<u8>, String>,
) {
    crate::file_pick::deliver(crate::file_pick::PickedFile {
        purpose: crate::file_pick::PickFor::Model,
        owner: Some(owner),
        name,
        bytes,
    });
    ctx.request_repaint();
}

/// The hint over the viewport's rect while a file hovers the window.
pub(super) fn paint_hint(ui: &Ui, rect: Rect, pal: &super::theme::Tokens) {
    if !ui.ctx().input(|i| !i.raw.hovered_files.is_empty()) {
        return;
    }
    let painter = ui.painter_at(rect);
    let inset = pal.window_margin.clamp(0.0, (rect.width().min(rect.height()) * 0.4).max(0.0));
    let radius = f32::from(pal.radius_window);
    let stroke_w = (pal.font_label / 5.5).clamp(1.0, 6.0);
    let font_px = (pal.font_label * 2.0).max(12.0);
    painter.rect_filled(rect, 0.0, pal.drop_veil);
    painter.rect_stroke(
        rect.shrink(inset),
        radius,
        Stroke::new(stroke_w, pal.overlay_text),
        egui::StrokeKind::Inside,
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, HINT, FontId::proportional(font_px), pal.overlay_text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(path: &str) -> PathBuf {
        PathBuf::from(path)
    }

    #[test]
    fn refusals_name_the_file_and_the_reason() {
        assert!(classify(&[]).is_err());
        assert!(classify(&[d("a.stl"), d("b.stl")]).expect_err("two").contains("2 files"));
        assert!(classify(&[d("notes.txt")]).expect_err("ext").contains("notes.txt is not a model file"));
        assert!(classify(&[d("missing.STEP")]).expect_err("gone").contains("missing.STEP is not a readable file"));
    }

    #[test]
    fn a_solidcraft_design_drop_queues_the_import() {
        // #1456: `.sc` is a model file; the import refuses a damaged one by name.
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/solidcraft_for_beginners.sc");
        assert_eq!(classify(std::slice::from_ref(&sample)), Ok(sample.clone()));
        assert!(classify(&[d("gone.SC")]).expect_err("gone").contains("gone.SC is not a readable file"));
        assert!(classify(&[d("notes.txt")]).expect_err("ext").contains(".sc, .solidcraft)"));
    }

    #[test]
    fn a_solidcraft_extension_drop_uses_the_model_filter_case_insensitively() {
        let dir = std::env::temp_dir().join(format!("camcraft-drop-solidcraft-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp directory");
        for name in ["part.solidcraft", "part.SoLiDcRaFt"] {
            let path = dir.join(name);
            std::fs::write(&path, b"placeholder").expect("temp file");
            assert_eq!(classify(std::slice::from_ref(&path)), Ok(path.clone()));
        }
        assert!(classify(&[d("gone.SOLIDCRAFT")]).expect_err("gone").contains("gone.SOLIDCRAFT is not a readable file"));
        std::fs::remove_dir_all(dir).expect("remove temp directory");
    }

}
