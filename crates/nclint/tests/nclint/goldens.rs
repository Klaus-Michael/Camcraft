//! Example consumer (CamCraftLabs#10, the fold-in form of CamCraftLabs#7): lints CamCraft's own
//! posted goldens through the public API only, with the Fanuc 0i-F mill rule set.
//!
//! The goldens are at `crates/app/tests/golden/nc`, which is `../app/tests/golden/nc` from this
//! crate. Folded in from CamCraftLabs crates/camcraft-nclint (#6873): in CamCraft the directory
//! always exists, so its absence is a failure (the Labs form skipped the tests outside CamCraft).

use std::path::PathBuf;

use camcraft_nclint::{RuleSet, Severity, lint};

fn golden_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/tests/golden/nc");
    assert!(
        dir.is_dir(),
        "the CamCraft goldens {} are missing",
        dir.display()
    );
    Some(dir)
}

/// The top-level goldens: posted by CamCraft's default Fanuc mill post.
fn fanuc_goldens(dir: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        // `synth_<post>.nc` goldens belong to other posts, except the Fanuc one.
        let fanuc = name
            .as_deref()
            .is_some_and(|n| n == "synth_fanuc.nc" || !n.starts_with("synth_"));
        if fanuc && path.extension().is_some_and(|x| x == "nc") && path.is_file() {
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            out.push((
                path.file_name().unwrap().to_string_lossy().into_owned(),
                text,
            ));
        }
    }
    out.sort();
    out
}

#[test]
fn fanuc_goldens_have_no_error_findings() {
    let Some(dir) = golden_dir() else { return };
    let rules = RuleSet::builtin("fanuc-0if-mc").unwrap_or_else(|e| panic!("{e}"));
    let goldens = fanuc_goldens(&dir);
    assert!(goldens.len() >= 5, "only {} goldens", goldens.len());
    for (name, text) in &goldens {
        let errors: Vec<String> = lint(text, &rules)
            .into_iter()
            .filter(|f| f.severity == Severity::Error)
            .map(|f| format!("{name}:{} {} ({} p.{})", f.line, f.rule, f.doc, f.page))
            .collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }
}

/// Seeds one fault into a posted program: the first `G01` line whose X word is a non-zero
/// whole number written with its decimal point (`X40.`) loses that point (`X40`, read as
/// 0.040 mm by the control; `X0` means the same as `X0.`, so zero is skipped). Returns the
/// broken program and the broken line. The anchor is searched, not fixed, because the
/// goldens belong to the app crate and change with its posts.
pub(crate) fn seed_missing_decimal_point(text: &str) -> Option<(String, String)> {
    let mut out = Vec::new();
    let mut seeded = None;
    for line in text.lines() {
        if seeded.is_none() && line.starts_with("G01 ") {
            let words: Vec<&str> = line.split(' ').collect();
            let whole_x = |w: &str| {
                w.strip_prefix('X')
                    .and_then(|v| v.strip_suffix('.'))
                    .map(|v| v.trim_start_matches('-'))
                    .is_some_and(|d| {
                        d.bytes().all(|b| b.is_ascii_digit()) && d.bytes().any(|b| b != b'0')
                    })
            };
            if let Some(i) = words.iter().position(|w| whole_x(w)) {
                let mut broken: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
                broken[i].pop();
                let broken = broken.join(" ");
                out.push(broken.clone());
                seeded = Some(broken);
                continue;
            }
        }
        out.push(line.to_string());
    }
    let mut program = out.join("\n");
    if text.ends_with('\n') {
        program.push('\n');
    }
    seeded.map(|line| (program, line))
}

#[test]
fn a_seeded_fault_in_a_golden_is_found_with_its_cited_fact() {
    let Some(dir) = golden_dir() else { return };
    let rules = RuleSet::builtin("fanuc-0if-mc").unwrap_or_else(|e| panic!("{e}"));
    let text = std::fs::read_to_string(dir.join("contour_disc_hole.nc"))
        .unwrap_or_else(|e| panic!("contour_disc_hole.nc: {e}"));
    let (broken, line) = seed_missing_decimal_point(&text)
        .unwrap_or_else(|| panic!("contour_disc_hole.nc has no `G01 X<n>.` line to seed"));
    let hit = lint(&broken, &rules)
        .into_iter()
        .find(|f| f.rule == "FANUC-0IF-MC-01")
        .unwrap_or_else(|| panic!("FANUC-0IF-MC-01 did not fire"));
    assert_eq!(hit.severity, Severity::Error);
    assert!(hit.line > 1 && broken.lines().nth(hit.line - 1) == Some(line.as_str()));
    assert!(!hit.doc.is_empty() && hit.page > 0 && !hit.fact.is_empty());
}

#[test]
fn the_seed_breaks_exactly_one_whole_x_word() {
    let text =
        "%\nG00 X1. Y2.\nG01 X-3.5 Y1.\nG01 X0. Y-3.\nG01 X40. Y23. Z-2. F500.\nG01 X41. Y0.\n%\n";
    let (broken, line) = seed_missing_decimal_point(text).unwrap_or_else(|| panic!("no seed"));
    assert_eq!(line, "G01 X40 Y23. Z-2. F500.");
    assert_eq!(
        broken,
        "%\nG00 X1. Y2.\nG01 X-3.5 Y1.\nG01 X0. Y-3.\nG01 X40 Y23. Z-2. F500.\nG01 X41. Y0.\n%\n"
    );
    assert!(seed_missing_decimal_point("G01 X1.5\nG00 X2.\n").is_none());
}
