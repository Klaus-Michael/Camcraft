//! Bounded reads of the files that the lint commands take (rule files and NC programs), so that
//! a huge or non-text file is a clean error and not an out-of-memory stop (AGENTS.md Prime
//! Directive). Our own code, written for the CamCraft fold-in (#6873).

use std::io::Read;
use std::path::{Path, PathBuf};

use thiserror::Error;

/// The largest NC program that a lint command reads: 64 MiB. A program above it is refused by
/// name; it is a software limit of this crate, not a limit of a control.
pub const MAX_PROGRAM_BYTES: u64 = 64 * 1024 * 1024;

/// The largest rule file that [`crate::RuleSet::load`] reads: 4 MiB (the shipped files are
/// below 20 KiB).
pub const MAX_RULE_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// A file could not be read as text within its limit.
#[derive(Debug, Error)]
pub enum ReadError {
    #[error("cannot read {}: {source}", .path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{} is larger than the limit of {limit} bytes", .path.display())]
    TooLarge { path: PathBuf, limit: u64 },
    #[error("{} is not UTF-8 text (first bad byte at offset {offset})", .path.display())]
    NotUtf8 { path: PathBuf, offset: usize },
}

/// Reads a UTF-8 text file of at most `limit` bytes. The read stops after `limit + 1` bytes, so
/// a file that grows while it is read, or a device that never ends, cannot exhaust memory.
pub fn read_text(path: &Path, limit: u64) -> Result<String, ReadError> {
    let io = |source| ReadError::Io {
        path: path.to_path_buf(),
        source,
    };
    let file = std::fs::File::open(path).map_err(io)?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if u64::try_from(bytes.len()).map_or(true, |n| n > limit) {
        return Err(ReadError::TooLarge {
            path: path.to_path_buf(),
            limit,
        });
    }
    String::from_utf8(bytes).map_err(|e| ReadError::NotUtf8 {
        path: path.to_path_buf(),
        offset: e.utf8_error().valid_up_to(),
    })
}
