//! #7968: the playback card names the tool that cuts, the tip of each
//! timeline segment gives its T number, and the timeline marks each tool
//! change. The job has two tools: the seeded Contour1 on EM-0600-4FL (T1),
//! Contour2 on EM-0300-2FL (T2), then Contour1 again. Everything is read
//! back through AccessKit: labels and descriptions, no pixels.
//! Gate map: covers ui::egui_app::playback_card::tools.
//! Provenance: our own tests over our own playback card.

use super::*;

use camcraft_app::operation::SrcRef;

use crate::egui_app::playback_card::tools::{self as card_tools, CardTools, OpTool};
use crate::state::CommandKind;

const T1: &str = "T1 EM-0600-4FL";
const T2: &str = "T2 EM-0300-2FL";

/// The seeded document with a second tool and a second Contour on it.
fn two_tools() -> ShellUi {
    let mut sh = ShellUi::seeded();
    let st = &mut sh.state;
    rack(st, &["EM-0300-2FL"]);
    let contour = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == "2D Contour").expect("a 2D Contour kind");
    st.pending.push_back(CommandKind::CreateOperation {
        name: "Contour2".into(),
        tool: "EM-0300-2FL".into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(contour),
    });
    st.drain_actions();
    sh
}

/// Contour1, Contour2, Contour1: one second of cut each.
fn job() -> Script {
    let seg = |op: usize| camcraft_app::sim::Seg {
        from: Point3::new(0.0, 0.0, 5.0),
        to: Point3::new(0.0, 0.0, -5.0),
        arc: None,
        secs: 1.0,
        dwell: 0.0,
        feed: Some(300.0),
        op,
        abc: ([0.0; 3], [0.0; 3]),
        pl: 1.0,
        rl: 0.0,
        rot: None,
        work: None,
    };
    let mut sc = Script { ops: vec!["Contour1".into(), "Contour2".into(), "Contour1".into()], ..Default::default() };
    sc.segs = vec![seg(0), seg(1), seg(2)];
    sc.cum = vec![1.0, 2.0, 3.0];
    sc.total = 3.0;
    sc
}

/// Keep the script of the test after a command bumps the document.
fn keep_job(st: &mut crate::state::State) {
    st.sim_script_cache = Some((st.doc_version, std::sync::Arc::new(job())));
}

/// The whole card on the two-tool job at the playhead `t`.
fn card(t: f64) -> Harness<'static, ShellUi> {
    let mut sh = two_tools();
    sh.state.sim = Some(Sim { t, playing: false, speed: 4.0 });
    keep_job(&mut sh.state);
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 140.0)).build_ui_state(
        move |ui, sh: &mut ShellUi| {
            let card = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(1400.0, 90.0));
            let sc = crate::egui_app::shell::cached_script(&mut sh.state);
            let _ = playback_card::draw(ui, &mut sh.state, card, &sc);
        },
        sh,
    );
    h.run_steps(3);
    h
}

fn desc(h: &Harness<'static, ShellUi>, nth: usize, name: &str) -> String {
    let all: Vec<_> = h.query_all_by_role_and_label(Role::Button, name).collect();
    all.get(nth).and_then(|n| n.accesskit_node().description().map(|d| d.to_string())).unwrap_or_default()
}

#[test]
fn the_card_names_the_tool_of_each_segment_and_of_each_change() {
    let mut h = card(1.5);
    assert!(
        h.query_by_label_contains(&format!("Contour2 \u{b7} {T2} \u{b7} F ")).is_some(),
        "the place line names the tool that cuts in Contour2"
    );
    assert_eq!(desc(&h, 0, "Contour1"), format!("Go to the start of Contour1 ({T1})"), "the first segment's tip");
    assert_eq!(desc(&h, 0, "Contour2"), format!("Go to the start of Contour2 ({T2})"), "the second segment's tip");
    assert_eq!(desc(&h, 1, "Contour1"), format!("Go to the start of Contour1 ({T1})"), "the third segment's tip");
    assert_eq!(h.query_all_by_label(&format!("Tool change to {T1}")).count(), 2, "T1 is loaded at the start and again for the third run");
    assert_eq!(h.query_all_by_label(&format!("Tool change to {T2}")).count(), 1, "one change to T2");
    h.state_mut().state.sim = Some(Sim { t: 2.5, playing: false, speed: 4.0 });
    h.run_steps(3);
    assert!(h.query_by_label_contains(&format!("Contour1 \u{b7} {T1} \u{b7} F ")).is_some(), "T1 cuts again after the change back");
}

#[test]
fn a_renumbered_tool_reads_its_new_number_and_a_still_frame_reads_nothing() {
    let mut h = card(1.5);
    let built = h.state().state.sim_readout_cache.tools.built;
    let marks = card_tools::mark_builds();
    h.run_steps(5);
    assert_eq!(h.state().state.sim_readout_cache.tools.built, built, "a still frame reads no tool again");
    assert_eq!(card_tools::mark_builds(), marks, "a still frame builds no change list and no label");
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SetToolNumber { name: "EM-0300-2FL".into(), number: Some(7) });
    st.drain_actions();
    keep_job(st);
    h.run_steps(3);
    assert_eq!(h.state().state.sim_readout_cache.tools.built, built + 1, "a new script reads the tools one time");
    assert_eq!(card_tools::mark_builds(), marks + 1, "a new script builds the marks one time");
    assert_eq!(h.query_all_by_label("Tool change to T7 EM-0300-2FL").count(), 1, "the mark reads the new number");
    assert!(h.query_by_label_contains("Contour2 \u{b7} T7 EM-0300-2FL \u{b7} ").is_some(), "the place line reads the new number");
}

fn tool(n: Option<u32>, name: &str) -> Option<OpTool> {
    Some(OpTool { number: n, name: name.into() })
}

#[test]
fn a_change_is_a_new_tool_and_an_operation_with_no_tool_changes_nothing() {
    let sc = three();
    let starts = OpStarts::of(&sc);
    let same = [tool(Some(1), "A"), tool(Some(1), "A"), tool(Some(2), "B")];
    let at: Vec<(f64, String)> = card_tools::changes(&sc, &starts, &same).iter().map(|c| (c.at, c.tool.label())).collect();
    let s = starts.as_slice();
    assert_eq!(at, vec![(s[0].1, "T1 A".to_owned()), (s[2].1, "T2 B".to_owned())], "the same tool twice is one load");
    let gap = [tool(Some(1), "A"), None, tool(Some(1), "A")];
    assert_eq!(card_tools::changes(&sc, &starts, &gap).len(), 1, "an operation with no tool is no change");
    assert!(card_tools::changes(&sc, &starts, &[]).is_empty(), "no tools, no marks");
    assert_eq!(tool(None, "A").map(|t| t.label()), Some("T? A".to_owned()), "a tool with no number says so");
    let place = "Face1 \u{b7} F 600 mm/min".to_owned();
    assert_eq!(card_tools::place(&sc, 0.5, place.clone(), &[]), place, "no tool known: the place stays");
}

struct Marks {
    sim: Sim,
    sc: Script,
    starts: OpStarts,
    tools: CardTools,
}

#[test]
fn a_press_on_a_change_mark_still_moves_the_playhead() {
    let sc = three();
    let starts = OpStarts::of(&sc);
    let tools = CardTools::new(&sc, &starts, vec![tool(Some(1), "A"), tool(Some(2), "B"), tool(Some(2), "B")]);
    let mut h = Harness::builder().with_size(Vec2::new(600.0, 60.0)).build_ui_state(
        |ui, m: &mut Marks| {
            let pal = crate::egui_app::theme::current();
            let bar = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(560.0, 6.0));
            let names = egui::Rect::from_min_size(egui::pos2(20.0, 32.0), Vec2::new(560.0, 16.0));
            timeline::draw(ui, Rows { bar, names, show_names: true, tools: &m.tools }, &mut m.sim, &m.sc, &m.starts, false, &pal);
        },
        Marks { sim: Sim { t: 0.0, playing: false, speed: 1.0 }, sc, starts, tools },
    );
    h.run();
    h.get_by_label("Tool change to T2 B").click();
    h.run();
    let at = h.state().starts.as_slice()[1].1;
    let total = h.state().sc.total;
    assert!((h.state().sim.t - at).abs() < total * 0.01, "the bar under the mark takes the press: {} vs {at}", h.state().sim.t);
}
