//! The setup sheet and machined-stock STL exports (M3.2 D, M7.2 D), and
//! their browser downloads (#1437): one builder makes the bytes, the
//! desktop writes them to the picked path and the browser build hands the
//! same bytes to `browser_files::offer`.
//! Provenance: our own law (issues #1431, #1437); no vendor material consulted.

use std::path::PathBuf;

use camcraft_app::export_files;

use super::State;
use crate::browser_files;

/// The setup sheets' download (and default save) name.
const SHEET_NAME: &str = "setup-sheets.txt";
/// The machined stock's download (and default save) name.
const STOCK_NAME: &str = "machined-stock.stl";

impl State {
    /// "Export setup sheets…": a download in the browser, else a save
    /// picker and a write.
    pub(super) fn setup_sheet_dialog(&mut self) {
        if !self.browser_build {
            if let Some(path) = save_sheet_dialog() {
                self.setup_sheet_path(path);
            }
            return;
        }
        let (text, count) = export_files::setup_sheets_text(&self.world);
        match browser_files::offer(SHEET_NAME, text.as_bytes(), "text/plain") {
            Ok(()) => {
                self.clear_reason("Export");
                *self.status = format!("{count} setup sheet(s) saved as {SHEET_NAME} (downloaded)");
            }
            Err(err) => self.fail("Export", "sheet download failed", err.to_string()),
        }
    }

    /// "Export machined stock…": a download in the browser, else a save
    /// picker and a write.
    pub(super) fn export_stock_dialog(&mut self) {
        if !self.browser_build {
            if let Some(path) = save_stl_dialog() {
                self.export_stock_path(path);
            }
            return;
        }
        let (bytes, n) = match self.stock_stl_bytes() {
            Ok(b) => b,
            Err(err) => {
                self.fail("Export", "stock export refused", err.to_string());
                return;
            }
        };
        match browser_files::offer(STOCK_NAME, &bytes, "application/octet-stream") {
            Ok(()) => {
                self.clear_reason("Export");
                *self.status = format!("machined stock: {n} facets saved as {STOCK_NAME} (downloaded)");
            }
            Err(err) => self.fail("Export", "stock download failed", err.to_string()),
        }
    }

    /// M7.2 D: the machined stock as STL bytes and its facet count. The
    /// view the viewport traces is reused when it is the whole program
    /// (the mesh cache keys on it); otherwise - transport up, or no GPU
    /// eye asked yet - the whole program is walked here. A refusal (no
    /// stock, an open extraction) is its reason.
    fn stock_stl_bytes(&mut self) -> Result<(Vec<u8>, usize), String> {
        let fv = match &self.field_view {
            Some(Ok(fv)) if self.sim.is_none() => std::sync::Arc::clone(fv),
            _ => std::sync::Arc::new(camcraft_app::stock_view::field_view(&self.world).map_err(|e| e.to_string())?),
        };
        self.stock_mesh.get(&fv).and_then(|m| camcraft_app::stock_export::file_bytes(&m))
    }

    /// M7.2 D: extract the machined stock and write it as STL to `path`.
    /// A refusal (no stock, an open extraction, a write error) is the
    /// status line.
    pub(super) fn export_stock_path(&mut self, path: PathBuf) {
        let (bytes, n) = match self.stock_stl_bytes() {
            Ok(b) => b,
            Err(err) => {
                self.fail("Export", "stock export refused", err.to_string());
                return;
            }
        };
        match export_files::write_to(&path, bytes) {
            Ok(()) => {
                self.clear_reason("Export");
                *self.status = format!("machined stock: {n} facets written to {}", path.display());
            }
            Err(err) => self.fail("Export", "stock export write failed", err.to_string()),
        }
    }

    /// Write every setup's sheet to `path` (M3.2 stage D, #6896: the app
    /// writer that MCP shares); the status line is the only effect.
    pub(super) fn setup_sheet_path(&mut self, path: PathBuf) {
        match export_files::export_setup_sheets_to(&self.world, &path) {
            Ok(count) => {
                self.clear_reason("Export");
                *self.status = format!("{count} setup sheet(s) written to {}", path.display());
            }
            Err(err) => self.fail("Export", "sheet write failed", err.to_string()),
        }
    }
}

fn save_stl_dialog() -> Option<PathBuf> {
    crate::file_dialog::FileDialog::new()
        .add_filter("STL", &["stl"])
        .set_file_name(STOCK_NAME)
        .save_file()
}

fn save_sheet_dialog() -> Option<PathBuf> {
    // Plain text on purpose: the sheet is meant to be read on paper
    // next to the machine, so the format is whatever Notepad opens.
    crate::file_dialog::FileDialog::new()
        .add_filter("Text", &["txt"])
        .set_file_name(SHEET_NAME)
        .save_file()
}
