//! Lightweight header metadata for user and unbundled `.cps` files in
//! `FolderScan::extra` (#6077): reads `serves`, `capabilities`, `wireEdm`,
//! and `description` without running the JS engine, cached per `scan_reads`.
//!
//! Provenance: our own header reader over the `.cps` manifest grammar in
//! `assets/posts/AGENTS.md`; no vendor material.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use camcraft_app::machine::Kind;
use camcraft_app::posting;

use super::matching::{why_not_spec, MachineFilter, Mismatch, PostSpec};

#[derive(Clone, Debug, Default)]
struct ExtraMeta {
    serves: Option<Vec<Kind>>,
    wire_edm: bool,
    turning: Option<bool>,
    spec: PostSpec,
}

impl ExtraMeta {
    fn kind_ok(&self, k: Kind) -> bool {
        if let Some(kinds) = &self.serves {
            return kinds.contains(&k);
        }
        if self.wire_edm {
            return k == Kind::WireEdm;
        }
        match self.turning {
            Some(true) => matches!(k, Kind::Lathe | Kind::MillTurn),
            Some(false) => matches!(k, Kind::Mill | Kind::MillTurn),
            None => true,
        }
    }
}

fn cache() -> &'static Mutex<HashMap<PathBuf, (u64, ExtraMeta)>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (u64, ExtraMeta)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn meta_for(path: &Path) -> ExtraMeta {
    let reads = posting::scan_reads();
    if let Ok(guard) = cache().lock()
        && let Some((stamp, meta)) = guard.get(path)
        && *stamp == reads
    {
        return meta.clone();
    }
    let text = camcraft_app::session_files::read_post(&path.to_string_lossy()).unwrap_or_default();
    let meta = parse_header(&text);
    if let Ok(mut guard) = cache().lock() {
        guard.insert(path.to_path_buf(), (reads, meta.clone()));
    }
    meta
}

/// Why the `.cps` file at `path` does not match `filter`; `None`: it matches.
pub(super) fn why_not_extra(path: &Path, filter: &MachineFilter) -> Option<Mismatch> {
    let meta = meta_for(path);
    let kind_ok = filter.kind.is_none_or(|k| meta.kind_ok(k));
    why_not_spec(filter, kind_ok, Some(meta.spec))
}

fn parse_header(text: &str) -> ExtraMeta {
    let mut out = ExtraMeta {
        spec: PostSpec { control_family: None, min_axes: None, max_axes: None },
        ..Default::default()
    };
    for line in text.lines().take(80) {
        let t = line.trim();
        if t.starts_with("serves") && let Some(rhs) = rhs_of(t, "serves") {
            let words: Vec<Kind> = rhs
                .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                .filter(|w| !w.is_empty())
                .filter_map(Kind::from_word)
                .collect();
            if !words.is_empty() {
                out.serves = Some(words);
            }
        } else if t.starts_with("wireEdm") && rhs_of(t, "wireEdm").is_some_and(|r| r.starts_with("true")) {
            out.wire_edm = true;
        } else if t.starts_with("capabilities") && let Some(rhs) = rhs_of(t, "capabilities") {
            if let Ok(mask) = rhs.trim_end_matches(';').trim().parse::<u32>() {
                if (mask & 2) != 0 {
                    out.turning = Some(true);
                } else if (mask & 1) != 0 {
                    out.turning = Some(false);
                }
            }
        } else if t.starts_with("description") && let Some(rhs) = rhs_of(t, "description") {
            let low = rhs.to_ascii_lowercase();
            if low.contains("5-axis") && !low.contains("3-axis") && !low.contains("3/4") && !low.contains("3-5") {
                out.spec.min_axes = Some(5);
                out.spec.max_axes = Some(5);
            } else if low.contains("3-axis") && !low.contains("4-axis") && !low.contains("5-axis") && !low.contains("3/4") {
                out.spec.min_axes = Some(3);
                out.spec.max_axes = Some(3);
            }
        }
    }
    out
}

fn rhs_of<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(key)?.trim_start();
    let rhs = rest.strip_prefix('=')?.trim_start();
    let code = rhs.split("//").next().unwrap_or(rhs).trim();
    Some(code.trim_end_matches(';').trim())
}
