//! #2587: each text that the window paints reads at 4.5:1 or more on the
//! ground it is painted on, in the light and the dark theme. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs and src/window.
//!
//! Provenance: relative luminance and contrast ratio as W3C WCAG 2.1
//! defines them (success criterion 1.4.3); our own reports.

use camcraft_simview::check::report::Report;
use camcraft_simview::viewer::{Job, Model};
use camcraft_simview::window::Window;
use egui::{Color32, Pos2, Rect, Shape, Theme};

fn luminance(c: Color32) -> f64 {
    let linear = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

pub fn ratio(a: Color32, b: Color32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `top` (premultiplied, as `Color32` is) over the opaque `under`.
pub fn over(top: Color32, under: Color32) -> Color32 {
    let rest = 1.0 - f32::from(top.a()) / 255.0;
    let mix = |t: u8, u: u8| (f32::from(t) + f32::from(u) * rest).round() as u8;
    Color32::from_rgb(mix(top.r(), under.r()), mix(top.g(), under.g()), mix(top.b(), under.b()))
}

/// A painted text, its colour and its ground.
struct Painted {
    text: String,
    ink: Color32,
    ground: Color32,
}

/// The texts of `shapes` in paint order, each on the last filled rect under it.
fn painted(shape: &Shape, panel: Color32, grounds: &mut Vec<(Rect, Color32)>, out: &mut Vec<Painted>) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| painted(s, panel, grounds, out)),
        Shape::Rect(r) if r.fill != Color32::TRANSPARENT => grounds.push((r.rect, r.fill)),
        Shape::Text(t) => {
            let at = t.pos + t.galley.rect.center().to_vec2();
            let ground = grounds.iter().filter(|(r, _)| r.contains(at)).fold(panel, |under, (_, fill)| over(*fill, under));
            for section in &t.galley.job.sections {
                let text = t.galley.job.text[section.byte_range.start.0..section.byte_range.end.0].to_owned();
                let own = if section.format.color == Color32::PLACEHOLDER { t.fallback_color } else { section.format.color };
                let ink = over(t.override_text_color.unwrap_or(own).gamma_multiply(t.opacity_factor), ground);
                out.push(Painted { text, ink, ground });
            }
        }
        _ => {}
    }
}

/// The texts of the window over `job`, after `select`, in `theme`.
fn texts(theme: Theme, job: Job, select: Option<usize>) -> Vec<Painted> {
    let ctx = egui::Context::default();
    ctx.set_theme(theme);
    let mut window = Window::new("part.nc".to_owned(), job);
    let mut frames = 0;
    loop {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))),
            ..Default::default()
        };
        let mut full = ctx.run_ui(input, |ui| window.draw(ui));
        full.textures_delta.clear();
        // Exit code 3 with no model is a check that still runs.
        if window.model().is_none() && window.exit_code() == 3 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            continue;
        }
        frames += 1;
        if frames == 2 && let Some(finding) = select {
            window.select(finding);
        }
        if frames == 4 {
            let style = ctx.global_style();
            assert_eq!(style.visuals.dark_mode, theme == Theme::Dark);
            let mut out = Vec::new();
            let mut grounds = Vec::new();
            full.shapes.iter().for_each(|s| painted(&s.shape, style.visuals.panel_fill, &mut grounds, &mut out));
            return out;
        }
    }
}

fn checked(report: Report) -> Job {
    let text: String = (1..=60).map(|n| format!("G1 X{n}\n")).collect();
    Job::spawn(move || Ok(Model::new(&text, &report)))
}

/// A report with each kind of finding, and failures past the cap.
fn each_kind() -> Report {
    let mut r = Report::default();
    r.note("program: part.nc");
    r.pass("post", "the units agree");
    r.not_judged("machine limits", "line 2: no machine file is given");
    for line in 3..=50 {
        r.fail("stock", &format!("line {line}: the rapid runs through material"));
    }
    r
}

#[test]
fn each_text_of_the_window_reads_in_both_themes() {
    for theme in [Theme::Light, Theme::Dark] {
        let mut unjudged = Report::default();
        unjudged.not_judged("stock", "line 1: no stock");
        let mut passed = Report::default();
        passed.pass("post", "the units agree");
        let mut all = Vec::new();
        // Nothing selected (the hint), then a finding of each kind.
        for select in [None, Some(0), Some(1), Some(2), Some(3)] {
            all.extend(texts(theme, checked(each_kind()), select));
        }
        all.extend(texts(theme, checked(unjudged), Some(0)));
        all.extend(texts(theme, checked(passed), None));
        all.extend(texts(theme, Job::spawn(|| Err("part.nc: no such file".to_owned())), None));
        // The 3D pane: a playback, a finding with no played move, a refusal.
        let played = |name, extra| {
            let model = super::playback::loaded(name, extra);
            Job::spawn(move || Ok(model))
        };
        all.extend(texts(theme, played("ink-play.nc", "G0 Z10.\nG0 X350.\n"), Some(0)));
        all.extend(texts(theme, played("ink-refused.nc", "G55\nG0 X0. Y0. Z10.\n"), None));
        let thin = super::window_playback::thick("ink-thin.nc", 0.5);
        all.extend(texts(theme, Job::spawn(move || Ok(thin)), None));
        for want in [
            "result: FAILED",
            "result: NOT JUDGED",
            "result: ok",
            "ERROR - the program was not checked",
            "more findings are not listed",
            "Select a finding",
            "note",
            "PASS  post",
            "NOT JUDGED  machine limits",
            "FAIL  stock",
            "Step forward",
            "not machine time",
            "Material only",
            "not thicker than a cell",
            "the playhead did not move",
            "No 3D playback of this program",
        ] {
            assert!(all.iter().any(|p| p.text.contains(want)), "{theme:?}: {want:?} is not painted");
        }
        let selection = theme.default_visuals().selection.bg_fill;
        assert!(all.iter().any(|p| p.ground == selection), "{theme:?}: no text on a selected row is measured");
        for p in &all {
            let read = ratio(p.ink, p.ground);
            assert!(read >= 4.5, "{theme:?}: {:?} reads {read:.2}:1 ({:?} on {:?})", p.text, p.ink, p.ground);
        }
    }
}
