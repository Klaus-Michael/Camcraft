//! Test roots (#7004): one test binary holds many files of `crates/<d>/tests/`, each as a module
//! `f0_<stem>` of a root in `tests/roots/`. A plan still names a file by its stem (`--test <stem>`), so
//! the lane lists, the step names and `--only` do not change; `rewrite` turns that one cargo call into
//! the root target, filtered to the module of the file. One step still runs one file in one process.
//! Provenance: the Cargo Book ("Cargo targets"); libtest's CLI (name filters, `--exact`, `--skip`).

use std::collections::HashMap;
use std::path::Path;

/// The head of the module name of a file in its root. No other module name of a test starts with it,
/// thus the libtest filter `f0_<stem>::` (a substring match) takes the tests of that file only.
pub const PREFIX: &str = "f0_";

/// The files that the root text declares, as stems. A module counts when the line before its `mod` line
/// is the `#[path]` of the file of the same stem.
pub fn members(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut lines = text.lines().map(str::trim).peekable();
    while let Some(l) = lines.next() {
        let Some(stem) = l.strip_prefix("#[path = \"../").and_then(|r| r.strip_suffix(".rs\"]")) else { continue };
        if lines.peek() == Some(&format!("mod {PREFIX}{stem};").as_str()) {
            out.push(stem.to_string());
        }
    }
    out
}

/// The files that a change of a root adds or takes out, when the change is only that: `None` when a line
/// that is not a member pair changed, and then the whole crate reads the root as a shared test input.
pub fn member_change(before: &str, after: &str) -> Option<Vec<String>> {
    let other = |text: &str| {
        let held = members(text);
        let pair = |l: &str| held.iter().any(|s| l == format!("#[path = \"../{s}.rs\"]") || l == format!("mod {PREFIX}{s};"));
        text.lines().map(str::trim).filter(|l| !l.is_empty() && !pair(l)).map(str::to_string).collect::<Vec<_>>()
    };
    if other(before) != other(after) {
        return None;
    }
    let (old, new) = (members(before), members(after));
    Some(new.iter().filter(|s| !old.contains(s)).chain(old.iter().filter(|s| !new.contains(s))).cloned().collect())
}

/// Stem to root target name, from `crates/<d>/tests/roots/*.rs`. Empty for a crate without that
/// directory. `Err` when the directory or a root cannot be read, or two roots hold one file.
pub fn map(root: &Path, d: &str) -> Result<HashMap<String, String>, String> {
    let dir = root.join("crates").join(d).join("tests").join("roots");
    let mut out = HashMap::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    let fail = |e: std::io::Error| format!("test roots of {d}: {e}");
    for entry in std::fs::read_dir(&dir).map_err(fail)? {
        let path = entry.map_err(fail)?.path();
        if path.extension().is_none_or(|x| x != "rs") {
            continue;
        }
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        for stem in members(&std::fs::read_to_string(&path).map_err(fail)?) {
            if out.insert(stem.clone(), name.clone()).is_some() {
                return Err(format!("test roots of {d}: `{stem}` is in two roots"));
            }
        }
    }
    Ok(out)
}

/// The cargo args of a step, with each `--test <stem>` of a rooted file as `--test <root>` and, when the
/// step runs tests, the libtest filters taken into the module of that file. Args of other targets come
/// back as they are. `Err` for a bare name without `--exact`: a substring would match another file of
/// the same root. A filter that contains `::` is a module path. It is prefixed into this file.
pub fn rewrite(root: &Path, args: &[String]) -> Result<Vec<String>, String> {
    let split = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let cargo = &args[..split];
    let dirs: Vec<&str> = cargo.windows(2).filter(|w| w[0] == "-p").filter_map(|w| w[1].strip_prefix("camcraft-")).collect();
    let ([d], Some("test")) = (dirs.as_slice(), cargo.first().map(String::as_str)) else { return Ok(args.to_vec()) };
    let map = map(root, d)?;
    let (mut out, mut roots, mut rooted, mut targets) = (Vec::new(), Vec::new(), Vec::new(), 0usize);
    let mut it = cargo.iter();
    while let Some(a) = it.next() {
        if a != "--test" {
            out.push(a.clone());
            continue;
        }
        let stem = it.next().ok_or("`--test` without a name")?;
        targets += 1;
        let target = match map.get(stem) {
            Some(r) => {
                rooted.push(stem.clone());
                if roots.contains(r) {
                    continue;
                }
                roots.push(r.clone());
                r.clone()
            }
            None => stem.clone(),
        };
        out.extend([a.clone(), target]);
    }
    let libtest = args.get(split + 1..).unwrap_or(&[]);
    if rooted.is_empty() || cargo.iter().any(|a| a == "--no-run") {
        if split < args.len() {
            out.push("--".into());
            out.extend(libtest.iter().cloned());
        }
        return Ok(out);
    }
    let ([stem], 1) = (rooted.as_slice(), targets) else {
        return Err(format!("a step runs one rooted test file alone, not with other targets: {}", args.join(" ")));
    };
    out.push("--".into());
    out.extend(filtered(&format!("{PREFIX}{stem}::"), libtest)?);
    Ok(out)
}

/// The libtest args of one rooted file, `module` being `f0_<stem>::`.
fn filtered(module: &str, libtest: &[String]) -> Result<Vec<String>, String> {
    let exact = libtest.iter().any(|a| a == "--exact");
    let inside = |name: &str| if name.starts_with(module) { name.to_string() } else { format!("{module}{name}") };
    let (mut out, mut names) = (Vec::new(), 0usize);
    let mut it = libtest.iter();
    while let Some(a) = it.next() {
        if matches!(a.as_str(), "--skip" | "--format" | "--color" | "-Z") {
            let value = it.next().ok_or_else(|| format!("`{a}` without a value"))?;
            out.push(a.clone());
            out.push(if a == "--skip" && exact { inside(value) } else { value.clone() });
        } else if a.starts_with('-') {
            out.push(a.clone());
        } else if exact || a.contains("::") {
            // `--exact` names one test. A `::` filter is a module path (the quick submodule step).
            // Prefix it into this file. Do not require `--exact`: that would match one test, not the module.
            names += 1;
            out.push(inside(a));
        } else {
            return Err(format!("the filter `{a}` of a rooted test file needs `--exact` (module `{module}`)"));
        }
    }
    if names == 0 {
        if exact {
            return Err(format!("`--exact` without a test name in the rooted test module `{module}`: give the file its own [[test]] target"));
        }
        out.push(module.to_string());
    }
    Ok(out)
}
