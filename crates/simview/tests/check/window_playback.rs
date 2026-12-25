//! #2587: the 3D pane of the window in a plain egui context. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs and src/window.
//!
//! Provenance: our own tests over our own fixtures.

use std::time::Duration;

use camcraft_simview::playback::Playback;
use camcraft_simview::viewer::{load, Job, Model};
use camcraft_simview::window::Window;
use egui::{Event, Id, Key, PointerButton, Pos2, RawInput, Rect, Shape};

use super::playback::loaded;
use super::viewer::args;
use super::window_contrast::{over, ratio};
use super::{program, tmp, TOOLS};

/// Draw one frame and give the texts it painted, each with its place.
pub(super) fn frame(ctx: &egui::Context, window: &mut Window, events: Vec<Event>) -> Vec<(String, Rect)> {
    fn texts(shape: &Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(t) => out.push((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()))),
            Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))),
        events,
        ..Default::default()
    };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let mut out = Vec::new();
    full.shapes.iter().for_each(|s| texts(&s.shape, &mut out));
    out
}

pub(super) fn words(ctx: &egui::Context, window: &mut Window) -> String {
    frame(ctx, window, Vec::new()).into_iter().map(|(t, _)| t + "\n").collect()
}

fn press(ctx: &egui::Context, window: &mut Window, pos: Pos2) {
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(ctx, window, vec![Event::PointerMoved(pos)]);
    frame(ctx, window, vec![button(true)]);
    frame(ctx, window, vec![button(false)]);
    frame(ctx, window, vec![Event::PointerGone]);
}

fn place(ctx: &egui::Context, window: &mut Window, label: &str) -> Rect {
    let painted = frame(ctx, window, Vec::new());
    painted.iter().find(|(t, _)| t == label).unwrap_or_else(|| panic!("{label:?} is not painted: {painted:?}")).1
}

pub(super) fn button(ctx: &egui::Context, window: &mut Window, label: &str) {
    let pos = place(ctx, window, label).center();
    press(ctx, window, pos);
}

pub(super) fn open(model: Model) -> (egui::Context, Window) {
    let mut window = Window::new("part.nc".to_owned(), Job::spawn(move || Ok(model)));
    let ctx = egui::Context::default();
    for _ in 0..2000 {
        frame(&ctx, &mut window, Vec::new());
        if window.model().is_some() {
            frame(&ctx, &mut window, Vec::new());
            return (ctx, window);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the check did not end");
}

pub(super) fn playback(window: &Window) -> &Playback {
    window.model().and_then(Model::playback).and_then(Result::ok).expect("a playback")
}

/// Frames until the settled picture of move `at` is shown.
pub(super) fn drawn(ctx: &egui::Context, window: &mut Window, at: usize) -> (u32, Vec<u8>) {
    let mut last = None;
    for _ in 0..6000 {
        frame(ctx, window, Vec::new());
        // Over 400 points wide: the full picture, not the one of a moving eye.
        if let Some(p) = window.picture().filter(|p| p.at == at && p.w > 400) {
            if last.as_ref() == Some(&p.shade) {
                return (p.w, p.shade.clone());
            }
            last = Some(p.shade.clone());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("no picture of move {at}: {:?}", window.picture().map(|p| (p.at, p.w)));
}

#[test]
fn the_controls_play_step_scrub_and_change_the_speed() {
    let (ctx, mut window) = open(loaded("pane-controls.nc", ""));
    let painted = words(&ctx, &mut window);
    for want in ["Play", "Step back", "Step forward", "Fit view", "x1", "x64", "Move 1 of 5, line 8", "not machine time", "Material only, not a check"] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
    button(&ctx, &mut window, "Step forward");
    assert_eq!(playback(&window).transport.position(), 1.0);
    assert!(words(&ctx, &mut window).contains("Move 2 of 5, line 9"));
    button(&ctx, &mut window, "Step back");
    assert_eq!(playback(&window).transport.position(), 0.0);
    button(&ctx, &mut window, "x16");
    assert_eq!(playback(&window).transport.factor(), 16);
    button(&ctx, &mut window, "x1");
    button(&ctx, &mut window, "Play");
    assert!(playback(&window).transport.playing());
    let from = playback(&window).transport.position();
    frame(&ctx, &mut window, Vec::new());
    assert!(playback(&window).transport.position() > from);
    button(&ctx, &mut window, "Pause");
    let at = playback(&window).transport.position();
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(playback(&window).transport.position(), at);
    // The middle of the slider, which stands left of "Fit view".
    let fit = place(&ctx, &mut window, "Fit view");
    let gap = ctx.global_style().spacing.item_spacing.x + ctx.global_style().spacing.button_padding.x;
    let half = ctx.global_style().spacing.slider_width / 2.0;
    press(&ctx, &mut window, Pos2::new(fit.left() - gap - half, fit.center().y));
    let position = playback(&window).transport.position();
    assert!((2.0..3.0).contains(&position), "{position}");
}

#[test]
fn the_program_marks_the_line_of_the_tool_and_scrolls_to_it_while_it_plays() {
    // 200 lines before the slot's end put the last moves far down.
    let extra = "(x)\n".repeat(200) + "G0 Z10.\nG0 X0.\n";
    let (ctx, mut window) = open(loaded("pane-scroll.nc", &extra));
    assert!(window.drawn_lines().contains(&7), "{:?}", window.drawn_lines());
    button(&ctx, &mut window, "Play");
    for _ in 0..600 {
        frame(&ctx, &mut window, Vec::new());
    }
    assert!(!playback(&window).transport.playing(), "at the end");
    assert!(window.drawn_lines().contains(&212), "{:?}", window.drawn_lines());
    button(&ctx, &mut window, "Step back");
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("line 213") && painted.contains(">\n"), "{painted}");
}

#[test]
fn a_click_on_a_finding_seeks_and_pauses() {
    let (ctx, mut window) = open(loaded("pane-finding.nc", "G0 Z10.\nG0 X350.\n"));
    let fail = window
        .model()
        .expect("done")
        .findings()
        .iter()
        .position(|f| f.lines.as_ref().and_then(|l| l.first()) == Some(13))
        .expect("line 13");
    button(&ctx, &mut window, "x1");
    button(&ctx, &mut window, "Play");
    let pos = ctx.read_response(Id::unique(("sim-finding", fail))).expect("the row").rect.center();
    press(&ctx, &mut window, pos);
    assert_eq!((playback(&window).line(), playback(&window).transport.playing()), (Some(13), false));
    assert!(words(&ctx, &mut window).contains("line 13"));
}

#[test]
fn the_picture_changes_after_a_cut() {
    let (ctx, mut window) = open(loaded("pane-picture.nc", ""));
    let (w, uncut) = drawn(&ctx, &mut window, 0);
    assert!(uncut.iter().any(|s| *s > 0));
    for _ in 0..5 {
        button(&ctx, &mut window, "Step forward");
    }
    let (same, cut) = drawn(&ctx, &mut window, 5);
    assert_eq!(same, w);
    let changed = uncut.iter().zip(&cut).filter(|(a, b)| a != b).count();
    assert!(changed > 1000, "{changed}");
    assert_eq!(window.exit_code(), 3);
    // A window at rest asks for no further frame.
    let idle = (0..200).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        frame(&ctx, &mut window, Vec::new());
        !ctx.has_requested_repaint()
    });
    assert!(idle, "the pane repaints for ever");
}

#[test]
fn a_drag_turns_the_eye_and_fit_view_brings_it_back() {
    let (ctx, mut window) = open(loaded("pane-eye.nc", ""));
    let first = window.camera().expect("a camera");
    let at = ctx.read_response(Id::unique("sim-picture")).expect("the pane").rect.center();
    let button_at = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let to = at + egui::vec2(80.0, 30.0);
    frame(&ctx, &mut window, vec![Event::PointerMoved(at)]);
    frame(&ctx, &mut window, vec![button_at(at, true)]);
    frame(&ctx, &mut window, vec![Event::PointerMoved(to)]);
    frame(&ctx, &mut window, vec![button_at(to, false)]);
    let turned = window.camera().expect("a camera");
    assert!(turned.azimuth < first.azimuth && turned.elevation > first.elevation, "{turned:?}");
    button(&ctx, &mut window, "Fit view");
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(window.camera(), Some(first));
}

#[test]
fn a_refused_seed_is_shown_in_full_with_the_findings_still_there() {
    let model = loaded("pane-refused.nc", "G55\nG0 X0. Y0. Z10.\n");
    let why = model.playback().and_then(Result::err).expect("refused").to_owned();
    let verdict = model.verdict().to_owned();
    let (ctx, mut window) = open(model);
    let painted = words(&ctx, &mut window);
    for want in ["No 3D playback of this program", &why, &verdict, "do not change", "G0 X-30. Y0. Z10."] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
    // The last line of the refusal ends above the listing: none of it is cut.
    let last = place(&ctx, &mut window, "The findings and the result above do not change.");
    let first = ctx.read_response(Id::unique(("sim-line", 1_usize))).expect("the first row").rect;
    assert!(last.bottom() <= first.top(), "{last:?} {first:?}");
    assert!(!painted.contains("Play\n") && window.picture().is_none(), "{painted}");
    // The refusal takes little height: the listing keeps most of the window.
    assert!(window.drawn_lines().len() > 16, "{:?}", window.drawn_lines());
    assert!(ctx.read_response(Id::unique(("sim-finding", 0_usize))).is_some());
}

/// A window over the slot program on an 80 x 40 stock `z` mm thick.
pub fn thick(name: &str, z: f64) -> Model {
    let mut a = args(&tmp(name, &program("")), TOOLS);
    a.stock = [-40.0, -20.0, -z, 40.0, 20.0, 0.0];
    load(&a).expect("the inputs are good")
}

#[test]
fn the_pane_says_when_the_stock_is_at_most_a_cell_thick() {
    const SAYS: &str = "The stock is not thicker than a cell: the picture can be empty.";
    let (ctx, mut window) = open(thick("pane-thin.nc", 0.5));
    let at = place(&ctx, &mut window, SAYS);
    // In full: on one line, left of the findings, above the listing.
    let row = ctx.read_response(Id::unique(("sim-finding", 0_usize))).expect("the findings").rect;
    let first = ctx.read_response(Id::unique(("sim-line", 1_usize))).expect("the listing").rect;
    assert!(at.left() >= 0.0 && at.right() < row.left() && at.bottom() <= first.top(), "{at:?} {row:?} {first:?}");
    assert!(at.height() < 20.0, "{at:?}");
    let (ctx, mut window) = open(thick("pane-normal.nc", 10.0));
    assert!(!words(&ctx, &mut window).contains("not thicker than a cell"));
    // A stock exactly one cell thick, by the check's cell (#8543).
    let mut a = args(&tmp("pane-equal.nc", &program("")), TOOLS);
    a.stock = [-40.0, -20.0, -2.0, 40.0, 20.0, 0.0];
    a.cell = Some(2.0);
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    place(&ctx, &mut window, SAYS);
}

fn key(key: Key) -> Vec<Event> {
    let to = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    vec![to(true), to(false)]
}

#[test]
fn the_arrow_keys_turn_the_eye_and_keep_the_focus_and_tab_leaves() {
    let (ctx, mut window) = open(loaded("pane-keys.nc", ""));
    let id = Id::unique("sim-picture");
    assert_ne!(ctx.memory(|m| m.focused()), Some(id));
    let at = ctx.read_response(id).expect("the pane").rect.center();
    press(&ctx, &mut window, at);
    assert_eq!(ctx.memory(|m| m.focused()), Some(id), "after a click");
    for (arrow, azimuth, elevation) in [(Key::ArrowLeft, -0.1, 0.0), (Key::ArrowRight, 0.1, 0.0), (Key::ArrowUp, 0.0, 0.1), (Key::ArrowDown, 0.0, -0.1)] {
        for press in 1..=3 {
            let before = window.camera().expect("a camera");
            frame(&ctx, &mut window, key(arrow));
            frame(&ctx, &mut window, Vec::new());
            let after = window.camera().expect("a camera");
            let turned = (after.azimuth - before.azimuth - azimuth).abs() < 1e-9 && (after.elevation - before.elevation - elevation).abs() < 1e-9;
            assert!(turned, "{arrow:?} {press}: {before:?} to {after:?}");
            assert_eq!(ctx.memory(|m| m.focused()), Some(id), "{arrow:?} {press}");
        }
    }
    frame(&ctx, &mut window, key(Key::Tab));
    frame(&ctx, &mut window, Vec::new());
    assert_ne!(ctx.memory(|m| m.focused()), Some(id));
}

#[test]
fn the_picture_has_a_name_for_a_screen_reader() {
    let (ctx, mut window) = open(loaded("pane-name.nc", ""));
    ctx.enable_accesskit();
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))), ..Default::default() };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let update = full.platform_output.accesskit_update.expect("a tree");
    let picture = Id::unique("sim-picture").accesskit_id();
    let node = update.nodes.iter().find(|(id, _)| *id == picture).expect("the picture is in the tree");
    assert_eq!(node.1.label(), Some("3D picture of the stock"));
}

#[test]
fn a_drag_gives_the_picture_the_focus() {
    let (ctx, mut window) = open(loaded("pane-drag-focus.nc", ""));
    let id = Id::unique("sim-picture");
    let at = ctx.read_response(id).expect("the pane").rect.center();
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
    let to = at + egui::vec2(80.0, 30.0);
    frame(&ctx, &mut window, vec![Event::PointerMoved(at)]);
    frame(&ctx, &mut window, vec![button(at, true)]);
    frame(&ctx, &mut window, vec![Event::PointerMoved(to)]);
    assert_eq!(ctx.memory(|m| m.focused()), Some(id), "while the button is down");
    frame(&ctx, &mut window, vec![button(to, false)]);
    assert_eq!(ctx.memory(|m| m.focused()), Some(id));
}

/// The strokes drawn at the pane's edge, and whether each is over the image.
fn outlines(ctx: &egui::Context, window: &mut Window) -> Vec<(egui::Stroke, bool)> {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))), ..Default::default() };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let pane = ctx.read_response(Id::unique("sim-picture")).expect("the pane").rect;
    let image = full.shapes.iter().position(|s| s.shape.texture_id() != egui::TextureId::default()).expect("the image");
    let at_edge = |(i, s): (usize, &egui::epaint::ClippedShape)| match &s.shape {
        Shape::Rect(r) if r.rect == pane && r.stroke.width > 0.0 => Some((r.stroke, i > image)),
        _ => None,
    };
    full.shapes.iter().enumerate().filter_map(at_edge).collect()
}

#[test]
fn a_focused_picture_has_an_outline_that_reads_in_both_themes() {
    let id = Id::unique("sim-picture");
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        for by_click in [true, false] {
            let (ctx, mut window) = open(loaded("pane-outline.nc", ""));
            ctx.set_theme(theme);
            drawn(&ctx, &mut window, 0);
            assert_eq!(outlines(&ctx, &mut window), [], "{theme:?}: without focus");
            if by_click {
                let at = ctx.read_response(id).expect("the pane").rect.center();
                press(&ctx, &mut window, at);
            } else {
                for _ in 0..100 {
                    if ctx.memory(|m| m.focused()) == Some(id) {
                        break;
                    }
                    frame(&ctx, &mut window, key(Key::Tab));
                }
            }
            assert_eq!(ctx.memory(|m| m.focused()), Some(id), "{theme:?} {by_click}");
            let seen = outlines(&ctx, &mut window);
            let [(stroke, on_top)] = seen[..] else { panic!("{theme:?} {by_click}: {seen:?}") };
            let ground = ctx.global_style().visuals.extreme_bg_color;
            assert_eq!(ctx.global_style().visuals.dark_mode, theme == egui::Theme::Dark);
            let read = ratio(over(stroke.color, ground), ground);
            assert!(on_top && read >= 3.0, "{theme:?} {by_click}: on top {on_top}, {read:.2}:1");
        }
    }
}
