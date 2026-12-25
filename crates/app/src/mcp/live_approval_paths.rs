//! What an approval request shows (#7033): each path the call names, made
//! absolute the way the tool itself will open it, and the other arguments.
//! A destination line is never cut; only the leftover arguments are.
//!
//! Provenance: our own text over the tools' own path rules (`v_save`,
//! `per_op_target`, `post_store::file_in`). Clean-room, public sources only.

use serde_json::{Map, Value};
use std::path::{Component, Path, PathBuf};

/// The leftover arguments longer than this are cut in the window's text.
const SHOWN_ARGS: usize = 400;

/// The argument keys that name a file or folder, with their line label.
const PATH_KEYS: [(&str, &str); 6] = [
    ("path", "Path"),
    ("output", "Path"),
    ("file", "Path"),
    ("directory", "Path (folder)"),
    ("library", "Path (library)"),
    ("post", "Path (post)"),
];

/// Keys whose value is shown by size only: a script text, not a destination.
const SIZE_ONLY: [&str; 1] = ["source"];

/// The lines of one request and its first destination, or why the call
/// cannot be shown truthfully (then it is refused, not asked).
pub(super) struct Shown {
    pub lines: Vec<String>,
    pub destination: Option<String>,
    pub resolved: Vec<PathBuf>,
}

/// `raw` as the operating system opens it from a process whose working
/// folder is `base`. An existing folder is resolved by the system
/// (symbolic links, `..`); otherwise `.` and `..` are resolved by name.
pub(super) fn resolve(raw: &str, base: Option<&Path>) -> Result<PathBuf, String> {
    let p = Path::new(raw);
    let joined = if p.is_absolute() {
        p.to_path_buf()
    } else {
        let Some(base) = base else {
            return Err(format!(
                "the relative path {raw} cannot be shown: the window's working folder is unknown. \
                 Send an absolute path."
            ));
        };
        base.join(p)
    };
    if let Ok(real) = std::fs::canonicalize(&joined) {
        return Ok(real);
    }
    if std::fs::symlink_metadata(&joined).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!("the path {raw} is a dangling symbolic link."));
    }
    let real_parent = joined.parent().and_then(|p| std::fs::canonicalize(p).ok());
    if let (Some(dir), Some(name)) = (real_parent, joined.file_name()) {
        return Ok(dir.join(name));
    }
    let mut out = PathBuf::new();
    for c in joined.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    Ok(out)
}

/// The path that a `save_post_script` `file` writes: a plain name in the
/// user posts folder.
fn post_script_path(file: &str) -> Result<PathBuf, String> {
    let dir = crate::post_store::user_dir()
        .ok_or_else(|| format!("no user posts folder (set {} or a home folder)", crate::post_store::ENV_VAR))?;
    crate::post_store::file_in(&dir, file)
}

/// The lines for `tool` with `args`, paths resolved against `base`.
pub(super) fn describe(tool: &str, args: &Value, base: Option<&Path>) -> Result<Shown, String> {
    let empty = Map::new();
    let map = args.as_object().unwrap_or(&empty);
    let mut lines = vec![format!("Operation: {tool}")];
    let mut destination = None;
    let mut resolved_paths = Vec::new();
    for (key, label) in PATH_KEYS {
        let Some(raw) = map.get(key).and_then(Value::as_str) else { continue };
        let resolved = if tool == "save_post_script" && key == "file" {
            post_script_path(raw)?
        } else if key == "post" && !raw.to_ascii_lowercase().ends_with(".cps") {
            // A post by name or built-in: no file is read or written.
            lines.push(format!("Post: {raw}"));
            continue;
        } else {
            resolve(raw, base)?
        };
        let shown = resolved.display().to_string();
        lines.push(format!("{label}: {shown}"));
        if shown != raw {
            lines.push(format!("Sent as: {raw}"));
        }
        if tool == "post" && key == "output" {
            lines.push(post_pattern(raw, &resolved));
        }
        resolved_paths.push(resolved);
        destination.get_or_insert(shown);
    }
    if let Some(builtin) = map.get("builtin").and_then(Value::as_str) {
        lines.push(format!("Built-in machine: {builtin}"));
    }
    lines.push(format!("Arguments: {}", leftover(map)));
    Ok(Shown { lines, destination, resolved: resolved_paths })
}

/// Resolve the path arguments of `tool` against `base` using the exact
/// rules [`describe`] showed to the operator (#8343).
pub(super) fn resolved_targets(tool: &str, args: &Value, base: Option<&Path>) -> Result<Vec<PathBuf>, String> {
    describe(tool, args, base).map(|s| s.resolved)
}

/// The files a post can write besides `output`: one per operation or one
/// per mount, in the same folder (`per_op_target`, `posting_per_op`).
fn post_pattern(raw: &str, resolved: &Path) -> String {
    let folder_given = raw.ends_with('/') || raw.ends_with('\\') || resolved.is_dir();
    let (dir, program) = if folder_given {
        (resolved.to_path_buf(), "program".to_owned())
    } else {
        let dir = resolved.parent().map_or_else(PathBuf::new, Path::to_path_buf);
        let stem = resolved.file_stem().and_then(|s| s.to_str()).unwrap_or("program").to_owned();
        (dir, stem)
    };
    format!(
        "Also writes: with output per operation, or a program over several mounts, one file each \
         in {} named {program}_NN_<operation or setups>.<ext>",
        dir.display()
    )
}

/// The arguments that are not a path line, cut to `SHOWN_ARGS`.
fn leftover(map: &Map<String, Value>) -> String {
    let mut rest = Map::new();
    for (k, v) in map {
        if PATH_KEYS.iter().any(|(p, _)| *p == k.as_str()) && v.is_string() {
            continue;
        }
        if SIZE_ONLY.contains(&k.as_str()) {
            let n = v.as_str().map_or(0, str::len);
            rest.insert(k.clone(), Value::String(format!("{n} bytes")));
        } else {
            rest.insert(k.clone(), v.clone());
        }
    }
    let text = Value::Object(rest).to_string();
    if text.chars().count() > SHOWN_ARGS {
        text.chars().take(SHOWN_ARGS).collect::<String>() + "..."
    } else {
        text
    }
}
