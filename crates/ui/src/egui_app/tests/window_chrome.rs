//! #4797: every floating window draws through the one window component
//! (`window_chrome::window`), so all windows share one frame, one shadow and
//! one title look. The tests assert the shared frame and the call sites, not
//! pixels.
//! Gate map: covers ui::egui_app::window_chrome, ui::egui_app::unsaved_prompt, ui::egui_app::settings_window,
//! ui::egui_app::tool_library_dialog.
//! Provenance: our own structural tests; no vendor material.

use std::path::{Path, PathBuf};

use super::super::window_chrome;

/// The shared frame takes fill, hairline, radius and shadow from the theme
/// visuals; no window sets a shadow of its own.
#[test]
fn window_frame_takes_its_shadow_from_the_visuals() {
    let ctx = egui::Context::default();
    let v = ctx.global_style().visuals.clone();
    let f = window_chrome::frame(&ctx);
    assert_eq!(f.shadow, v.window_shadow, "the shared frame uses the window shadow of the visuals");
    assert_ne!(f.shadow, egui::Shadow::NONE, "windows keep the shadow that Settings has");
    assert_eq!(f.fill, v.window_fill);
    assert_eq!(f.stroke, v.window_stroke);
    assert_eq!(f.corner_radius, v.window_corner_radius);
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
        if p.is_dir() {
            if name != "tests" {
                rust_files(&p, out);
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") && !name.ends_with("_tests.rs") {
            out.push(p);
        }
    }
}

/// The 1-based lines where `text` starts an `egui::Window` or `egui::Modal`
/// itself. Whitespace and comments are ignored, so a call split over lines
/// (`Window\n    ::new(`) is still found. A `ViewportWindow` is not one, and
/// neither is the kit's `solidcraft_ui_kit::Window` (#5958): it is the
/// SolidCraft window that replaces the shared component.
fn stray_builders(text: &str) -> Vec<usize> {
    // #7413: a kit window container made outside `window_chrome` too.
    let needles = [["Window", "::new("].concat(), ["Modal", "::new("].concat(), ["Surface::Window", ").window("].concat()];
    let mut flat = String::new();
    let mut lines = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        for c in code.chars().filter(|c| !c.is_whitespace()) {
            flat.push(c);
            lines.push(i + 1);
        }
    }
    let mut hits = Vec::new();
    for needle in &needles {
        for (at, _) in flat.match_indices(needle.as_str()) {
            // The skips are for `Window::new(` only (`ViewportWindow`, the
            // kit's `Window`); a kit container is flagged however spelt.
            let skip = needle.starts_with("Window") && (flat[..at].ends_with("Viewport") || flat[..at].ends_with("ui_kit::"));
            if !skip {
                hits.push(lines[at]);
            }
        }
    }
    hits.sort_unstable();
    hits.dedup();
    hits
}

/// The scanner finds a call split over lines, a `Modal`, and skips comments
/// and `ViewportWindow`.
#[test]
fn the_window_scan_is_whitespace_tolerant() {
    let split = "fn f() {\n    egui::Window\n        ::new(\"x\")\n}\n";
    assert_eq!(stray_builders(split), vec![2]);
    assert_eq!(stray_builders("let m = egui::Modal::new(id);\n"), vec![1]);
    assert_eq!(stray_builders("let m = Modal :: new (id);\n"), vec![1]);
    assert!(stray_builders("// Window::new(\"x\") is banned\n").is_empty());
    assert!(stray_builders("let w = ViewportWindow::new(1);\n").is_empty());
    assert!(stray_builders("let w = solidcraft_ui_kit::Window::new(id, \"i\", \"t\");\n").is_empty());
    assert_eq!(stray_builders("let w = Container::new(ctx, Surface::Window)\n    .window(t);\n"), vec![1]);
    assert_eq!(stray_builders("let w = Container::new(ctx, solidcraft_ui_kit::Surface::Window).window(t);\n"), vec![1]);
}

/// No code outside `window_chrome.rs` starts an `egui::Window` or
/// `egui::Modal` itself: each goes through `window_chrome::window` or
/// `window_chrome::modal`, so none can keep a frame or shadow of its own.
#[test]
fn every_window_is_built_by_the_shared_component() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    assert!(files.len() > 50, "the scan found the UI sources");
    let mut strays = Vec::new();
    for f in files {
        if f.ends_with("window_chrome.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        for line in stray_builders(&text) {
            strays.push(format!("{}:{line}", f.display()));
        }
    }
    assert!(strays.is_empty(), "windows built outside window_chrome: {strays:?}");
}
