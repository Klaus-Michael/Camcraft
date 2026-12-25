//! `--job <project>` (#2588): the `camcraft-cli` beside this program writes the sim job of
//! the project to a temporary folder, which goes away with the [`Temp`] value. The CLI is
//! never looked up on `PATH`, and no shell runs.
//! Provenance: our own `camcraft-cli sim-job` command line.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A new temporary folder, removed on drop.
pub(super) struct Temp(PathBuf);

impl Temp {
    fn new() -> Result<Self, String> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        let path = std::env::temp_dir().join(format!("camcraft-sim-job-{}-{t}-{n}", std::process::id()));
        let mut dir = std::fs::DirBuilder::new();
        // The job holds the project's geometry: only this user reads it.
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut dir, 0o700);
        dir.create(&path).map_err(|e| format!("cannot make the temporary folder {}: {e}", path.display()))?;
        Ok(Self(path))
    }

    /// The job directory inside the folder.
    pub(super) fn job(&self) -> PathBuf {
        self.0.join("job")
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            eprintln!("camcraft-sim: the temporary folder {} stays: {e}", self.0.display());
        }
    }
}

/// Export the job of `setup` of `project`.
///
/// # Errors
/// A missing `camcraft-cli`, by the path looked for, or the CLI's own refusal.
pub(super) fn export(project: &str, setup: Option<&str>) -> Result<Temp, String> {
    let bad = |why: String| format!("--job {project}: {why}");
    let exe = std::env::current_exe().map_err(|e| bad(format!("the folder of camcraft-sim is not known: {e}")))?;
    let cli = exe.with_file_name(format!("camcraft-cli{}", std::env::consts::EXE_SUFFIX));
    if !cli.is_file() {
        return Err(bad(format!("camcraft-cli is not beside camcraft-sim: there is no {}", cli.display())));
    }
    let temp = Temp::new().map_err(bad)?;
    let mut command = Command::new(&cli);
    command.arg("sim-job").arg(project);
    if let Some(name) = setup {
        command.arg("--setup").arg(name);
    }
    let out = command
        .arg("-o")
        .arg(temp.job())
        .stdin(Stdio::null())
        .output()
        .map_err(|e| bad(format!("cannot run {}: {e}", cli.display())))?;
    if !out.status.success() {
        let said = format!("{}{}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
        return Err(bad(format!("camcraft-cli sim-job failed ({}):\n{}", out.status, said.trim())));
    }
    Ok(temp)
}
