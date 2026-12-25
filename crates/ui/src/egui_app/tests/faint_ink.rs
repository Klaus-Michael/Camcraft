//! #655 (sn3ro's pre-check, finding 3): `text_faint` is under 3:1 on the
//! SolidCraft grounds, so it is the disabled tier only. Live text (the
//! status note and count, the recent paths, the build badge) uses
//! `text_dim`. This pin keeps the class closed: each file that paints
//! `text_faint` is on the list below, with the disabled state it marks.
//! Provenance: our own regression contract for the two-tier rule
//! (decision 659-solidcraft-look).

use std::path::Path;

/// The files that may read `pal.text_faint`, and why (each is a disabled,
/// not-live or hidden state).
const DISABLED_SITES: [(&str, &str); 3] = [
    ("colorvision.rs", "the colour-vision copy of the token table"),
    ("panes/section_drop.rs", "a disabled section row"),
    ("tree_menu.rs", "a menu row that cannot run"),
];

fn visit(dir: &Path, root: &Path, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "tests") {
                continue;
            }
            visit(&path, root, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let rel = path.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            if rel.ends_with("_tests.rs") || rel == "tests.rs" {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if text.contains("text_faint") {
                found.push(rel);
            }
        }
    }
}

#[test]
fn only_disabled_states_paint_the_faint_ink() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/egui_app");
    let mut found = Vec::new();
    visit(&root, &root, &mut found);
    found.sort();
    assert!(!found.is_empty(), "the scan read no file under {}", root.display());
    for file in &found {
        assert!(
            DISABLED_SITES.iter().any(|(f, _)| f == file),
            "{file} paints text_faint: live text uses text_dim (3:1); text_faint is for disabled states only"
        );
    }
}
