//! #5506: the Simulate playback card, read back through AccessKit: one
//! timeline segment for each operation in program order, a click on a
//! segment's name and a press on the bar that move the playhead, the
//! clock, the Issues card folded to its pill on the Simulate tab, the card
//! under the view (the old top bar gone), the run's lines kept above the
//! view, and the card at 1366 x 768 and 1024 x 640 in both themes.
//! Behaviour and coarse layout only: labels, roles, enabled state and
//! rects, no pixels.
//! Gate map: covers ui::egui_app::playback_card (draw, split, timeline,
//! glyphs) and ui::egui_app::workspace (the Simulate fold).
//! Provenance: our own tests over our own playback card.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::geometry::Point3;
use camcraft_app::sim::{OpStarts, Script, Traverse, script};

use crate::egui_app::playback_card::timeline::{self, Rows, SCRUB_NAME};
use crate::egui_app::playback_card::{self, PLAY, SPEED_NAME, STOP, speed_text};
use crate::egui_app::sim_steps::{NEXT_OP, PREV_OP};
use crate::ribbon_tabs::WorkTab;
use crate::state::Sim;

mod bare;
mod hover;
mod keys;
mod readout;
mod reveal_order;
mod tools;
mod uncut;

const OPS: [&str; 3] = ["Face1", "Contour2", "Pocket3"];

fn path(x: f64, long: f64) -> Toolpath {
    let p = Point3::new;
    let mut t = Toolpath::default();
    t.moves.push(Move::new(MoveKind::Rapid, p(x, 0.0, 10.0), p(x, 0.0, 5.0), None));
    t.moves.push(Move::new(MoveKind::Plunge, p(x, 0.0, 5.0), p(x, 0.0, 0.0), Some(300.0)));
    t.moves.push(Move::new(MoveKind::Feed, p(x, 0.0, 0.0), p(x + long, 0.0, 0.0), Some(600.0)));
    t
}

/// Three operations of different lengths, in program order.
fn three() -> Script {
    let (a, b, c) = (path(0.0, 20.0), path(40.0, 80.0), path(140.0, 40.0));
    script([(OPS[0], &a), (OPS[1], &b), (OPS[2], &c)], &Traverse::default())
}

struct Line {
    sim: Sim,
    sc: Script,
    starts: OpStarts,
}

/// The timeline alone, on a 600-point strip.
fn line(t: f64) -> Harness<'static, Line> {
    let sc = three();
    let starts = OpStarts::of(&sc);
    Harness::builder().with_size(Vec2::new(600.0, 60.0)).build_ui_state(
        |ui, l: &mut Line| {
            let pal = crate::egui_app::theme::current();
            let bar = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(560.0, 6.0));
            let names = egui::Rect::from_min_size(egui::pos2(20.0, 32.0), Vec2::new(560.0, 16.0));
            timeline::draw(ui, Rows { bar, names, show_names: true, tools: &crate::egui_app::playback_card::tools::NO_TOOLS }, &mut l.sim, &l.sc, &l.starts, false, &pal);
        },
        Line { sim: Sim { t, playing: true, speed: 1.0 }, sc, starts },
    )
}

#[test]
fn the_timeline_has_one_segment_for_each_operation_in_order() {
    let sc = three();
    let starts = OpStarts::of(&sc);
    let names: Vec<&str> = timeline::spans(&sc, &starts).map(|s| s.name).collect();
    assert_eq!(names, OPS, "one span for each operation, in program order");
    let spans: Vec<_> = timeline::spans(&sc, &starts).collect();
    assert!((spans[2].end - sc.total).abs() < 1e-9, "the last span ends at the program's end");
    for w in spans.windows(2) {
        assert!((w[0].end - w[1].start).abs() < 1e-9, "the spans meet: {w:?}");
    }
    let mut h = line(0.0);
    h.run();
    let mut last = f32::MIN;
    for op in OPS {
        let seg = h.get_by_role_and_label(Role::Button, op).rect();
        assert!(seg.left() > last, "{op} lies right of the operation before it");
        last = seg.left();
    }
    // The widths follow the times: Contour2 runs longest.
    let w = |op: &str| h.get_by_role_and_label(Role::Button, op).rect().width();
    assert!(w(OPS[1]) > w(OPS[0]) && w(OPS[1]) > w(OPS[2]), "a segment is as wide as its share of the time");
}

#[test]
fn a_click_on_a_segment_moves_the_playback_to_its_start() {
    let mut h = line(0.0);
    h.run();
    h.get_by_role_and_label(Role::Button, OPS[1]).click();
    h.run();
    let starts = OpStarts::of(&h.state().sc);
    let sim = h.state().sim;
    assert!((sim.t - starts.as_slice()[1].1).abs() < 1e-9, "the playhead is at Contour2's start, got {}", sim.t);
    assert!(!sim.playing, "the playback pauses there, as an op step does");
    let desc = h.get_by_role_and_label(Role::Button, OPS[2]).accesskit_node().description().map(|d| d.to_string()).unwrap_or_default();
    assert_eq!(desc, timeline::segment_tip(OPS[2]), "the AccessKit description says what a click does");
}

#[test]
fn a_press_on_the_bar_moves_the_playback_to_that_time() {
    let mut h = line(0.0);
    h.run();
    let bar = h.get_by_role_and_label(Role::Slider, SCRUB_NAME);
    let r = bar.rect();
    bar.click();
    h.run();
    let total = h.state().sc.total;
    let want = timeline::t_of(r.center().x, total, 20.0, 560.0);
    assert!((h.state().sim.t - want).abs() < total * 0.01, "the playhead goes to the time under the pointer");
    assert!(h.state().sim.t > 0.0);
}

#[test]
fn the_time_reads_as_a_clock_and_the_speed_as_a_factor() {
    assert_eq!(timeline::time_text(82.4, 279.9), "01:22 / 04:39");
    assert_eq!(timeline::clock(3723.0), "1:02:03");
    assert_eq!(timeline::clock(f64::NAN), "00:00");
    assert_eq!(timeline::clock(-5.0), "00:00");
    assert_eq!(speed_text(4.0), "4\u{d7}");
    assert_eq!(timeline::t_of(50.0, 100.0, 0.0, 0.0), 0.0, "a bar with no width gives the start");
    assert_eq!(timeline::x_of(f64::NAN, 100.0, 10.0, 50.0), 10.0);
}

fn armed(size: Vec2) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.sim = Some(Sim { t: 0.0, playing: false, speed: 4.0 });
    h.run_steps(3);
    h
}

fn view_of(h: &Harness<'static, ShellUi>) -> egui::Rect {
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
}

#[test]
fn the_old_top_transport_is_gone() {
    let h = armed(Vec2::new(1280.0, 720.0));
    let view = view_of(&h);
    for (role, name) in [(Role::Button, PLAY), (Role::Button, PREV_OP), (Role::Button, NEXT_OP), (Role::Button, STOP), (Role::Slider, SCRUB_NAME), (Role::ComboBox, SPEED_NAME)] {
        let n = h.query_all_by_role_and_label(role, name).count();
        assert_eq!(n, 1, "the shell has one {role:?} named {name:?}");
        let r = h.get_by_role_and_label(role, name).rect();
        assert!(r.top() >= view.bottom(), "{name} {r:?} is on the card under the view {view:?}, not over it");
    }
}

#[test]
fn the_issues_card_is_a_pill_on_the_simulate_tab() {
    let mut h = armed(Vec2::new(1366.0, 768.0));
    h.state_mut().dock.unfold(&Tab::Issues);
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Issues), "the Issues card is open on the Setup tab");
    panes::select_tab(&mut h.state_mut().state, WorkTab::Simulate);
    h.run_steps(3);
    assert!(h.state().dock.is_folded(&Tab::Issues), "the Simulate tab folds the Issues card to its pill");
    let pill = super::issues_card::pill::issues_pill(&h).expect("the Issues pill");
    let play = h.get_by_role_and_label(Role::Button, PLAY).rect();
    assert!(pill.bottom() <= play.top(), "the Issues pill {pill:?} stands over the playback card");
    // #5953: the kit's pill is taller than the old one; it stands in the view, clear of the card.
    let view = view_of(&h);
    assert!(view.contains_rect(pill), "the Issues pill {pill:?} stands in the view {view:?}");
    assert!(pill.height() > 30.0, "the kit's pill, as tall as it draws: {pill:?}");
    // Only on the switch: the pill opens the card on the Simulate tab too.
    h.state_mut().dock.unfold(&Tab::Issues);
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Issues), "a click on the pill brings the card back");
}

/// The run's lines (here the hidden-stock note) stay in their strip at the
/// top: the card never covers what the simulation says.
#[test]
fn the_lines_about_the_run_stay_over_the_view() {
    let mut h = armed(Vec2::new(1280.0, 720.0));
    h.get_by_label("Hide Stock").click();
    h.run_steps(2);
    let note = h.get_by_label(crate::play_precalc::STOCK_HIDDEN_NOTE).rect();
    let view = view_of(&h);
    assert!(note.bottom() <= view.top(), "the note {note:?} is over the view {view:?}");
}

/// The rects of every line about the run that is on screen: the hidden-stock
/// note, the early stop, the calculation row with its Cancel, and the Deviate
/// verdict bar (readout and buttons).
fn strips(h: &Harness<'static, ShellUi>) -> Vec<(&'static str, egui::Rect)> {
    let mut out = Vec::new();
    let mut add = |what: &'static str, r: Option<egui::Rect>| out.extend(r.map(|r| (what, r)));
    add("hidden-stock note", h.query_by_label(crate::play_precalc::STOCK_HIDDEN_NOTE).map(|n| n.rect()));
    add("early stop", h.query_by_label_contains("Stock simulation stops before").map(|n| n.rect()));
    add("calculation row", h.query_by_label_contains("Calculating the stock removal").map(|n| n.rect()));
    add("Cancel", h.query_by_label(crate::play_precalc::CANCEL).map(|n| n.rect()));
    // The status line says the same sentence at the bottom: the verdict bar is the topmost.
    let bar = h.query_all_by_label_contains("deviate:").map(|n| n.rect()).min_by(|a, b| a.top().total_cmp(&b.top()));
    add("Deviate readout", bar);
    add("Export STL", h.query_by_role_and_label(Role::Button, "Export STL").map(|n| n.rect()));
    out
}

/// The card's own controls on screen.
fn card_controls(h: &Harness<'static, ShellUi>) -> Vec<egui::Rect> {
    [PREV_OP, PLAY, NEXT_OP, STOP]
        .iter()
        .filter_map(|n| h.query_by_role_and_label(Role::Button, n).map(|x| x.rect()))
        .chain(h.query_by_role_and_label(Role::Slider, SCRUB_NAME).map(|x| x.rect()))
        .collect()
}

/// Prime Directive: in a short window the card never paints over a line
/// about the run. The hidden-stock note, the Deviate verdict bar and (while it
/// runs) the calculation row with Cancel and the early-stop line keep their
/// strips, fully inside the window; the card either sits clear below them
/// or is not drawn at all.
#[test]
fn a_short_window_never_puts_the_card_over_a_finding() {
    for height in [768.0, 320.0, 260.0] {
        let size = Vec2::new(1024.0, height);
        let mut h = armed(size);
        let name = camcraft_app::setup::stock_entity_name(&h.state().state.world, camcraft_app::setup::active(&h.state().state.world).as_deref());
        h.state_mut().state.hidden_stocks.push(name);
        crate::actions::toggle_deviate(&mut h.state_mut().state);
        assert!(h.state().state.program_sim.is_some(), "the seed judges: {}", h.state().state.status);
        crate::actions::ensure_field_view(&mut h.state_mut().state);
        h.run_steps(3);
        let strips = strips(&h);
        let kinds: Vec<&str> = strips.iter().map(|(k, _)| *k).collect();
        for want in ["hidden-stock note", "Deviate readout", "Export STL"] {
            assert!(kinds.contains(&want), "{size:?}: {want} is on screen: {kinds:?}");
        }
        let controls = card_controls(&h);
        for (what, s) in &strips {
            assert!(s.top() >= 0.0 && s.bottom() <= size.y && s.right() <= size.x, "{size:?}: {what} {s:?} is fully inside the window");
            for c in &controls {
                assert!(!s.intersects(*c), "{size:?}: the card's control {c:?} is over {what} {s:?}");
            }
        }
        if height >= 600.0 {
            assert!(!controls.is_empty(), "{size:?}: a tall window has its card");
        }
        let view = view_of(&h);
        if h.query_by_role_and_label(Role::Button, PREV_OP).is_some() {
            for c in &controls {
                assert!(c.top() >= view.bottom() && c.bottom() <= size.y, "{size:?}: the card's control {c:?} is under the view {view:?}, inside the window");
            }
        }
    }
}

/// The split alone, at every room height: a card is either clear of the room's
/// top (and the view over it keeps its minimum) or not given at all.
#[test]
fn the_card_is_cut_from_the_room_and_never_rises_over_its_top() {
    use crate::egui_app::playback_card::{PILL_GAP, PILL_INSET};
    let (h, min_view) = (90.0_f32, 56.0_f32);
    let mut seen_card = false;
    let mut height = 0.0_f32;
    while height <= 500.0 {
        let room = egui::Rect::from_min_size(egui::pos2(10.0, 120.0), Vec2::new(900.0, height));
        let (view, card) = playback_card::fit(room, h, min_view);
        assert_eq!(view.top(), room.top(), "{height}: the view starts at the room's top");
        match card {
            Some(card) => {
                seen_card = true;
                assert!(card.top() >= room.top() + min_view + PILL_GAP - 0.01, "{height}: the card {card:?} leaves the view its minimum");
                assert!(card.bottom() <= room.bottom() - PILL_INSET + 0.01 && (card.height() - h).abs() < 0.01, "{height}: the card keeps its height");
                assert!(view.bottom() <= card.top() - PILL_GAP + 0.01 && view.height() >= min_view - 0.01, "{height}: the view {view:?} is over the card");
            }
            None => {
                assert!(!seen_card, "{height}: a taller room does not lose the card");
                assert_eq!(view, room, "{height}: no card, the view takes the room");
            }
        }
        height += 7.0;
    }
    assert!(seen_card, "a tall room has the card");
    // Never an inverted card in a room too narrow for the insets.
    let narrow = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(10.0, 400.0));
    assert!(playback_card::fit(narrow, h, min_view).1.is_none(), "a room narrower than the insets has no card");
}

#[test]
fn layout_playback_card_fits_at_both_sizes_and_themes() {
    let _g = snapshot_guard();
    for size in [Vec2::new(1366.0, 768.0), Vec2::new(1024.0, 640.0)] {
        for theme in [ThemeRef::Dark, ThemeRef::Named("light".to_owned())] {
            let mut h = armed(size);
            theme_set(&mut h.state_mut().state.session_prefs, &theme);
            h.run_steps(3);
            let laid = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assert_card_fits(&h, size)));
            theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
            h.run_steps(1);
            if let Err(e) = laid {
                std::panic::resume_unwind(e);
            }
        }
    }
}

fn assert_card_fits(h: &Harness<'static, ShellUi>, size: Vec2) {
    let view = view_of(h);
    assert!(view.height() > size.y / 3.0, "{size:?}: the view keeps most of its room: {view:?}");
    let parts: Vec<egui::Rect> = [PREV_OP, PLAY, NEXT_OP, STOP]
        .iter()
        .map(|n| h.get_by_role_and_label(Role::Button, n).rect())
        .chain([h.get_by_role_and_label(Role::Slider, SCRUB_NAME).rect(), h.get_by_role_and_label(Role::ComboBox, SPEED_NAME).rect()])
        .collect();
    for r in &parts {
        assert!(r.right() <= size.x && r.bottom() <= size.y && r.top() >= view.bottom(), "{size:?}: {r:?} fits under the view");
    }
    for (i, a) in parts.iter().enumerate() {
        for b in &parts[i + 1..] {
            assert!(!a.shrink(1.0).intersects(b.shrink(1.0)), "{size:?}: {a:?} and {b:?} overlap");
        }
    }
}

/// The card alone at a given width: the room it is drawn in, not the
/// window.
fn card_at(width: f32) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::seeded();
    sh.state.sim = Some(Sim { t: 0.0, playing: false, speed: 4.0 });
    let mut h = Harness::builder().with_size(Vec2::new(width + 40.0, 140.0)).build_ui_state(
        move |ui, sh: &mut ShellUi| {
            let card = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(width, 90.0));
            let sc = crate::egui_app::shell::cached_script(&mut sh.state);
            let _ = playback_card::draw(ui, &mut sh.state, card, &sc);
        },
        sh,
    );
    h.run_steps(3);
    h
}

/// The tiers are in one place: the speed box goes first, then the names,
/// then the timeline itself (said in words), and the clock last.
#[test]
fn a_narrow_card_drops_the_speed_then_the_names_then_the_timeline() {
    let ch = 28.0;
    let p = playback_card::parts_for(ch * 7.0, ch * 8.0, ch);
    assert!(p.speed && p.names && p.bar && p.time, "room for everything");
    let p = playback_card::parts_for(ch * 5.0, ch * 7.0, ch);
    assert!(!p.speed && p.names && p.bar, "the speed box goes first");
    let p = playback_card::parts_for(ch * 3.0, ch * 4.0, ch);
    assert!(!p.speed && !p.names && p.bar, "then the names, the bar stays");
    let p = playback_card::parts_for(ch, ch * 2.0, ch);
    assert!(!p.bar && p.time, "then the timeline, the clock stays");
    let p = playback_card::parts_for(-ch, -ch, ch);
    assert!(!p.bar && !p.time, "the clock is the last to go");
}

/// At each width the controls stay inside the card, never overlap, and the
/// timeline is either drawn with a usable width or refused by name: a
/// click can never land on an inverted bar and seek to the start.
#[test]
fn a_card_at_a_narrow_width_keeps_its_controls_apart() {
    let (mut saw_all, mut saw_no_speed, mut saw_no_names, mut saw_no_bar) = (false, false, false, false);
    let mut width = 1000.0_f32;
    while width >= 200.0 {
        let h = card_at(width);
        let card = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(width, 90.0));
        let mut parts: Vec<egui::Rect> =
            [PREV_OP, PLAY, NEXT_OP, STOP].iter().map(|n| h.get_by_role_and_label(Role::Button, n).rect()).collect();
        let speed = h.query_by_role_and_label(Role::ComboBox, SPEED_NAME).map(|n| n.rect());
        let bar = h.query_by_role_and_label(Role::Slider, SCRUB_NAME).map(|n| n.rect());
        let names = h.query_by_role_and_label(Role::Button, "Contour1").is_some();
        parts.extend(speed);
        parts.extend(bar);
        for r in &parts {
            assert!(card.expand(1.0).contains_rect(*r), "{width}: {r:?} is inside the card {card:?}");
        }
        for (i, a) in parts.iter().enumerate() {
            for b in &parts[i + 1..] {
                assert!(!a.shrink(1.0).intersects(b.shrink(1.0)), "{width}: {a:?} and {b:?} overlap");
            }
        }
        match bar {
            Some(r) => assert!(r.width() >= 28.0, "{width}: a drawn timeline has a usable width: {r:?}"),
            None => assert!(h.query_by_label("too narrow for the timeline").is_some(), "{width}: the missing timeline is said"),
        }
        assert!(names <= bar.is_some(), "{width}: names only under a timeline");
        saw_all |= speed.is_some() && names;
        saw_no_speed |= speed.is_none() && names;
        saw_no_names |= speed.is_none() && bar.is_some() && !names;
        saw_no_bar |= bar.is_none();
        width -= 10.0;
    }
    assert!(saw_all && saw_no_speed && saw_no_names && saw_no_bar, "the sweep reached every tier");
}
