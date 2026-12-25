//! What an external MCP server must pass before it starts and before each
//! request (#5179): the chat turn's reach, and the program the person trusted.
//! Provenance: our own design, specced from issue #5179; SHA-256 per FIPS 180-4 (`camcraft_kernel`).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::prefs::ExternalMcpServer;

/// How much of a program file is read at a time for its digest.
const READ_CHUNK: usize = 1 << 16;

/// Identity snapshot of the opened, verified executable file (#8343).
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileIdentity {
    dev: u64,
    ino: u64,
    len: u64,
    ctime: i64,
    ctime_nsec: i64,
}

#[cfg(unix)]
impl FileIdentity {
    fn of(meta: &std::fs::Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;
        Self { dev: meta.dev(), ino: meta.ino(), len: meta.len(), ctime: meta.ctime(), ctime_nsec: meta.ctime_nsec() }
    }
}

#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileIdentity {
    len: u64,
    creation_time: u64,
    last_write_time: u64,
}

#[cfg(windows)]
impl FileIdentity {
    fn of(meta: &std::fs::Metadata) -> Self {
        use std::os::windows::fs::MetadataExt;
        Self { len: meta.file_size(), creation_time: meta.creation_time(), last_write_time: meta.last_write_time() }
    }
}

#[cfg(not(any(unix, windows)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileIdentity {
    len: u64,
}

#[cfg(not(any(unix, windows)))]
impl FileIdentity {
    fn of(meta: &std::fs::Metadata) -> Self {
        Self { len: meta.len() }
    }
}

/// The verified external MCP executable held at its original path (#8343).
/// Starting the original path preserves sibling assets (posts, DLLs, launcher
/// helpers). On Windows the open handle denies write and delete sharing while
/// held; on Unix `verify_unchanged` compares `(dev, ino, size, ctime)` after
/// spawn and before the first request.
pub(super) struct VerifiedProgram {
    server_id: String,
    path: PathBuf,
    _file: File,
    identity: FileIdentity,
}

impl VerifiedProgram {
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// Confirm that `self.path` still resolves to the same file identity that
    /// was hashed before spawning (#8343).
    pub(super) fn verify_unchanged(&self) -> Result<(), String> {
        let now = std::fs::metadata(&self.path)
            .map_err(|e| format!("the program of '{}' could not be re-checked: {e}", self.server_id))?;
        if FileIdentity::of(&now) != self.identity {
            return Err(format!(
                "the program of '{}' changed after its hash was checked; the server was stopped",
                self.server_id
            ));
        }
        Ok(())
    }
}

/// The chat turn that wants an external server. It has no `Default` on
/// purpose: each caller states each field, so no field is forgotten open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    /// The model of the turn is a cloud model.
    pub cloud_model: bool,
    /// The chat's offline-only switch is on.
    pub offline_only: bool,
    /// The chat is in its read-only mode.
    pub read_only: bool,
}

/// Why this turn may not use a server, checked before each request.
/// Offline-only refuses each external server: CamCraft cannot see where an
/// external program sends its data.
pub(super) fn admit_turn(allow_cloud_data: bool, reach: &Reach) -> Result<(), String> {
    if reach.read_only {
        return Err("the chat is read-only: no external tool runs".into());
    }
    if reach.offline_only {
        return Err("the chat is offline-only: no external server runs".into());
    }
    if reach.cloud_model && !allow_cloud_data {
        return Err("this server's data may not go to a cloud model".into());
    }
    Ok(())
}

/// Verify `server`'s program against `trustedHash` and keep the opened file
/// handle so it can be launched at its original path (preserving sibling
/// assets like posts and DLLs) while checking identity (#8343).
/// The answer never holds the command.
pub(super) fn resolve_trusted(server: &ExternalMcpServer) -> Result<VerifiedProgram, String> {
    let id = &server.id;
    let Some(trusted) = server.trusted_hash.as_deref() else {
        return Err(format!("the external MCP server '{id}' has no trusted hash: its program was never trusted"));
    };
    let program = resolve(&server.command).map_err(|why| format!("the external MCP server '{id}': {why}"))?;
    let (file, identity, hash) =
        open_and_hash(&program).map_err(|why| format!("the program of '{id}' is not readable: {why}"))?;
    if hash != trusted {
        return Err(format!("the program of '{id}' is not the one that was trusted: its SHA-256 differs"));
    }
    Ok(VerifiedProgram { server_id: id.clone(), path: program, _file: file, identity })
}

/// A full path as it is; a bare name on `PATH`. A relative path with a
/// folder in it would depend on CamCraft's working folder, so it is refused.
fn resolve(command: &str) -> Result<PathBuf, String> {
    let path = Path::new(command);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    if command.contains(['/', '\\']) || path.components().count() != 1 {
        return Err("the command is a relative path; give a full path or a bare program name".into());
    }
    let dirs = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&dirs)
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| names(command).into_iter().map(move |name| dir.join(name)))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| "its program is not on PATH".into())
}

/// The file names that a bare command can have: on Windows also with each
/// ending of `PATHEXT`.
fn names(command: &str) -> Vec<String> {
    let mut out = vec![command.to_owned()];
    if cfg!(windows) {
        let endings = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        out.extend(endings.split(';').filter(|e| !e.is_empty()).map(|e| format!("{command}{e}")));
    }
    out
}

/// Open a file (on Windows without write/delete sharing so it cannot be
/// replaced while held), snapshot its identity, and return its lower-case SHA-256 hex.
fn open_and_hash(path: &Path) -> Result<(File, FileIdentity, String), String> {
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ (1): allow execution/reading, deny write and delete.
        opts.share_mode(1);
    }
    let mut file = opts.open(path).map_err(|e| e.to_string())?;
    let identity = FileIdentity::of(&file.metadata().map_err(|e| e.to_string())?);
    let mut hash = camcraft_geometry::solidcraft::Sha256::new();
    let mut buf = vec![0u8; READ_CHUNK];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        match buf.get(..n) {
            Some([]) | None => break,
            Some(got) => hash.update(got),
        }
    }
    Ok((file, identity, hash.finish_hex()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash_hex(bytes: &[u8]) -> String {
        let mut h = camcraft_geometry::solidcraft::Sha256::new();
        h.update(bytes);
        h.finish_hex()
    }

    #[test]
    fn resolve_trusted_keeps_original_path_and_verifies_identity() {
        let dir = std::env::temp_dir().join(format!("camcraft-8343-trust-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let exe = dir.join("tool.bin");
        let original = b"verified-payload";
        std::fs::write(&exe, original).expect("write");
        let server = ExternalMcpServer {
            id: "s".into(),
            command: exe.display().to_string(),
            trusted_hash: Some(hash_hex(original)),
            ..Default::default()
        };
        let verified = resolve_trusted(&server).expect("trusted");
        assert_eq!(verified.path(), exe.as_path(), "must run from original path so sibling files stay visible");
        assert!(verified.verify_unchanged().is_ok());

        #[cfg(unix)]
        {
            let replacement = dir.join("tool.new");
            std::fs::write(&replacement, b"tampered-payload").expect("write new");
            std::fs::rename(&replacement, &exe).expect("replace");
            assert!(verified.verify_unchanged().is_err(), "replaced file must fail identity check");
        }

        #[cfg(windows)]
        {
            let write_attempt = std::fs::OpenOptions::new().write(true).open(&exe);
            assert!(write_attempt.is_err(), "write sharing must be denied while held on Windows");
            let remove_attempt = std::fs::remove_file(&exe);
            assert!(remove_attempt.is_err(), "delete sharing must be denied while held on Windows");
        }

        drop(verified);
        std::fs::write(&exe, b"after-drop").expect("file can be replaced after guard drops");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
