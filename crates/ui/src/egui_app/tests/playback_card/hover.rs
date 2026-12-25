//! #7889: a hover on the playback card's timeline names the operation under
//! the pointer and gives its time, its start and its end. The times come
//! from the spans that end at the card's total, so they add up to it. Read
//! back through AccessKit: labels and rects, no pixels.
//! Gate map: covers ui::egui_app::playback_card::hover.
//! Provenance: our own tests over our own playback card.

use super::*;

use camcraft_app::operation::SrcRef;

use crate::egui_app::playback_card::hover;
use crate::egui_app::playback_card::tools::{CardTools, OpTool};
use crate::state::CommandKind;

mod shots;

/// Contour2 is a third of a second long and runs a second time at the end.
const JOB: [&str; 4] = ["Face1", "Contour2", "Pocket3", "Contour2"];
/// What the tip says of each run of [`job`], in program order. The four
/// times are 62 + 0 + 121 + 37 = 220 seconds, the card's 03:40.
const TIPS: [(&str, &str); 4] = [
    ("Face1", "Time 01:02, from 00:00 to 01:02"),
    ("Contour2 (run 1 of 2)", "Time under 00:01, from 01:02 to 01:02"),
    ("Pocket3", "Time 02:01, from 01:02 to 03:03"),
    ("Contour2 (run 2 of 2)", "Time 00:37, from 03:03 to 03:40"),
];

/// Four runs of 62.6 s (2 s of it a dwell), 0.3 s, 120.5 s and 36.8 s.
fn job() -> Script {
    let seg = |op: usize, secs: f64, dwell: f64| camcraft_app::sim::Seg {
        from: Point3::new(0.0, 0.0, 5.0),
        to: Point3::new(0.0, 0.0, -5.0),
        arc: None,
        secs,
        dwell,
        feed: Some(300.0),
        op,
        abc: ([0.0; 3], [0.0; 3]),
        pl: 1.0,
        rl: 0.0,
        rot: None,
        work: None,
    };
    let mut sc = Script { ops: JOB.map(String::from).to_vec(), ..Default::default() };
    sc.segs = vec![seg(0, 60.6, 2.0), seg(1, 0.3, 0.0), seg(2, 120.5, 0.0), seg(3, 36.8, 0.0)];
    sc.cum = vec![62.6, 62.9, 183.4, 220.2];
    sc.total = 220.2;
    sc
}

/// `mm:ss` back to seconds.
fn secs(clock: &str) -> u64 {
    let (m, s) = clock.split_once(':').expect("mm:ss");
    m.parse::<u64>().expect("minutes") * 60 + s.parse::<u64>().expect("seconds")
}

#[test]
fn the_times_of_the_operations_add_up_to_the_total_on_the_card() {
    let sc = job();
    let starts = OpStarts::of(&sc);
    let mut sum = 0;
    for (i, s) in timeline::spans(&sc, &starts).enumerate() {
        assert_eq!((hover::run_name(&sc, &starts, i).as_str(), hover::time_line(&s).as_str()), TIPS[i], "run {i}");
        let shown = hover::run_time(s.start, s.end);
        sum += if shown.starts_with("under") { 0 } else { secs(&shown) };
    }
    assert_eq!(timeline::clock(sc.total), "03:40", "the total on the card");
    assert_eq!(sum, secs("03:40"), "the times in the tips add up to it");
    // Past the longest time of the clock a run still reads its own time.
    assert_eq!(hover::run_time(359_990.0, 360_100.0), "01:50");
}

/// On a script from real paths: nothing of the total is outside the spans,
/// and the rapid to the next operation is in that operation's time.
#[test]
fn every_second_of_the_program_is_in_one_operation() {
    let sc = three();
    let starts = OpStarts::of(&sc);
    let spans: Vec<_> = timeline::spans(&sc, &starts).collect();
    let sum: f64 = spans.iter().map(|s| s.end - s.start).sum();
    assert!((sum - sc.total).abs() < 1e-9, "{sum} of {}", sc.total);
    assert_eq!(sc.connectors.len(), 2, "one rapid between each two operations");
    for (k, &c) in sc.connectors.iter().enumerate() {
        let s = &spans[k + 1];
        assert!((s.start - sc.cum[c - 1]).abs() < 1e-9 && s.end > sc.cum[c], "the rapid is the first move of {}", s.name);
    }
}

#[test]
fn a_very_narrow_operation_is_found_around_its_middle() {
    let sc = job();
    let starts = OpStarts::of(&sc);
    let at = |x: f32| hover::run_at(&sc, &starts, x, 20.0, 560.0);
    let mid = timeline::x_of(62.75, sc.total, 20.0, 560.0);
    let half = hover::GRAB_W / 2.0;
    for x in [mid - half + 0.1, mid, mid + half - 0.1] {
        assert_eq!(at(x), Some(1), "the 0.3 s run is less than a point wide and is still found at {x}");
    }
    assert_eq!(at(mid - half - 0.5), Some(0));
    assert_eq!(at(mid + half + 0.5), Some(2));
    assert_eq!((at(20.0), at(580.0)), (Some(0), Some(3)), "the two ends of the bar");
    // Three short runs side by side: each one answers at its own middle.
    let mut many = job();
    many.cum = vec![200.0, 201.0, 202.0, 203.0];
    many.total = 203.0;
    let starts = OpStarts::of(&many);
    for (i, t) in [(1, 200.5), (2, 201.5), (3, 202.5)] {
        let x = timeline::x_of(t, many.total, 20.0, 560.0);
        assert_eq!(hover::run_at(&many, &starts, x, 20.0, 560.0), Some(i));
    }
    assert_eq!(hover::run_at(&Script::default(), &OpStarts::default(), 50.0, 20.0, 560.0), None);
    assert_eq!(hover::run_at(&sc, &OpStarts::of(&sc), 50.0, 20.0, 0.0), None, "a bar with no width");
}

fn tips_at_once(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.interaction.tooltip_delay = 0.0;
        s.interaction.show_tooltips_only_when_still = false;
    });
}

/// The timeline alone, held (the stock removal is calculated) or not.
fn job_line(held: bool, tools: CardTools) -> Harness<'static, Line> {
    let sc = job();
    let starts = OpStarts::of(&sc);
    let h = Harness::builder().with_size(Vec2::new(600.0, 200.0)).build_ui_state(
        move |ui, l: &mut Line| {
            let pal = crate::egui_app::theme::current();
            let bar = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(560.0, 6.0));
            let names = egui::Rect::from_min_size(egui::pos2(20.0, 32.0), Vec2::new(560.0, 16.0));
            timeline::draw(ui, Rows { bar, names, show_names: true, tools: &tools }, &mut l.sim, &l.sc, &l.starts, held, &pal);
        },
        Line { sim: Sim { t: 0.0, playing: false, speed: 1.0 }, sc, starts },
    );
    tips_at_once(&h.ctx);
    h
}

#[test]
fn a_hover_on_the_bar_names_the_operation_and_its_time() {
    for held in [false, true] {
        let mut h = job_line(held, CardTools::default());
        h.run_steps(2);
        assert!(h.query_by_label_contains("Time ").is_none(), "no tip before the hover");
        let mut line_h = None;
        for (i, t) in [30.0, 62.75, 120.0, 200.0].into_iter().enumerate() {
            h.hover_at(egui::pos2(timeline::x_of(t, 220.2, 20.0, 560.0), 23.0));
            h.run_steps(3);
            let (name, time) = TIPS[i];
            let tall = h.query_by_label(time).map(|n| n.rect().height());
            assert!(tall.is_some(), "held {held}: the tip at {t} s says {time:?}");
            assert_eq!(tall, *line_h.get_or_insert(tall), "held {held}: {time:?} is on one line, as the tip before it");
            let named = h.query_all_by_label(name).any(|n| n.accesskit_node().role() == Role::Label);
            assert!(named, "held {held}: the tip at {t} s names {name:?}");
            assert_eq!(h.query_all_by_label_contains("Time ").count(), 1, "one tip at a time");
        }
        assert_eq!(h.state().sim.t, 0.0, "a hover does not move the playhead");
    }
}

#[test]
fn a_hover_on_a_name_gives_the_time_too() {
    let mut h = job_line(false, CardTools::default());
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Pocket3").hover();
    h.run_steps(3);
    assert!(h.query_by_label(&timeline::segment_tip("Pocket3")).is_some(), "what a click does");
    assert!(h.query_by_label(TIPS[2].1).is_some(), "and the operation's time");
}

/// The change marks of #7968 stand on the bar, and one tip shows at a time:
/// on a mark the tip has the operation, its time and the tool change.
#[test]
fn a_hover_on_a_tool_change_mark_gives_the_operation_and_the_change() {
    let sc = job();
    let tool = |n: u32, name: &str| Some(OpTool { number: Some(n), name: name.into() });
    let tools = CardTools::new(&sc, &OpStarts::of(&sc), vec![tool(1, "A"), tool(2, "B"), tool(3, "C"), tool(3, "C")]);
    let mut h = job_line(false, tools);
    h.run_steps(2);
    // Contour2 is less than a point wide: its mark and the next one overlap.
    // At 62.85 s the mark of Pocket3 (62.9 s) is nearer, but the tip names
    // Contour2, so it gives Contour2's own change.
    let marks = [(62.75, 1, "Tool change to T2 B at 01:02"), (62.85, 1, "Tool change to T2 B at 01:02"), (0.5, 0, "Tool change to T1 A at 00:00")];
    for (t, run, change) in marks {
        h.hover_at(egui::pos2(timeline::x_of(t, 220.2, 20.0, 560.0), 23.0));
        h.run_steps(3);
        assert!(h.query_by_label(TIPS[run].1).is_some(), "the operation at {t} s keeps its time");
        assert_eq!(h.query_all_by_label(change).count(), 1, "the change is in the tip: {change}");
        assert_eq!(h.query_all_by_label_contains(" at 0").count(), 1, "and no other change");
    }
    h.hover_at(egui::pos2(timeline::x_of(120.0, 220.2, 20.0, 560.0), 23.0));
    h.run_steps(3);
    assert!(h.query_by_label(TIPS[2].1).is_some() && h.query_by_label_contains(" at 0").is_none(), "no change away from a mark");
}

/// The shell with a second setup that has an operation of its own.
fn two_setups(size: Vec2) -> Harness<'static, ShellUi> {
    let mut h = armed(size);
    let st = &mut h.state_mut().state;
    let contour = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == "2D Contour").expect("a 2D Contour kind");
    st.pending.push_back(CommandKind::CreateSetup { name: Some("Second".into()), datum_from: None });
    st.pending.push_back(CommandKind::CreateOperation {
        name: "Contour2".into(),
        tool: "EM-0600-4FL".into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(contour),
    });
    st.pending.push_back(CommandKind::GenerateOperation("Contour2".into()));
    st.settle();
    h.run_steps(3);
    h
}

/// Both setups are on the one timeline, and in a 1000-point window, in both
/// themes, the tip of each operation is whole and inside the window.
#[test]
fn the_tip_fits_a_small_window_in_both_themes_with_two_setups() {
    let _g = snapshot_guard();
    let size = Vec2::new(1000.0, 640.0);
    for theme in [ThemeRef::Dark, ThemeRef::Named("light".to_owned())] {
        let mut h = two_setups(size);
        theme_set(&mut h.state_mut().state.session_prefs, &theme);
        h.run_steps(2);
        tips_at_once(&h.ctx);
        let sc = crate::egui_app::shell::cached_script(&mut h.state_mut().state);
        let starts = OpStarts::of(&sc);
        let spans: Vec<_> = timeline::spans(&sc, &starts).collect();
        let bar = h.get_by_role_and_label(Role::Slider, SCRUB_NAME).rect();
        let mut seen = Vec::new();
        for s in &spans {
            let x = timeline::x_of((s.start + s.end) / 2.0, sc.total, bar.left(), bar.width());
            h.hover_at(egui::pos2(x, bar.center().y));
            h.run_steps(3);
            seen.push((s.name.to_owned(), h.query_by_label(&hover::time_line(s)).map(|n| n.rect())));
        }
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
        h.run_steps(1);
        let names: Vec<&str> = seen.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Contour1", "Contour2"], "{theme:?}: the operations of both setups");
        assert!((spans[1].end - sc.total).abs() < 1e-9);
        for (name, r) in seen {
            let r = r.unwrap_or_else(|| panic!("{theme:?}: {name} has its tip"));
            assert!(r.left() >= 0.0 && r.top() >= 0.0 && r.right() <= size.x && r.bottom() <= size.y, "{theme:?}: {name}: {r:?}");
        }
    }
}
