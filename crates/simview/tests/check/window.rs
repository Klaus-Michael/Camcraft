//! #2587: the window of `camcraft-sim`, drawn in a plain egui context (no
//! renderer, no window). The normal gate does not build the feature; run
//! these with `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs and src/window.
//!
//! Provenance: our own tests over our own reports.

use std::sync::mpsc;

use camcraft_simview::check::report::Report;
use camcraft_simview::viewer::{Job, Model};
use camcraft_simview::window::Window;
use egui::{Event, Id, PointerButton, Pos2, RawInput, Shape};

/// Draw one frame and give the texts it painted.
fn frame(ctx: &egui::Context, window: &mut Window, events: Vec<Event>) -> String {
    fn texts(shape: &Shape, out: &mut String) {
        match shape {
            Shape::Text(t) => {
                out.push_str(t.galley.text());
                out.push('\n');
            }
            Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))),
        events,
        ..Default::default()
    };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let mut out = String::new();
    full.shapes.iter().for_each(|s| texts(&s.shape, &mut out));
    out
}

fn click(ctx: &egui::Context, window: &mut Window, id: Id) -> String {
    let pos = ctx.read_response(id).expect("the row is drawn").rect.center();
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(ctx, window, vec![Event::PointerMoved(pos)]);
    frame(ctx, window, vec![button(true)]);
    frame(ctx, window, vec![button(false)]);
    frame(ctx, window, Vec::new())
}

/// A window over `lines` NC lines and `report`, its check ended.
fn shown(lines: usize, report: Report) -> (egui::Context, Window, String) {
    let text: String = (1..=lines).map(|n| format!("G1 X{n}\n")).collect();
    let mut window = Window::new("part.nc".to_owned(), Job::spawn(move || Ok(Model::new(&text, &report))));
    let ctx = egui::Context::default();
    while window.model().is_none() {
        frame(&ctx, &mut window, Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    frame(&ctx, &mut window, Vec::new());
    let painted = frame(&ctx, &mut window, Vec::new());
    (ctx, window, painted)
}

fn two_failures() -> Report {
    let mut r = Report::default();
    r.not_judged("machine limits", "no machine file is given");
    r.fail("stock", "line 90000: the rapid runs T1 through material");
    r.fail("holder law", "line 3: the holder of T1 meets material");
    r
}

#[test]
fn a_checked_program_shows_its_lines_findings_and_verdict() {
    let (_, window, painted) = shown(100_000, two_failures());
    for want in [
        "result: FAILED",
        "part.nc - 2 FAIL, 1 NOT JUDGED",
        "NOT JUDGED  machine limits  (no line)",
        "FAIL  stock  (line 90000)",
        "the holder of T1 meets material",
        "G1 X3\n",
        "FAIL\n",
    ] {
        assert!(painted.contains(want), "{want:?} is not painted:\n{painted}");
    }
    let lines = window.drawn_lines();
    assert!(lines.start == 0 && lines.len() < 80, "only the visible rows: {lines:?}");
    assert!(!painted.contains("G1 X200\n"), "{painted}");
    assert_eq!(window.exit_code(), 2);
}

#[test]
fn the_select_action_scrolls_to_the_line() {
    let (ctx, mut window, _) = shown(100_000, two_failures());
    window.select(1);
    let painted = frame(&ctx, &mut window, Vec::new());
    let lines = window.drawn_lines();
    assert!(lines.contains(&89_999) && lines.len() < 80, "{lines:?}");
    assert!(painted.contains("G1 X90000\n"), "{painted}");
    // A finding with no line leaves the view where it is.
    window.select(0);
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(window.drawn_lines(), lines);
    assert_eq!(window.model().and_then(Model::selected_line), None);
}

#[test]
fn the_last_line_is_reached() {
    let mut r = Report::default();
    r.fail("stock", "line 5000: x");
    let (ctx, mut window, _) = shown(5000, r);
    window.select(0);
    for _ in 0..3 {
        frame(&ctx, &mut window, Vec::new());
    }
    assert_eq!(window.drawn_lines().end, 5000);
    assert!(frame(&ctx, &mut window, Vec::new()).contains("G1 X5000\n"));
}

#[test]
fn a_click_on_a_finding_selects_it_and_scrolls_to_its_line() {
    let (ctx, mut window, _) = shown(100_000, two_failures());
    click(&ctx, &mut window, Id::unique(("sim-finding", 1_usize)));
    assert_eq!(window.model().and_then(Model::selected), Some(1));
    assert!(window.drawn_lines().contains(&89_999), "{:?}", window.drawn_lines());
}

#[test]
fn a_click_on_a_marked_line_selects_its_finding() {
    let (ctx, mut window, _) = shown(100, two_failures());
    click(&ctx, &mut window, Id::unique(("sim-line", 2_usize)));
    assert_eq!(window.model().and_then(Model::selected), None);
    let painted = click(&ctx, &mut window, Id::unique(("sim-line", 3_usize)));
    let model = window.model().expect("done");
    assert_eq!((model.selected(), model.selected_line()), (Some(2), Some(3)));
    assert!(!painted.contains("Select a finding"), "{painted}");
}

#[test]
fn a_long_findings_list_draws_only_its_visible_rows() {
    let mut r = Report::default();
    for line in 1..=5000 {
        r.not_judged("indexed A", &format!("line {line}: a turn"));
    }
    let (ctx, mut window, _) = shown(5000, r);
    let findings = window.drawn_findings();
    assert!(findings.start == 0 && findings.len() < 40, "{findings:?}");
    // A click on a marked line brings its finding into the list.
    click(&ctx, &mut window, Id::unique(("sim-line", 30_usize)));
    frame(&ctx, &mut window, Vec::new());
    assert!(window.drawn_findings().contains(&29), "{:?}", window.drawn_findings());
}

#[test]
fn a_running_check_and_a_failed_check_never_look_like_a_pass() {
    let (go, wait) = mpsc::channel::<()>();
    let why = "part.nc: line 4: the rotary axis word 'A' is refused";
    let job = Job::spawn(move || {
        let _ = wait.recv();
        Err(why.to_owned())
    });
    let mut window = Window::new("part.nc".to_owned(), job);
    let ctx = egui::Context::default();
    frame(&ctx, &mut window, Vec::new());
    let painted = frame(&ctx, &mut window, Vec::new());
    assert!(painted.contains("Checking part.nc - no verdict yet"), "{painted}");
    assert!(!painted.contains("result:"), "{painted}");
    assert_eq!(window.exit_code(), 3);
    go.send(()).expect("the worker waits");
    let mut painted = String::new();
    while window.exit_code() == 3 {
        painted = frame(&ctx, &mut window, Vec::new());
    }
    painted.push_str(&frame(&ctx, &mut window, Vec::new()));
    assert!(painted.contains("ERROR - the program was not checked") && painted.contains(why), "{painted}");
    assert!(!painted.contains("result:") && !painted.contains("PASS"), "{painted}");
    assert_eq!(window.exit_code(), 1);
}
