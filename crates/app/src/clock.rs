//! The monotonic-clock seam (#31, M13.3): code that times itself reads
//! `camcraft_app::clock::Instant`, never `std::time::Instant` directly.
//! Native builds get std's own type (the alias costs nothing). On
//! wasm32-unknown-unknown std's `Instant::now()` panics - there is no
//! clock syscall - so there the alias is `web_time::Instant`, which reads
//! the browser's `performance.now()` behind the same API.
//! Provenance: our own seam; the web-time crate's documented drop-in API.

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;
#[cfg(target_arch = "wasm32")]
pub use web_time::Instant;

/// The time since this process first read it, on the seam's clock: the
/// host clock that camcraft-sim's playback worker times itself with
/// (#2268, `camcraft_sim::play::Clock`).
#[must_use]
pub fn monotonic() -> std::time::Duration {
    static ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed()
}

#[cfg(test)]
mod tests {
    use super::Instant;
    use std::time::Duration;

    #[test]
    fn clock_seam_is_monotonic_and_does_duration_math() {
        let a = Instant::now();
        let b = Instant::now();
        assert!(b >= a);
        let later = a + Duration::from_millis(5);
        assert_eq!(later.duration_since(a), Duration::from_millis(5));
        assert!(crate::logging::elapsed_ms(a) < 60_000);
    }

    /// Sources that read std's `Instant` and never run in a browser: each is
    /// compiled for native targets only, or stops before its clock.
    /// (`commands/import_dwg.rs` is not here: its module is not cfg'd, so it
    /// reads the seam.)
    const NATIVE_ONLY: [&str; 5] = [
        "app/src/clock.rs",                        // the seam
        "app/src/geometry/import/cadmpeg/run.rs",  // cfg(not wasm32) at `mod cadmpeg`
        "app/src/mcp/external_child.rs",           // cfg(not wasm32) at its `mod`
        "app/src/mcp/external_client.rs",          // cfg(not wasm32) at its `mod`
        "ui/src/egui_app/shell_window",            // cfg(not wasm32) at `mod shell_window`
    ];

    /// True for a test source: a `tests` or `*_tests` folder, `tests.rs`,
    /// `*_tests.rs` or `testkit.rs`. A name that only contains "test" (`latest.rs`) is not.
    fn is_test_path(name: &str) -> bool {
        let mut parts: Vec<&str> = name.split('/').collect();
        let stem = parts.pop().unwrap_or_default().trim_end_matches(".rs");
        parts.iter().any(|d| *d == "tests" || d.ends_with("_tests")) || stem == "tests" || stem == "testkit" || stem.ends_with("_tests")
    }

    /// Source text without `//` comments, with spaces kept only between words.
    fn tidy(source: &str) -> String {
        let mut code = source.lines().map(|l| l.split("//").next().unwrap_or_default()).collect::<Vec<_>>().join(" ");
        code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        for (from, to) in [(" ::", "::"), (":: ", "::"), ("{ ", "{"), (" }", "}"), (" ,", ","), (", ", ","), (" {", "{"), (" ;", ";")] {
            while code.contains(from) {
                code = code.replace(from, to);
            }
        }
        code
    }

    /// Each path of a `use` tree: `std::{time::{A, B}}` gives `std::time::A` and `std::time::B`.
    fn expand(prefix: &str, tree: &str, out: &mut Vec<String>) {
        let Some(open) = tree.find('{') else {
            out.push(format!("{prefix}{tree}"));
            return;
        };
        let head = format!("{prefix}{}", &tree[..open]);
        let (mut depth, mut start) = (0, open + 1);
        for (i, c) in tree.char_indices().skip(open) {
            match c {
                '{' => depth += 1,
                '}' | ',' if depth == 1 => {
                    expand(&head, &tree[start..i], out);
                    start = i + 1;
                    if c == '}' {
                        break;
                    }
                    continue;
                }
                _ => {}
            }
            if c == '}' {
                depth -= 1;
            }
        }
    }

    /// True when `source` names std's `Instant` outside a comment: by its full
    /// path, in any `use` tree, through a `std::time::*` glob, or through a
    /// `use std::time;` module name (also renamed) followed by `name::Instant`.
    fn names_std_instant(source: &str) -> bool {
        let code = tidy(source);
        if code.replace(' ', "").contains("std::time::Instant") {
            return true;
        }
        let mut modules = Vec::new();
        for (at, _) in code.match_indices("use ").filter(|(i, _)| !code[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_')) {
            let stmt = code[at + 4..].split(';').next().unwrap_or_default();
            let mut paths = Vec::new();
            expand("", stmt, &mut paths);
            for p in paths {
                let (path, alias) = p.split_once(" as ").map_or((p.as_str(), None), |(a, b)| (a, Some(b)));
                match path {
                    "std::time::Instant" | "std::time::*" => return true,
                    "std::time" | "std::time::self" => modules.push(alias.unwrap_or("time").to_string()),
                    _ => {}
                }
            }
        }
        modules.iter().any(|m| {
            code.match_indices(&format!("{m}::Instant")).any(|(i, _)| !code[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':'))
        })
    }

    #[test]
    fn the_scan_names_each_import_form_of_std_instant() {
        for hit in [
            "use std::time::{Duration, Instant};",
            "use std::{time::{Duration, Instant}};",
            "use std::{\n    time::{Duration,\n Instant},\n};",
            "use std::{collections::HashMap, time::Instant as Clock};",
            "use std::time;\nlet t = time::Instant::now();",
            "use std::time as t;\nlet n = t::Instant::now();",
            "use std::{time::{self, Duration}};\nfn f(_: time::Instant) {}",
            "use std::time::*;",
            "use std::{time::*};",
            "let t = std::time::Instant::now();",
        ] {
            assert!(names_std_instant(hit), "missed: {hit}");
        }
        for miss in [
            "// std::time::Instant\nuse std::time::Duration;",
            "use std::time::Duration;",
            "use std::time;\nlet d = time::Duration::ZERO;",
            "use web_time::Instant;",
            "use std::{collections::HashMap, time::Duration};",
        ] {
            assert!(!names_std_instant(miss), "false hit: {miss}");
        }
    }

    #[test]
    fn only_real_test_paths_are_exempt() {
        for test in ["app/src/selection_tests.rs", "app/src/testkit.rs", "ui/src/egui_app/tests/fold_pill.rs", "app/src/x/tests.rs", "ui/src/model_link_tests/duplicates.rs"] {
            assert!(is_test_path(test), "{test}");
        }
        for prod in ["app/src/latest.rs", "app/src/contest.rs", "ui/src/attestation.rs", "app/src/testing_ground/run.rs"] {
            assert!(!is_test_path(prod), "{prod}");
        }
    }

    fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("source folder").map(|e| e.expect("entry").path()) {
            if entry.is_dir() {
                sources(&entry, out);
            } else if entry.extension().is_some_and(|x| x == "rs") {
                out.push(entry);
            }
        }
    }

    /// #8386: the live approval window read std's clock in each frame, and
    /// the browser app stopped on its first frame.
    #[test]
    fn code_that_the_browser_runs_reads_the_clock_seam() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates folder");
        let mut files = Vec::new();
        for src in ["app/src", "ui/src"] {
            sources(&crates.join(src), &mut files);
        }
        assert!(files.len() > 500, "the scan found only {} files", files.len());
        let bad: Vec<String> = files
            .iter()
            .map(|f| (f, f.strip_prefix(crates).expect("under crates").to_string_lossy().replace('\\', "/")))
            .filter(|(_, name)| !is_test_path(name) && !NATIVE_ONLY.iter().any(|n| name.starts_with(n)))
            .filter(|(f, _)| names_std_instant(&std::fs::read_to_string(f).expect("source")))
            .map(|(_, name)| name)
            .collect();
        assert!(bad.is_empty(), "std's Instant panics in the browser; use camcraft_app::clock::Instant in: {bad:?}");
        assert!(names_std_instant("use std::time::{Duration, Instant};") && names_std_instant("let t = std::time::Instant::now();"));
        assert!(!names_std_instant("// std::time::Instant\nuse std::time::Duration;"));
    }
}
