//! `ImportDwg` (#3203): optional external-process `.dwg` -> `.dxf` conversion
//! via user-installed LibreDWG `dwg2dxf`, routed through `ImportDxf`.
//!
//! Clean-room / GPL separation: never links LibreDWG and never bundles any
//! converter binary; invokes `dwg2dxf` directly (no shell) in a temp dir
//! with a strict timeout and output byte cap.

use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use std::time::Duration;

use flecs_ecs::prelude::World;

use crate::clock::Instant;
use crate::commands::import_dxf::{DxfOptions, ImportDxf};
use crate::commands::{Command, CommandError};
use camcraft_geometry::drawing;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Cap on the converter stderr that is carried into the warning text: a
/// chatty converter must not be able to inflate the warning string (an
/// unbounded stderr once turned 61 KiB of noise into a 61,449-character
/// warning). The excess is dropped and named by byte count.
const STDERR_CAP: usize = 4096;

/// Import a `.dwg` file by converting it with user-installed `dwg2dxf`
/// and feeding the resulting `.dxf` through [`ImportDxf`].
pub struct ImportDwg {
    inner: ImportDxf,
    warning: Option<String>,
}

impl ImportDwg {
    /// Convert `path` using `converter` (or `dwg2dxf` on `PATH` when `None`)
    /// with the default 30 s timeout, then import via [`ImportDxf`].
    pub fn new(
        world: &World,
        setup: Option<&str>,
        path: &Path,
        converter: Option<&Path>,
        options: &DxfOptions,
    ) -> Result<Self, CommandError> {
        Self::with_timeout(world, setup, path, converter, options, DEFAULT_TIMEOUT)
    }

    /// Same as [`Self::new`] with an explicit process timeout.
    pub fn with_timeout(
        world: &World,
        setup: Option<&str>,
        path: &Path,
        converter: Option<&Path>,
        options: &DxfOptions,
        timeout: Duration,
    ) -> Result<Self, CommandError> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !ext.eq_ignore_ascii_case("dwg") {
            return Err(CommandError::Dxf(format!(
                "expected a .dwg file, got '{}'",
                path.display()
            )));
        }
        // The converter runs with the temp dir as its working directory, so a
        // relative input would be looked up there. Resolve it against the
        // caller's directory first.
        let input = std::fs::canonicalize(path)
            .map_err(|e| CommandError::Dxf(format!("cannot read {}: {e}", path.display())))?;
        let tmp = TempDir::new()?;
        let out_dxf = tmp.path.join("converted.dxf");
        let bin = converter.unwrap_or_else(|| Path::new("dwg2dxf"));
        let conv_warn = run_converter(bin, &input, &out_dxf, &tmp.path, timeout)?;

        let cap = u64::try_from(drawing::ImportLimits::default().max_bytes).unwrap_or(u64::MAX);
        let meta = std::fs::metadata(&out_dxf).map_err(|e| {
            CommandError::Dxf(format!(
                "dwg2dxf produced no DXF output at {}: {e} (save as DXF in your CAD program)",
                out_dxf.display()
            ))
        })?;
        if meta.len() > cap {
            return Err(CommandError::Dxf(format!(
                "dwg2dxf output exceeds the {} byte DXF limit (got {} bytes); save a smaller DXF in your CAD program",
                cap,
                meta.len()
            )));
        }

        let mut opts = options.clone();
        if opts.name.is_none() {
            opts.name = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned);
        }
        let inner = ImportDxf::new(world, setup, &out_dxf, &opts)?;
        let parts: Vec<String> = [conv_warn, skipped_text(inner.data().summary()), inner.warning().map(str::to_owned)]
            .into_iter()
            .flatten()
            .collect();
        let warning = (!parts.is_empty()).then(|| parts.join("; "));
        Ok(Self { inner, warning })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        self.inner.name()
    }

    #[must_use]
    pub fn warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }
}

impl Command for ImportDwg {
    fn apply(&self, world: &World) {
        self.inner.apply(world);
    }

    fn invert(&self, world: &World) {
        self.inner.invert(world);
    }
}

/// The skipped-entity counts of the converted DXF as warning text, or `None`
/// when nothing was skipped.
fn skipped_text(summary: &drawing::ImportSummary) -> Option<String> {
    let total: usize = summary.skipped.values().sum();
    if total == 0 {
        return None;
    }
    let kinds: Vec<String> = summary.skipped.iter().map(|(kind, n)| format!("{kind} x{n}")).collect();
    Some(format!("skipped {total} unsupported entities ({})", kinds.join(", ")))
}

fn run_converter(
    bin: &Path,
    dwg_path: &Path,
    out_dxf: &Path,
    work_dir: &Path,
    timeout: Duration,
) -> Result<Option<String>, CommandError> {
    // The converter's stderr goes to a log file in the temp directory and its
    // stdout is dropped: pipes left unread until the child exits deadlock
    // once the 64 KiB pipe buffer fills, and the post-exit read can also
    // block past the deadline while a background child holds the pipe ends.
    // A file never blocks the read, and it dies with the temp directory.
    let err_log = work_dir.join("dwg2dxf.stderr.log");
    let log = std::fs::File::create(&err_log)
        .map_err(|e| CommandError::Dxf(format!("cannot create dwg2dxf log file: {e}")))?;
    let mut child = ProcessCommand::new(bin)
        .arg("-o")
        .arg(out_dxf)
        .arg(dwg_path)
        .current_dir(work_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                CommandError::Dxf(
                    "dwg2dxf not found on PATH - install LibreDWG `dwg2dxf` or save as DXF in your CAD program"
                        .to_owned(),
                )
            } else {
                CommandError::Dxf(format!(
                    "failed to launch dwg2dxf ({}): {e} - install `dwg2dxf` or save as DXF",
                    bin.display()
                ))
            }
        })?;

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stderr = capped_log_text(&err_log);
                if !status.success() {
                    let detail = if stderr.is_empty() {
                        format!("exit status {status}")
                    } else {
                        stderr
                    };
                    return Err(CommandError::Dxf(format!(
                        "dwg2dxf failed ({detail}) - save as DXF in your CAD program"
                    )));
                }
                return Ok((!stderr.is_empty()).then(|| format!("dwg2dxf: {stderr}")));
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CommandError::Dxf(format!(
                        "dwg2dxf timed out after {} ms - save as DXF in your CAD program",
                        timeout.as_millis()
                    )));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(CommandError::Dxf(format!("dwg2dxf wait failed: {e}")));
            }
        }
    }
}

/// Read at most [`STDERR_CAP`] bytes of the converter log and return the text
/// for the warning. A longer log is cut at a character boundary and the
/// dropped tail is named by byte count. Reading a file never blocks the way
/// an unread pipe read would, and a background child that is still writing
/// only contributes the bytes it has already flushed.
fn capped_log_text(path: &Path) -> String {
    use std::io::Read;
    let total = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let mut buf = Vec::new();
    if let Ok(mut f) = std::fs::File::open(path) {
        let _ = f.by_ref().take(STDERR_CAP as u64 + 1).read_to_end(&mut buf);
    }
    if total <= STDERR_CAP as u64 {
        return String::from_utf8_lossy(&buf).trim().to_owned();
    }
    let end = STDERR_CAP.min(buf.len());
    // The cut can land inside a UTF-8 sequence; the lossy conversion shows a
    // replacement character there rather than panicking on the boundary.
    let shown = String::from_utf8_lossy(&buf[..end]).trim().to_owned();
    let omitted = total.saturating_sub(end as u64);
    format!("{shown}... ({omitted} more bytes)")
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Result<Self, CommandError> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("camcraft-dwg-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&path)
            .map_err(|e| CommandError::Dxf(format!("cannot create temp dir: {e}")))?;
        Ok(Self { path })
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
