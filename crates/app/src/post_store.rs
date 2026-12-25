//! The user post store (#2070, first in the MCP post tools of #2074):
//! where the user's own `.cps` files live, what each one declares, the
//! folder scan, and the plain file name save that can only land inside
//! that folder. Public, so that every app caller (MCP, the post editor
//! of #2071) shares one store.
//!
//! Provenance: our own resolver, the same order as the user machines
//! folder (`machine::store`, the #287 decision): `CAMCRAFT_POSTS`, else
//! `<platform data dir>/camcraft/posts` from the platforms' published
//! per-user data locations. The save publishes a complete staged file
//! with the atomic writers in `machine::store`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::machine::store::{write_atomic, write_atomic_new};
use crate::post::{dialect, engine, js::{limits::LISTING_STEPS, Script}, options};
use camcraft_post::data_scan::FolderScan;
use camcraft_post::post_library::{PostEntry, PostSource};
use camcraft_post::session_files;

/// The override: an absolute folder of user `.cps` files.
pub const ENV_VAR: &str = "CAMCRAFT_POSTS";

/// The user posts folder from an environment lookup, for the named
/// platform. Pure, so the order is testable without the process
/// environment. `None` = no home to put one in.
#[must_use]
pub fn user_dir_for(os: &str, get: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let abs = |k: &str| get(k).map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(dir) = abs(ENV_VAR) {
        return Some(dir);
    }
    let data = match os {
        "windows" => abs("APPDATA"),
        "macos" => abs("HOME").map(|h| h.join("Library").join("Application Support")),
        _ => abs("XDG_DATA_HOME").or_else(|| abs("HOME").map(|h| h.join(".local").join("share"))),
    }?;
    Some(data.join("camcraft").join("posts"))
}

/// The user posts folder for this process.
#[must_use]
pub fn user_dir() -> Option<PathBuf> {
    user_dir_for(std::env::consts::OS, |k| std::env::var_os(k))
}

/// The machine kinds a listing asks each shipped post about.
const KINDS: [crate::machine::Kind; 8] = {
    use crate::machine::Kind;
    [Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma, Kind::Waterjet, Kind::Laser, Kind::WireEdm, Kind::SinkerEdm]
};

/// One script's manifest. `steps` gets the VM steps that its load used.
fn manifest_with(cps: &str, steps: &mut u64, include_serves: bool) -> Value {
    let mut read = || -> Result<Value, String> {
        let mut s = Script::load_metered(cps, steps).map_err(|e| e.shown())?;
        let mut text = |k: &str| s.string_global(k).map_err(|e| e.shown());
        let description = text("description")?;
        let program_units = text("programUnits")?;
        let extension = engine::extension_from(&mut s).map_err(|e| e.shown())?;
        let opts = options::declared_options_from(&mut s).map_err(|e| e.shown())?;
        let mut row = json!({
            "description": description,
            "program_units": program_units,
            "extension": extension,
            "options": opts,
        });
        if include_serves {
            let serves = match dialect::declared_serves_from(&mut s) {
                Ok(Some(k)) => json!(k.iter().map(|k| k.word()).collect::<Vec<_>>()),
                Ok(None) => Value::Null,
                Err(why) => json!({ "problem": why.shown() }),
            };
            if let Some(o) = row.as_object_mut() {
                o.insert("serves".into(), serves);
            }
        }
        Ok(row)
    };
    read().unwrap_or_else(|why| json!({ "problem": why }))
}

/// What a script's manifest declares: description, program units,
/// file extension and the declared options. A script that does not
/// load gives `problem` and nothing else, never a guess.
pub fn manifest(cps: &str) -> Value {
    manifest_with(cps, &mut 0, false)
}

/// One shipped post: its registry name, what it declares, and the
/// machine kinds the registry lets it serve.
pub fn builtin_row(name: &str) -> Value {
    let mut row = match crate::posting::builtin_post_text(name) {
        Ok(cps) => manifest(cps),
        Err(why) => json!({ "problem": why }),
    };
    let serves: Vec<&str> = KINDS.iter().filter(|k| crate::posting::post_serves(name, **k)).map(|k| k.word()).collect();
    if let Some(o) = row.as_object_mut() {
        o.insert("name".into(), json!(name));
        o.insert("serves".into(), json!(serves));
    }
    row
}

/// What one listing has read (#8341). A script that is slow or not valid
/// changes only its own row. At a total limit each later script keeps its
/// row, which says that the script was not read.
#[derive(Default)]
struct Listing {
    files: usize,
    bytes: u64,
    steps: u64,
}

impl Listing {
    /// Why the listing reads no more, or `None` while it can.
    fn full(&self) -> Option<String> {
        let limit = if self.files >= crate::data_dir::MAX_SCAN_FILES {
            format!("{} files", crate::data_dir::MAX_SCAN_FILES)
        } else if self.bytes >= crate::data_dir::MAX_SCAN_BYTES {
            format!("{} bytes", crate::data_dir::MAX_SCAN_BYTES)
        } else if self.steps >= LISTING_STEPS {
            format!("{LISTING_STEPS} script steps")
        } else {
            return None;
        };
        Some(format!("not read: the listing stopped at its limit of {limit}. The script itself was not judged; select it by its path to read it"))
    }

    fn manifest(&mut self, cps: &str) -> Value {
        self.files = self.files.saturating_add(1);
        self.bytes = self.bytes.saturating_add(cps.len() as u64);
        manifest_with(cps, &mut self.steps, true)
    }

    fn row(&mut self, path: &Path) -> Value {
        let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let mut row = match self.full() {
            Some(why) => json!({ "problem": format!("{file}: {why}") }),
            None => match crate::data_dir::read_bounded_text(path, crate::data_dir::MAX_BYTES) {
                Ok(cps) => self.manifest(&cps),
                Err(e) => json!({ "problem": format!("{file}: {e}") }),
            },
        };
        if let Some(o) = row.as_object_mut() {
            o.insert("file".into(), json!(file));
            o.insert("path".into(), json!(path.display().to_string()));
        }
        row
    }
}

/// One user script: its file, its path (what `select_post` takes), what
/// it declares, and the kinds its manifest states (`null` = none stated:
/// posting then judges it by its dialect).
pub fn user_row(path: &Path) -> Value {
    Listing::default().row(path)
}

/// [`user_row`] for each file of a folder, within the total limits of one listing.
#[must_use]
pub fn user_rows(paths: &[PathBuf]) -> Vec<Value> {
    let mut listing = Listing::default();
    paths.iter().map(|p| listing.row(p)).collect()
}

/// The `.cps` files of `dir`, by file name. A folder that does not
/// exist yet holds no file (the first save makes it).
pub fn user_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("user posts folder {}: {e}", dir.display())),
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("cps")))
        .collect();
    out.sort();
    Ok(out)
}

/// A plain file name made into a `.cps` path in `dir`. Refused when it
/// is empty, names a folder (`/`, `\`, `:`), starts with a dot (hidden
/// files, `..`), names a Windows device, or has a control character - so a
/// save lands only in the user posts folder.
pub fn file_in(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("\"file\" is empty - give a plain file name such as my-post.cps".into());
    }
    if n.contains(['/', '\\', ':']) || n.starts_with('.') || n.chars().any(char::is_control) {
        return Err(format!("\"file\" '{n}' must be a plain file name in the user posts folder, not a path"));
    }
    let lower = n.to_ascii_lowercase();
    let device = lower
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    let reserved = matches!(device, "con" | "prn" | "aux" | "nul")
        || ["com", "lpt"].iter().any(|prefix| {
            let suffix = device.strip_prefix(prefix).unwrap_or_default();
            matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
        });
    if reserved {
        return Err(format!("\"file\" '{n}' is a reserved Windows device name"));
    }
    let file = if lower.ends_with(".cps") { n.to_owned() } else { format!("{n}.cps") };
    Ok(dir.join(file))
}

/// Save `source` as `file` in `dir`: the script must load and run on an
/// empty stream first (`SelectPost`'s front door), an existing file is
/// replaced only with `overwrite`, and the write is atomic. Returns the
/// path and whether a file was replaced.
pub fn save(dir: &Path, file: &str, source: &str, overwrite: bool) -> Result<(PathBuf, bool), String> {
    let path = file_in(dir, file)?;
    crate::data_dir::check_written_size(&path, source.len(), crate::data_dir::MAX_BYTES).map_err(|e| e.to_string())?;
    engine::run(source, &Value::Null, "").map_err(|e| format!("post script does not run, not saved: {}", e.shown()))?;
    if overwrite {
        let existed = path.exists();
        write_atomic(&path, source).map_err(|e| e.to_string())?;
        return Ok((path, existed));
    }
    write_atomic_new(&path, source).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => {
            format!("{} already exists - pass \"overwrite\": true to replace it", path.display())
        }
        _ => format!("{}: {e}", path.display()),
    })?;
    Ok((path, false))
}

// #6571: the post library's list, built from the same rows as `list_posts`.
thread_local! {
    /// How many times this thread read the library (the frame-cost tests read it).
    static READS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many times this thread built the list: each build reads every script.
#[must_use]
pub fn library_reads() -> u64 {
    READS.with(std::cell::Cell::get)
}

/// The library for `scan` (the post folder as last read) and the posts of
/// this session: the shipped posts in table order, then the folder's other
/// files, then the session's.
#[must_use]
pub fn library(scan: &FolderScan) -> Vec<PostEntry> {
    READS.with(|r| r.set(r.get().saturating_add(1)));
    let mut out: Vec<PostEntry> = crate::posting::BUILTINS
        .iter()
        .filter(|(n, _)| scan.present.contains(n))
        .map(|(n, _)| PostEntry::from_row(&builtin_row(n), (*n).to_owned(), (*n).to_owned(), PostSource::Builtin))
        .collect();
    let mut listing = Listing::default();
    for (label, path) in &scan.extra {
        let id = path.display().to_string();
        out.push(PostEntry::from_row(&listing.row(path), id, label.clone(), PostSource::File(path.clone())));
    }
    for name in session_files::post_names() {
        // A session post that a folder file of that name already stands for is one entry.
        if out.iter().any(|e| matches!(&e.source, PostSource::File(p) if p.as_path() == std::path::Path::new(&name))) {
            continue;
        }
        let row = session_files::post_text(&name).map_or_else(
            || serde_json::json!({ "problem": format!("{name}: this session no longer holds the script") }),
            |cps| manifest_with(&cps, &mut 0, true),
        );
        out.push(PostEntry::from_row(&row, name.clone(), format!("{name} (this session)"), PostSource::Session));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An environment of `(name, value)` pairs for `user_dir_for`.
    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let owned: Vec<(String, OsString)> = pairs.iter().map(|(k, v)| ((*k).to_owned(), OsString::from(v))).collect();
        move |k: &str| owned.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
    }

    #[test]
    fn the_folder_follows_the_override_then_the_platform_data_dir() {
        // Native absolute paths: on Windows a path needs its drive to be absolute.
        let abs = if cfg!(windows) { "C:\\p\\posts" } else { "/p/posts" };
        let home = if cfg!(windows) { "C:\\h" } else { "/h" };
        let over = user_dir_for("linux", env(&[(ENV_VAR, abs), ("HOME", home)]));
        assert_eq!(over, Some(PathBuf::from(abs)), "the override wins");
        let linux = PathBuf::from(home).join(".local").join("share").join("camcraft").join("posts");
        let rel = user_dir_for("linux", env(&[(ENV_VAR, "rel"), ("HOME", home)]));
        assert_eq!(rel, Some(linux.clone()), "a relative override is ignored");
        assert_eq!(user_dir_for("linux", env(&[("HOME", home)])), Some(linux));
        let xdg = if cfg!(windows) { "C:\\xdg" } else { "/xdg" };
        assert_eq!(
            user_dir_for("linux", env(&[("HOME", home), ("XDG_DATA_HOME", xdg)])),
            Some(PathBuf::from(xdg).join("camcraft").join("posts"))
        );
        let mac = user_dir_for("macos", env(&[("HOME", home)]));
        assert_eq!(mac, Some(PathBuf::from(home).join("Library").join("Application Support").join("camcraft").join("posts")));
        let appdata = if cfg!(windows) { "C:\\Users\\u\\AppData\\Roaming" } else { "/appdata" };
        assert_eq!(
            user_dir_for("windows", env(&[("APPDATA", appdata)])),
            Some(PathBuf::from(appdata).join("camcraft").join("posts"))
        );
        assert_eq!(user_dir_for("windows", env(&[("HOME", home)])), None, "Windows reads APPDATA, not HOME");
        assert_eq!(user_dir_for("macos", env(&[])), None, "no home, no folder");
    }

    #[test]
    fn a_file_name_must_be_plain() {
        let d = Path::new(if cfg!(windows) { "C:\\u" } else { "/u" });
        assert_eq!(file_in(d, "mine"), Ok(d.join("mine.cps")));
        assert_eq!(file_in(d, "Mine.CPS"), Ok(d.join("Mine.CPS")));
        for bad in ["", "  ", "../x.cps", "a/b.cps", "a\\b.cps", "C:x.cps", ".hidden.cps", "a\nb.cps"] {
            assert!(file_in(d, bad).is_err(), "{bad:?} must be refused");
        }
    }

    #[test]
    fn a_file_name_must_refuse_windows_device_names() {
        let d = Path::new(if cfg!(windows) { "C:\\u" } else { "/u" });
        let reserved = [
            "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
            "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "COM¹", "COM²", "COM³", "LPT¹", "LPT²", "LPT³",
        ];
        let assert_refused = |name: &str| {
            let error = file_in(d, name).expect_err("Windows device names must be refused");
            assert_eq!(error, format!("\"file\" '{name}' is a reserved Windows device name"));
        };

        for base in reserved {
            assert_refused(base);
            let lower = base.to_ascii_lowercase();
            let with_extension = format!("{lower}.cps");
            assert_refused(&with_extension);
        }

        for name in ["cOn.CPS", "lPt9.txt", "COM¹.cPs", "LPT² .txt", "CON.tar.cps"] {
            assert_refused(name);
        }

        for name in ["CONSOLE", "COM0", "COM10", "LPT0", "LPT10", "NULX", "XCOM1"] {
            assert!(
                file_in(d, name).is_ok(),
                "{name:?} is an ordinary lookalike"
            );
        }
    }

    #[test]
    fn the_shipped_posts_are_entries_that_state_what_the_tool_states() {
        use crate::machine::Kind;
        let scan = crate::posting::post_scan();
        let list = library(&scan);
        let shipped: Vec<_> = list.iter().filter(|e| e.source == PostSource::Builtin).collect();
        assert!(!shipped.is_empty() && shipped.len() == scan.present.len());
        for e in shipped {
            let row = builtin_row(&e.id);
            assert_eq!(e.problem.is_some(), row.get("problem").is_some(), "{}", e.name);
            assert_eq!(e.serves.as_ref().map(Vec::len), row["serves"].as_array().map(Vec::len), "{}", e.name);
            assert_eq!(e.serves_kind(Kind::Mill, crate::posting::post_serves), Some(crate::posting::post_serves(&e.id, Kind::Mill)));
        }
    }
}
