//! The shipped data directories (post scripts, machine files) read from
//! disk at RUN time, with one cached read per file (#2282).
//!
//! Each release package ships `assets/<kind>/` beside the executable
//! (`cargo xtask release` `ASSET_DIRS`, `scripts/package-*.sh`; the
//! v0.22.0 Windows zip holds `assets/{machines,posts,scripts,themes,ui}`
//! beside `camcraft-ui.exe`). The lookup is a candidate walk, and the
//! first existing directory wins for the whole kind (files are never
//! mixed from two directories):
//!
//! 1. `<exe dir>/assets/<kind>` - the zip, the installer, the Linux
//!    tarball, deb/rpm (`/usr/lib/camcraft`), AppImage, flatpak, snap;
//! 2. `<app>/Contents/Resources/assets/<kind>` - the macOS app bundle;
//! 3. `<profile>/../../assets/<kind>` - a dev run from `target/<profile>/`;
//! 4. `<this crate>/../../assets/<kind>` - the source tree, for the test
//!    binaries in `target/*/deps/` (a path, not a compiled-in copy).
//!
//! The exe path is the real file: a symbolic link to the exe (a
//! `camcraft-cli` on the PATH, the usual macOS set-up) is resolved first,
//! so the walk starts in the install folder, not in the link's folder
//! (#3028). A copy of the exe is not a link and finds nothing.
//!
//! Candidates 3 and 4 apply only when the exe is in a cargo build tree
//! of the old or the new cargo build-dir layout ([`cargo_profile_dir`]).
//! An installed exe without its `assets/<kind>` folder
//! is refused by name: it never reads the build machine's checkout, nor
//! `/usr/assets` or `C:\assets`. There is no per-user copy: it could
//! shadow the shipped files with no warning (review of #2293).
//!
//! No directory found, or a file missing or unreadable in it, is an
//! `Err` that names the file and the directory - never a panic, never a
//! silent substitute. The browser build has no disk: its callers keep a
//! compiled-in copy for `wasm32` only.
//!
//! Provenance: our own resolver, specced from the package layouts of
//! this repository and cargo's documented build-directory layout.

use std::collections::HashMap;
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The largest data file read (a hostile-input cap): the biggest shipped
/// post script is far below it.
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;
/// Byte limit for user tool, holder, fixture and component library files.
/// These hold meshes: one fixture has up to 2,000,000 facets, at about 200
/// bytes each. The writers check the same limit ([`check_written_size`]).
pub const MAX_LIBRARY_BYTES: u64 = 1 << 30;
/// Byte limit for project files (`.camproj`), the limit of a model file.
/// A project holds each facet of its models, at about 380 bytes each. The
/// save checks the same limit ([`check_written_size`]).
pub const MAX_PROJECT_BYTES: u64 = 4 << 30;
/// Maximum files inspected in one folder scan.
pub const MAX_SCAN_FILES: usize = 256;
/// Maximum cumulative bytes read across one folder scan.
pub const MAX_SCAN_BYTES: u64 = 32 * 1024 * 1024;

/// The profile folder of a cargo build tree that holds `exe_dir`, or
/// `None` for an installed exe. Cargo has two layouts (#2316):
///
/// - old: the exe is in `target/<profile>` or its `deps` / `examples`
///   child, and the profile folder holds cargo's `.fingerprint`;
/// - new build-dir layout: a test or example exe is in
///   `target/<profile>/build/<pkg>/<hash>/out`, the uplifted binaries
///   stay in `target/<profile>`, and there is no `.fingerprint` there.
///   The profile folder then holds `build/camcraft-post`, the unit folder
///   of this crate, which every exe that reads data files links.
pub fn cargo_profile_dir<'a>(exe_dir: &'a Path, is_dir: &dyn Fn(&Path) -> bool) -> Option<&'a Path> {
    let name = |p: &Path| p.file_name().and_then(std::ffi::OsStr::to_str).map(str::to_owned);
    let profile = match name(exe_dir).as_deref() {
        Some("deps" | "examples") => exe_dir.parent()?,
        Some("out") => {
            // out -> <hash> -> <pkg> -> build -> <profile>
            let build = exe_dir.parent()?.parent()?.parent()?;
            if name(build).as_deref() == Some("build") { build.parent()? } else { exe_dir }
        }
        _ => exe_dir,
    };
    let in_tree =
        is_dir(&profile.join(".fingerprint")) || is_dir(&profile.join("build").join(env!("CARGO_PKG_NAME")));
    in_tree.then_some(profile)
}

/// The directory candidates for one kind (`posts`, `machines`) in
/// precedence order (see the module doc). `is_dir` decides if the exe is
/// in a cargo build tree, which alone allows the dev candidates.
#[must_use]
pub fn candidates(kind: &str, exe: Option<&Path>, manifest: Option<&Path>, is_dir: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut out = Vec::with_capacity(4);
    let exe_dir = exe.and_then(Path::parent);
    if let Some(dir) = exe_dir {
        out.push(dir.join("assets").join(kind));
        if dir.file_name().is_some_and(|n| n == std::ffi::OsStr::new("MacOS"))
            && let Some(contents) = dir.parent()
        {
            out.push(contents.join("Resources").join("assets").join(kind));
        }
    }
    let Some(profile) = exe_dir.and_then(|d| cargo_profile_dir(d, is_dir)) else {
        return out;
    };
    if let Some(repo) = profile.parent().and_then(Path::parent) {
        out.push(repo.join("assets").join(kind));
    }
    if let Some(repo) = manifest.and_then(Path::parent).and_then(Path::parent) {
        out.push(repo.join("assets").join(kind));
    }
    out
}

/// The first candidate `is_dir` accepts, or a sentence that names each
/// place looked at.
pub fn resolve(kind: &str, exe: Option<&Path>, manifest: Option<&Path>, is_dir: impl Fn(&Path) -> bool) -> Result<PathBuf, String> {
    let all = candidates(kind, exe, manifest, &is_dir);
    if let Some(dir) = all.iter().find(|p| is_dir(p)) {
        return Ok(dir.clone());
    }
    let looked: Vec<String> = all.iter().map(|p| p.display().to_string()).collect();
    Err(format!(
        "no {kind} folder found - the program needs its assets/{kind} directory beside the executable (looked in: {}). {COPY_HINT}",
        if looked.is_empty() { "nowhere: no executable path".to_owned() } else { looked.join(", ") }
    ))
}

/// The fix that the refusal names (#3028). No setting or environment
/// variable points at an assets folder: a copy of the exe does not take
/// its assets with it.
pub const COPY_HINT: &str = "Start the program from its install folder, or through a symbolic link to the \
     installed executable: a copy of the executable has no assets beside it.";

/// The real file of `exe` (#3028). A symbolic link is resolved, so the
/// lookup starts beside the installed exe and not beside the link.
/// `current_exe` gives the link path on macOS and Windows; Linux reads
/// `/proc/self/exe`, which is already the real file. Only a link is
/// resolved: a plain path stays as it is (on Windows `canonicalize` would
/// add the `\\?\` prefix to each message). A link that does not resolve
/// stays the link path, and the refusal names its folder.
#[must_use]
pub fn real_exe(exe: PathBuf) -> PathBuf {
    let is_link = std::fs::symlink_metadata(&exe).is_ok_and(|m| m.file_type().is_symlink());
    if !is_link {
        return exe;
    }
    std::fs::canonicalize(&exe).unwrap_or(exe)
}

/// One kind's directory and its read cache. A file is read once; later
/// calls (and failures) come from the cache, so no caller reads per frame.
#[derive(Debug)]
pub struct DataFiles {
    dir: Result<PathBuf, String>,
    cache: Mutex<HashMap<String, Result<Arc<str>, String>>>,
}

impl DataFiles {
    /// Files of `dir`, or the reason there is no directory.
    #[must_use]
    pub fn new(dir: Result<PathBuf, String>) -> Self {
        Self { dir, cache: Mutex::new(HashMap::new()) }
    }

    /// [`resolve`] wired to the running process: the real exe path (a
    /// link resolved, [`real_exe`]), and this crate's source tree as the
    /// last resort of a cargo build tree.
    #[must_use]
    pub fn from_process(kind: &str) -> Self {
        let exe = std::env::current_exe().ok().map(real_exe);
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        Self::new(resolve(kind, exe.as_deref(), Some(manifest), Path::is_dir))
    }

    /// The resolved directory, or why none.
    pub fn dir(&self) -> Result<&Path, String> {
        self.dir.as_deref().map_err(Clone::clone)
    }

    /// The full path of `file` in the directory.
    pub fn path_of(&self, file: &str) -> Result<PathBuf, String> {
        self.dir().map(|d| d.join(file))
    }

    /// The text of `file`, read on first use and cached. The error names
    /// the file and the directory.
    pub fn read(&self, file: &str) -> Result<Arc<str>, String> {
        let mut cache = self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(hit) = cache.get(file) {
            return hit.clone();
        }
        let got = self.dir().and_then(|dir| read_file(dir, file)).map(Arc::from);
        cache.insert(file.to_owned(), got.clone());
        got
    }
}

/// The files directly inside `dir` whose extension is `ext` (case-insensitive,
/// no dot), read from the folder now and never cached (#2380).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FileList {
    /// File names, sorted.
    pub names: Vec<String>,
    /// Entries left out (a name that is not UTF-8), for the caller's log:
    /// one odd entry never hides the others.
    pub skipped: Vec<String>,
}

/// List the `ext` files of `dir`. A folder that does not read is an `Err`
/// that names it; the caller decides to show an empty list and log why.
pub fn list_files(dir: &Path, ext: &str) -> Result<FileList, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("cannot list {}: {e}", dir.display()))?;
    let mut out = FileList::default();
    for path in rd.filter_map(Result::ok).map(|e| e.path()) {
        if !path.is_file() || !path.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext)) {
            continue;
        }
        match path.file_name().and_then(std::ffi::OsStr::to_str) {
            Some(name) => out.names.push(name.to_owned()),
            None => out.skipped.push(format!("{}: the file name is not UTF-8", path.display())),
        }
    }
    out.names.sort();
    Ok(out)
}

/// One uncached read of `file` in `dir`: capped at [`MAX_BYTES`], UTF-8
/// only, and every error names the file and the directory.
pub fn read_file(dir: &Path, file: &str) -> Result<String, String> {
    let path = dir.join(file);
    let where_ = || format!("{file} in {}", dir.display());
    let f = std::fs::File::open(&path).map_err(|e| format!("{}: {e}", where_()))?;
    let mut buf = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(f, MAX_BYTES + 1), &mut buf)
        .map_err(|e| format!("{}: read failed: {e}", where_()))?;
    if buf.len() as u64 > MAX_BYTES {
        return Err(format!("{}: over the {MAX_BYTES}-byte limit - refused", where_()));
    }
    let text = String::from_utf8(buf).map_err(|_| format!("{}: not UTF-8 text", where_()))?;
    Ok(text)
}

/// A refusal when reading a bounded regular file.
#[derive(Debug, thiserror::Error)]
pub enum RegularFileReadError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("path must name a regular file")]
    NotRegular,
    #[error("file exceeds the byte limit")]
    TooLarge,
}

/// Read at most `max_bytes` from a regular file. The read checks one extra
/// byte to detect growth beyond the limit.
///
/// On Linux and Apple targets, the open is nonblocking and rejects symlinks
/// in the final path component. Other targets use the standard file open.
/// The caller is responsible for deciding which paths are in scope.
///
/// # Errors
/// Refuses non-regular files, files exceeding the limit, and I/O failures.
pub fn read_bounded_regular_file(path: &Path, max_bytes: u64) -> Result<Vec<u8>, RegularFileReadError> {
    read_regular(path, max_bytes, FinalLink::Refuse)
}

/// What a bounded read does with a symbolic link at the end of the path.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FinalLink {
    /// A path that a tool call gives.
    Refuse,
    /// A path that the user selected: a library or a project can be a link.
    Follow,
}

fn read_regular(path: &Path, max_bytes: u64, link: FinalLink) -> Result<Vec<u8>, RegularFileReadError> {
    let check = |metadata: Metadata| {
        if !metadata.is_file() {
            Err(RegularFileReadError::NotRegular)
        } else if metadata.len() > max_bytes {
            Err(RegularFileReadError::TooLarge)
        } else {
            Ok(())
        }
    };
    check(fs::metadata(path)?)?;
    let file = open_for_bounded_read(path, link)?;
    check(file.metadata()?)?;

    let mut bytes = Vec::new();
    file.take(max_bytes.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(RegularFileReadError::TooLarge);
    }
    Ok(bytes)
}

/// Read a regular file up to `max_bytes`. A symbolic link is followed, as
/// `std::fs::read` does. Each error names `path` and keeps its `ErrorKind`.
pub fn read_bounded_bytes(path: &Path, max_bytes: u64) -> io::Result<Vec<u8>> {
    read_regular(path, max_bytes, FinalLink::Follow).map_err(|err| match err {
        RegularFileReadError::TooLarge => io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} exceeds the {max_bytes} byte limit", path.display()),
        ),
        RegularFileReadError::NotRegular => io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} must name a regular file", path.display()),
        ),
        RegularFileReadError::Io(e) => io::Error::new(e.kind(), format!("{}: {e}", path.display())),
    })
}

/// Read a UTF-8 regular file up to `max_bytes`, refusing oversized or non-regular files by name.
pub fn read_bounded_text(path: &Path, max_bytes: u64) -> io::Result<String> {
    let bytes = read_bounded_bytes(path, max_bytes)?;
    String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {e}", path.display())))
}

/// Refuse to write `len` bytes to `path` when the read limit of that file
/// is `max_bytes`: a file that CamCraft writes must open again (#8341).
/// Call it before the old file is touched.
pub fn check_written_size(path: &Path, len: usize, max_bytes: u64) -> io::Result<()> {
    if u64::try_from(len).unwrap_or(u64::MAX) > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{} not written: {len} bytes exceed the {max_bytes} byte limit, and the file would not open again",
                path.display()
            ),
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn open_for_bounded_read(path: &Path, link: FinalLink) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, open};

    // A FIFO substituted after the metadata check must not wait for a writer.
    let mut flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY;
    if link == FinalLink::Refuse {
        flags |= OFlags::NOFOLLOW;
    }
    Ok(File::from(open(path, flags, Mode::empty())?))
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple")))]
fn open_for_bounded_read(path: &Path, _link: FinalLink) -> io::Result<File> {
    File::open(path)
}

#[cfg(test)]
#[path = "data_dir_tests.rs"]
mod tests;
