//! #256 in the shell: the G-code viewer lists every program line from
//! the same left edge, the way a program reads, and a line wider than
//! the window stays on its one row so the scroll cursor stays exact.
//! Provenance: our own tests over our own viewer; no HSMWorks material
//! involved.

use super::*;
use egui_kittest::kittest::NodeT;

#[path = "gcode_viewer_note.rs"]
mod gcode_viewer_note;

/// A program whose lines differ a lot in length, plus one comment far
/// wider than the viewer's default 560 px.
const PROGRAM: [&str; 5] = [
    "%",
    "G00 G90 G54 X12.5 Y-40. S8000 M3",
    "M30",
    "(A COMMENT FAR WIDER THAN THE VIEWER WINDOW - TOOL 1 IS A 6 MM FLAT END MILL, 3 FLUTES, 20 MM FLUTE LENGTH, 50 MM STICKOUT)",
    "%",
];

/// The viewer's label for program line `i` (0-based): the posted line
/// alone - the gutter number is its own, non-selectable label (#1089),
/// so a copy never carries it (`gcode_view::gcode_listing`).
fn row_label(i: usize) -> String {
    PROGRAM[i].to_owned()
}

/// The shell with the viewer open on [`PROGRAM`], laid out.
pub(super) fn viewer() -> Harness<'static, ShellUi> {
    let mut harness = shell_harness();
    harness.state_mut().state.post_view = Some(PostView {
        path: std::path::PathBuf::from("p.nc"),
        program: PROGRAM.join("\n"),
        line_pos: vec![None; PROGRAM.len()],
        open: true,
        line: 0,
        blocks: Vec::new(),
        trace: false,
        not_judged: None,
    });
    harness.run();
    harness
}

/// Where the frame painted program line `i`'s text: the left edge of
/// its galley, read off the frame's shapes. The accessibility rect is
/// the row's box, which spans the row whether the text inside it is
/// centred or not, so it cannot tell the two apart.
fn painted_left(h: &Harness<'static, ShellUi>, i: usize) -> f32 {
    fn find(shape: &egui::Shape, text: &str) -> Option<f32> {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos.x + t.galley.rect.left()),
            egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, text)),
            _ => None,
        }
    }
    let text = row_label(i);
    h.output()
        .shapes
        .iter()
        .find_map(|c| find(&c.shape, &text))
        .unwrap_or_else(|| panic!("the frame painted no {text:?}"))
}

#[test]
fn every_gcode_line_starts_at_the_listings_left_edge() {
    let harness = viewer();
    let left = |i: usize| painted_left(&harness, i);
    let (short, long) = (left(2), left(1));
    assert!(
        (short - long).abs() < 0.5,
        "\"M30\" starts at x {short}, the longer motion line at x {long}: centred, not listed"
    );
    assert!(
        (left(0) - long).abs() < 0.5,
        "the '%' line starts there too"
    );
}

#[test]
fn gcode_words_are_coloured_by_kind_and_the_text_is_untouched() {
    let harness = viewer();
    fn job(shape: &egui::Shape, text: &str) -> Option<std::sync::Arc<egui::text::LayoutJob>> {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.galley.job.clone()),
            egui::Shape::Vec(v) => v.iter().find_map(|s| job(s, text)),
            _ => None,
        }
    }
    let colours = |i: usize| -> Vec<egui::Color32> {
        let text = row_label(i);
        let j = harness
            .output()
            .shapes
            .iter()
            .find_map(|c| job(&c.shape, &text))
            .expect("row painted");
        assert_eq!(j.text, text, "display only: the text is the posted line");
        let mut v: Vec<_> = j.sections.iter().map(|s| s.format.color).collect();
        v.sort_by_key(|c| c.to_array());
        v.dedup();
        v
    };
    assert!(colours(1).len() >= 4, "motion line: G, axis, number, feed...");
    assert!(colours(3)[0] != colours(1)[0] || colours(3).len() == 1, "comment has its ink");
}

/// A long program with a distinct text per line, the viewer open.
fn long_viewer(lines: usize) -> Harness<'static, ShellUi> {
    let mut harness = shell_harness();
    harness.state_mut().state.post_view = Some(PostView {
        path: std::path::PathBuf::from("p.nc"),
        program: (0..lines)
            .map(|i| format!("G01 X{i}.5 Y0. F200."))
            .collect::<Vec<_>>()
            .join("
"),
        line_pos: (0..lines).map(|i| Some([i as f64, 0.0, 0.0])).collect(),
        open: true,
        line: 0,
        blocks: Vec::new(),
        trace: false,
        not_judged: None,
    });
    harness.run();
    harness
}

fn cursor(h: &Harness<'static, ShellUi>) -> usize {
    h.state().state.post_view.as_ref().map_or(usize::MAX, |v| v.line)
}

#[test]
fn ticking_trace_toggles_the_trace_view() {
    let mut harness = viewer();
    harness.get_by_label("trace").click();
    harness.run_steps(5);
    assert!(harness.state().state.post_view.as_ref().is_some_and(|v| v.trace));
    harness.get_by_label("trace").click();
    harness.run_steps(5);
    assert!(harness.state().state.post_view.as_ref().is_some_and(|v| !v.trace));
}

#[test]
fn clicking_a_line_moves_the_cursor_there() {
    // First row, a row in the top half page, a middle row, the last
    // row: each click puts the cursor on exactly that row, the band
    // follows it, and the viewport's segment is its move (#1089).
    let mut harness = long_viewer(300);
    harness.get_by_label("G01 X150.5 Y0. F200.").scroll_to_me();
    harness.run_steps(20);
    let mid = cursor(&harness);
    assert!(mid > 100, "scrolled to the middle of the program: {mid}");
    for target in [mid + 3, 0usize, 4, 150, 299, 295, 1] {
        let label = format!("G01 X{target}.5 Y0. F200.");
        // Bring the row into view first (a click needs it on screen).
        harness.get_by_label(&label).scroll_to_me();
        harness.run_steps(10);
        harness.get_by_label(&label).click();
        harness.run_steps(30);
        assert_eq!(cursor(&harness), target, "the click became the cursor");
        assert!(
            super::super::shell::gcode_segment(&harness.state().state).is_some(),
            "the amber segment follows row {target}"
        );
    }
}

#[test]
fn the_cursor_line_is_highlighted() {
    let mut harness = long_viewer(300);
    harness.get_by_label("G01 X150.5 Y0. F200.").scroll_to_me();
    harness.run_steps(20);
    let cur = cursor(&harness);
    // #5960: the cursor line is the kit table's selected row; its row
    // button reads the line's number.
    let number = (cur + 1).to_string();
    let row = harness.get_by_role_and_label(egui::accesskit::Role::Button, &number);
    assert_eq!(
        row.accesskit_node().is_selected(),
        Some(true),
        "cursor line {cur} is not marked selected"
    );
    assert_eq!(selected_count(&harness), 1, "exactly one line is selected");
}

#[test]
fn dragging_across_lines_and_copying_takes_the_code_not_the_numbers() {
    let mut harness = viewer();
    let a = harness.get_by_label(&row_label(1)).rect();
    let b = harness.get_by_label(&row_label(2)).rect();
    harness.hover_at(a.left_center() + egui::vec2(1.0, 0.0));
    harness.event(egui::Event::PointerButton {
        pos: a.left_center() + egui::vec2(1.0, 0.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
    harness.event(egui::Event::PointerMoved(b.right_center() + egui::vec2(-1.0, 0.0)));
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos: b.right_center() + egui::vec2(-1.0, 0.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
    harness.event(egui::Event::Copy);
    harness.step();
    let copied: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    let text = copied.join("
");
    assert!(text.contains("G00 G90 G54 X12.5"), "the line is copyable: {copied:?}");
    assert!(text.contains("M30"), "and so is the next: {copied:?}");
    assert!(!text.contains("   2  "), "without the gutter number: {copied:?}");
}

/// How many rows in the G-code viewer window are marked selected.
fn selected_count(h: &Harness<'static, ShellUi>) -> usize {
    let Some(win) = h
        .query_all_by_role(egui::accesskit::Role::Window)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("G-code - ")))
    else {
        return 0;
    };
    win.query_all_by(|n| n.is_selected() == Some(true)).count()
}

fn set_program(h: &mut Harness<'static, ShellUi>, lines: usize) {
    if let Some(v) = h.state_mut().state.post_view.as_mut() {
        v.program = (0..lines).map(|i| format!("G01 X{i}.5 Y1. F100.")).collect::<Vec<_>>().join("
");
        v.line_pos = (0..lines).map(|i| Some([i as f64, 0.0, 0.0])).collect();
    }
}

#[test]
fn a_click_pin_does_not_outlive_its_listing() {
    // Click a late row, then a shorter program replaces the listing: the
    // stale pin must not index past the new end or hide the band.
    let mut harness = long_viewer(300);
    for target in [299usize, 5] {
        harness.get_by_label(&format!("G01 X{target}.5 Y0. F200.")).scroll_to_me();
        harness.run_steps(10);
        harness.get_by_label(&format!("G01 X{target}.5 Y0. F200.")).click();
        harness.run_steps(30);
        assert_eq!(cursor(&harness), target);
        for lines in [20usize, 1, 0] {
            set_program(&mut harness, lines);
            harness.run_steps(10);
            let c = cursor(&harness);
            assert!(c < lines.max(1), "cursor {c} is a row of the {lines}-line listing");
            if lines > 0 {
                assert_eq!(selected_count(&harness), 1, "a row is highlighted in the {lines}-line listing");
            }
        }
        // Back to the long program for the second round.
        set_program(&mut harness, 300);
        if let Some(v) = harness.state_mut().state.post_view.as_mut() {
            v.program = (0..300).map(|i| format!("G01 X{i}.5 Y0. F200.")).collect::<Vec<_>>().join("
");
        }
        harness.run_steps(10);
    }
}

#[test]
fn a_wheel_scroll_after_a_click_releases_the_pin() {
    let mut harness = long_viewer(300);
    harness.get_by_label("G01 X150.5 Y0. F200.").scroll_to_me();
    harness.run_steps(10);
    let target = cursor(&harness) + 3;
    harness.get_by_label(&format!("G01 X{target}.5 Y0. F200.")).click();
    harness.run_steps(30);
    assert_eq!(cursor(&harness), target);
    let at = harness.get_by_label(&format!("G01 X{target}.5 Y0. F200.")).rect().center();
    harness.hover_at(at);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, -10.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(30);
    assert!(cursor(&harness) > target + 3, "the cursor followed the wheel: {}", cursor(&harness));
}

#[test]
fn a_same_length_new_listing_does_not_inherit_the_pin() {
    // The case the key exists for: the new listing has the SAME middle
    // row as the pin recorded, so only the listing key tells the stale
    // pin from a live one. Row 299 cannot reach the middle (pinned
    // middle ~289); the replacement must read its own middle row.
    let mut harness = long_viewer(300);
    harness.get_by_label("G01 X299.5 Y0. F200.").scroll_to_me();
    harness.run_steps(10);
    harness.get_by_label("G01 X299.5 Y0. F200.").click();
    harness.run_steps(30);
    assert_eq!(cursor(&harness), 299, "the last row is pinned");
    set_program(&mut harness, 300);
    harness.run_steps(10);
    let c = cursor(&harness);
    assert!(c < 299, "the new listing reads its own middle row, not the stale pin: {c}");
    assert_eq!(selected_count(&harness), 1, "and highlights it");
}

/// #5960: a listing row is the kit table's row button. Tab-style focus
/// on a row below the fold scrolls it into the listing's view
/// (`Table::reveal_row`), and Enter on it moves the cursor there.
#[test]
fn enter_on_a_focused_row_below_the_fold_moves_the_cursor_there() {
    let mut harness = long_viewer(300);
    let target = 120usize;
    let number = (target + 1).to_string();
    let row = |h: &Harness<'static, ShellUi>| h.get_by_role_and_label(egui::accesskit::Role::Button, &number).rect();
    let view = harness.get_by_label("G01 X0.5 Y0. F200.").rect();
    assert!(row(&harness).top() > view.bottom() + 200.0, "row {target} starts below the fold");
    harness.get_by_role_and_label(egui::accesskit::Role::Button, &number).focus();
    harness.run_steps(10);
    let Some(win) = harness.ctx.memory(|m| m.area_rect(egui::Id::unique("gcode-viewer"))) else {
        panic!("the G-code window is open");
    };
    assert!(win.contains(row(&harness).center()), "the focused row scrolled into view: {:?} in {win:?}", row(&harness));
    harness.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    harness.run_steps(30);
    assert_eq!(cursor(&harness), target, "Enter on the focused row became the cursor");
}

/// #5960: the cursor counts rows from the first kit row's measured top.
/// A newly opened viewer publishes no guessed row: its first frame keeps
/// the cursor, a later frame moves it to the middle row; closing the
/// viewer drops the measurement so a reopen measures again.
#[test]
fn a_new_viewer_publishes_no_cursor_row_before_it_measures_its_rows() {
    let lead = || egui::Id::unique("gcode-row-lead");
    let mut harness = shell_harness();
    harness.state_mut().state.post_view = Some(PostView {
        path: std::path::PathBuf::from("p.nc"),
        program: (0..300).map(|i| format!("G01 X{i}.5 Y0. F200.")).collect::<Vec<_>>().join("\n"),
        line_pos: vec![None; 300],
        open: true,
        line: 250,
        blocks: Vec::new(),
        trace: false,
        not_judged: None,
    });
    harness.step();
    assert_eq!(cursor(&harness), 250, "the unmeasured first frame keeps the cursor");
    assert!(harness.ctx.data(|d| d.get_temp::<f32>(lead())).is_some(), "the first frame measured the rows");
    harness.run_steps(5);
    assert!(cursor(&harness) < 30, "then the middle row of the top page is the cursor: {}", cursor(&harness));
    if let Some(v) = harness.state_mut().state.post_view.as_mut() {
        v.open = false;
    }
    harness.run_steps(2);
    assert!(harness.ctx.data(|d| d.get_temp::<f32>(lead())).is_none(), "closing drops the measurement");
}

/// #6300 slice D: the viewer header says the word; the not-judged reason is
/// the "Post warning" row of the Issues card and is on no page.
#[test]
fn the_viewer_warning_is_a_word_and_the_reason_is_a_row_of_the_card() {
    const LINE: &str = "the simulation did not judge 7 lines (6300)";
    let mut harness = viewer();
    {
        let st = &mut harness.state_mut().state;
        st.warn_post(LINE);
        if let Some(v) = st.post_view.as_mut() {
            v.not_judged = Some(LINE.to_owned());
        }
    }
    harness.run_steps(3);
    assert!(harness.query_by_label("WARNING - see Issues").is_some(), "the header says the word");
    assert!(harness.query_by_label_contains(LINE).is_none(), "the reason is on no page");
    let st = &harness.state().state;
    assert!(st.issues_view.reasons.get("Post warning").is_some_and(|r| r.contains(LINE)), "the reason is in the Issues store");
}
