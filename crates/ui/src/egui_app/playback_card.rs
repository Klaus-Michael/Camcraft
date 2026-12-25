//! The Simulate playback card (#5506, UI revD slice 12a): the transport at
//! the bottom of the view, as in the revD Simulate mockup. From left to
//! right: back, play or pause, forward; the place (operation and move)
//! over a timeline with one named segment for each operation; the time
//! over the program's length; the speed; and Stop, which leaves the
//! simulation. It replaces the thin bar at the top of the view.
//! Only the controls moved: the playhead (`state::Sim`), its clock
//! (`play_precalc::advance_playhead`), the op steps (`sim_steps`) and the
//! stock removal are the ones the bar drove. The lines about the run (a
//! truncated timeline (#5741), a hidden stock, an uncut stock (#8226, also
//! in short words on the card), an early stop, the calculation before
//! playback) and the Deviate verdict stay in their strips at the top of the view, so the
//! card never covers a finding. The playhead is immediate-mode view
//! state (AGENTS.md), never a command.
//! Provenance: our own card, laid out from the revD mockups of 2026-11-29;
//! no HSMWorks material involved.

pub(crate) mod glyphs;
pub(crate) mod hover;
pub(crate) mod timeline;
pub(crate) mod tools;

use egui::{Align, FontId, Layout, Rect, RichText, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use camcraft_app::sim::Script;

use crate::state::{Sim, State};

use super::shell::sim_place;
use super::sim_steps::{cached_op_starts, op_step};
use super::theme::{self, Tokens};
use glyphs::Glyph;
use timeline::Rows;

/// The space between the card and the room's edge, and between the card and
/// the view (they were the kit pill's, #5230; #5953 moved them here).
pub(crate) const PILL_INSET: f32 = 8.0;
pub(crate) const PILL_GAP: f32 = 6.0;

/// The button words, which are also their AccessKit names.
pub(crate) const PLAY: &str = "Play";
pub(crate) const PAUSE: &str = "Pause";
pub(crate) const STOP: &str = "Stop";
/// The speed box's AccessKit name: it has no visible label (#1119).
pub(crate) const SPEED_NAME: &str = "Playback speed";
/// The speeds of the box: real programs run minutes.
const SPEEDS: [f64; 4] = [1.0, 2.0, 4.0, 8.0];
/// The bar's thickness, as a share of the control height.
const BAR_SHARE: f32 = 0.3;
/// The speed box's width, as a share over the control height.
const SPEED_SHARE: f32 = 2.6;
/// The narrowest middle column that still shows the timeline with its
/// operation names, as a share of the control height. Narrower: the speed
/// box goes first, then the names; under `BAR_ONLY_SHARE` the timeline
/// goes and the place line says so (never a bar that seeks to the start).
const NAMES_SHARE: f32 = 6.0;
const BAR_ONLY_SHARE: f32 = 2.5;
/// The least view that the card may leave, as a share of the control height.
const MIN_VIEW_SHARE: f32 = 2.0;
const TOO_NARROW: &str = "too narrow for the timeline";

/// What the card shows at its width: the speed box, the names under the
/// timeline, the timeline itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Parts {
    pub speed: bool,
    pub time: bool,
    pub names: bool,
    pub bar: bool,
}

/// The parts that fit: from the middle column's width with the speed box
/// (`full`) and without it (`slim`). The clock is the last thing to go,
/// only when even Stop and the clock would run into the step buttons.
/// Pure, so the tiers are testable.
pub(crate) fn parts_for(full: f32, slim: f32, control_h: f32) -> Parts {
    let (names_min, bar_min) = (control_h * NAMES_SHARE, control_h * BAR_ONLY_SHARE);
    let time = slim >= 0.0;
    if full >= names_min {
        Parts { speed: true, time, names: true, bar: true }
    } else if slim >= names_min {
        Parts { speed: false, time, names: true, bar: true }
    } else if slim >= bar_min {
        Parts { speed: false, time, names: false, bar: true }
    } else {
        Parts { speed: false, time, names: false, bar: false }
    }
}

/// The card's inner parts, measured once for each frame.
struct Measure {
    pad: f32,
    place_h: f32,
    names_h: f32,
    bar_h: f32,
}

impl Measure {
    fn of(ui: &Ui, pal: &Tokens) -> Self {
        let line = |size: f32| ui.painter().layout_no_wrap("Ag".to_owned(), FontId::proportional(size), pal.text).size().y;
        Self { pad: pal.window_margin, place_h: 2.0 * line(pal.font_row), names_h: line(pal.font_caption), bar_h: pal.control_height * BAR_SHARE }
    }

    /// The room over the bar (the playhead's knob) and under it.
    fn gaps(&self, pal: &Tokens) -> (f32, f32) {
        (self.bar_h * 2.0, self.bar_h + pal.item_spacing_y)
    }

    fn content_h(&self, pal: &Tokens) -> f32 {
        let (over, under) = self.gaps(pal);
        self.place_h + over + self.bar_h + under + self.names_h
    }

    fn card_h(&self, pal: &Tokens) -> f32 {
        2.0 * self.pad + self.content_h(pal).max(glyphs::edge(pal, true))
    }
}

/// The view and the card in the view's room: the card along the bottom,
/// inset like the pills, the view over it. The room is what is left below
/// the strips of the run (hidden stock, early stop, the calculation, the
/// Deviate verdict), so the card is cut from the room and never from the
/// window: it never rises over a strip. While the simulation runs, the
/// card gets its whole height. A room too short for the card and a usable
/// view gets no card (`None`), and the view takes the room: the strips
/// are never the part that gives way.
#[must_use]
pub(crate) fn split(ui: &Ui, room: Rect) -> (Rect, Option<Rect>) {
    let pal = theme::current();
    let h = Measure::of(ui, &pal).card_h(&pal);
    fit(room, h, pal.control_height * MIN_VIEW_SHARE)
}

/// `split` for a card of height `h` and a view of at least `min_view`.
/// Pure, so the short rooms are testable.
#[must_use]
pub(crate) fn fit(room: Rect, h: f32, min_view: f32) -> (Rect, Option<Rect>) {
    let bottom = room.bottom() - PILL_INSET;
    let top = bottom - h;
    let fits = room.width() > 2.0 * PILL_INSET && top - PILL_GAP - room.top() >= min_view;
    if !fits {
        return (room, None);
    }
    let card = Rect::from_min_max(pos2(room.left() + PILL_INSET, top), pos2(room.right() - PILL_INSET, bottom));
    (room.with_max_y(top - PILL_GAP), Some(card))
}

/// The speed as the box shows it: "4×".
#[must_use]
pub(crate) fn speed_text(speed: f64) -> String {
    format!("{speed:.0}\u{d7}")
}

/// Draw the card in `card` and apply its controls to the playhead.
/// `sc` is the frame's script. Returns true when Stop was pressed: the shell then leaves the
/// simulation.
pub(crate) fn draw(ui: &mut Ui, state: &mut State, card: Rect, sc: &std::sync::Arc<Script>) -> bool {
    let _s = crate::frame_cost::span("ui/viewport.playback_card");
    let pal = theme::current();
    let starts = cached_op_starts(state);
    let unit = camcraft_app::units::of(&state.world);
    let held = crate::play_precalc::holds_playhead(state);
    // #6372: the Fixture verdict is one stored word of the Checks cache; the
    // rest of the readout is cached in `sim_readout` (nothing is cloned).
    let fixture = if sc.is_empty() { None } else { state.fixture_read() };
    let covered = state.checks_cache.cover.clone();
    let op_tools = state.sim_readout_cache.tools.of(&state.world, sc, &starts);
    let uncut = crate::play_precalc::uncut_stock_words(state);
    let Some(sim) = state.sim.as_mut() else { return false };
    let m = Measure::of(ui, &pal);
    paint_card(ui, card, &pal);
    let inner = card.shrink(m.pad);
    let total = sc.total.max(0.0);
    // Left: back, play or pause, forward.
    let (small, big) = (glyphs::edge(&pal, false), glyphs::edge(&pal, true));
    let left_w = 2.0 * small + big + 2.0 * pal.item_spacing_x;
    let left = inner.with_max_x(inner.left() + left_w);
    ui.scope_builder(UiBuilder::new().max_rect(left).layout(Layout::left_to_right(Align::Center)), |ui| {
        op_step(ui, sim, sc, &starts, held, false);
        play_button(ui, sim, total);
        op_step(ui, sim, sc, &starts, held, true);
    });
    // Right: Stop, the speed, the time (laid out from the right edge).
    let time = timeline::time_text(sim.t, total);
    // The widest clock (the playhead at the end), so the columns do not
    // shift as the digits tick; the current text if it is wider still.
    let clock_w = |text: String| ui.painter().layout_no_wrap(text, FontId::proportional(pal.font_row), pal.text).size().x;
    let time_w = clock_w(time.clone()).max(clock_w(timeline::time_text(total, total)));
    let speed_w = pal.control_height * SPEED_SHARE;
    // Stop, the speed and the time are three widgets: two gaps. The
    // middle column is what is left between the groups.
    let gap = pal.item_spacing_x;
    let right_full = small + speed_w + time_w + 2.0 * gap;
    let right_slim = small + time_w + gap;
    let middle_w = |right_w: f32| inner.width() - left_w - right_w - 2.0 * m.pad;
    let parts = parts_for(middle_w(right_full), middle_w(right_slim), pal.control_height);
    let right_w = if parts.speed {
        right_full
    } else if parts.time {
        right_slim
    } else {
        small
    };
    let right = inner.with_min_x(inner.right() - right_w);
    let mut stop = false;
    ui.scope_builder(UiBuilder::new().max_rect(right).layout(Layout::right_to_left(Align::Center)), |ui| {
        stop = glyphs::button(ui, Glyph::Stop, STOP, "Leave simulation", true, false).clicked();
        if parts.speed {
            speed_box(ui, sim, speed_w);
        }
        if parts.time {
            ui.label(RichText::new(time).size(pal.font_row).color(pal.text));
        }
    });
    // Middle: the place over the timeline and the operation names.
    let middle = Rect::from_min_max(pos2(left.right() + m.pad, inner.top()), pos2(right.left() - m.pad, inner.bottom()));
    let top = middle.center().y - m.content_h(&pal) / 2.0;
    let (over, under) = m.gaps(&pal);
    let place = Rect::from_min_size(pos2(middle.left(), top), vec2(middle.width().max(0.0), m.place_h));
    let bar = Rect::from_min_size(pos2(middle.left(), place.bottom() + over), vec2(middle.width().max(0.0), m.bar_h));
    let names = Rect::from_min_size(pos2(middle.left(), bar.bottom() + under), vec2(middle.width().max(0.0), m.names_h));
    // #6372: the second line of the place: tip Z, work offset, deepest cut and fixture verdict.
    let mut readout = String::new();
    let text = if total > 0.0 && !parts.bar {
        TOO_NARROW.to_owned()
    } else if total > 0.0 {
        timeline::draw(ui, Rows { bar, names, show_names: parts.names, tools: &op_tools }, sim, sc, &starts, held, &pal);
        readout = crate::sim_readout::line(&mut state.sim_readout_cache, &state.world, sc, sim.t, unit, fixture);
        let place = tools::place(sc, sim.t, sim_place(sc, sim.t, unit), &op_tools.tools);
        // #8304: with more setups the card names the one that plays.
        crate::play_setup::playing(state).map_or(place.clone(), |(_, of)| format!("{of} \u{b7} {place}"))
    } else if sc.truncated {
        // #5741: one message - the strip at the top of the view says it
        // on its own line (`play_precalc::TRUNCATED_NOTE`).
        String::new()
    } else {
        "nothing to run".to_owned()
    };
    // #8226: on the place line, so the readout keeps its Fixture verdict in sight.
    let text = match uncut {
        Some(words) if text.is_empty() => words.to_owned(),
        Some(words) => format!("{text} \u{b7} {words}"),
        None => text,
    };
    ui.scope_builder(UiBuilder::new().max_rect(place).layout(Layout::top_down(Align::Min)), |ui| {
        ui.add(egui::Label::new(RichText::new(text).size(pal.font_row).color(pal.text)).truncate());
        if !readout.is_empty() {
            // The whole line is the hover, so a narrow card loses nothing.
            let r = ui.add(egui::Label::new(RichText::new(readout.as_str()).size(pal.font_row).color(pal.text_dim)).truncate());
            r.on_hover_ui(|ui| {
                ui.label(readout.as_str());
                if fixture.is_some() {
                    ui.label(covered.names_text());
                }
            });
        }
    });
    stop
}

/// The bare controls of a run when the room has no card (#6018): Play or
/// Pause and Stop, in a small strip at the view's bottom right. Returns true
/// when Stop was pressed: the shell then leaves the simulation.
pub(crate) fn draw_bare(ui: &mut Ui, state: &mut State, view: Rect, sc: &Script) -> bool {
    let pal = theme::current();
    let total = sc.total.max(0.0);
    let Some(sim) = state.sim.as_mut() else { return false };
    let (small, big) = (glyphs::edge(&pal, false), glyphs::edge(&pal, true));
    let width = big + small + pal.item_spacing_x + 2.0 * pal.window_margin;
    let height = big + 2.0 * pal.window_margin;
    let top = (view.bottom() - PILL_INSET - height).max(view.top());
    let left = (view.right() - PILL_INSET - width).max(view.left());
    let strip = Rect::from_min_size(pos2(left, top), vec2(width, height));
    paint_card(ui, strip, &pal);
    let mut stop = false;
    ui.scope_builder(UiBuilder::new().max_rect(strip.shrink(pal.window_margin)).layout(Layout::left_to_right(Align::Center)), |ui| {
        play_button(ui, sim, total);
        stop = glyphs::button(ui, Glyph::Stop, STOP, "Leave simulation", true, false).clicked();
    });
    stop
}

/// The card's ground: the side cards' fill, edge and shadow.
fn paint_card(ui: &Ui, card: Rect, pal: &Tokens) {
    let painter = ui.painter();
    painter.add(super::workspace::card_shadow(pal).as_shape(card, pal.radius_window));
    painter.rect_filled(card, pal.radius_window, pal.ink_alt);
    painter.rect_stroke(card, pal.radius_window, Stroke::new(1.0, pal.border), StrokeKind::Inside);
}

/// Play or Pause. Play on a finished run rewinds: the card has no
/// separate back-to-start button.
fn play_button(ui: &mut Ui, sim: &mut Sim, total: f64) {
    let (glyph, word, tip) = if sim.playing {
        (Glyph::Pause, PAUSE, "Stop the tool at the playhead")
    } else {
        (Glyph::Play, PLAY, "Start the tool at the playhead")
    };
    if glyphs::button(ui, glyph, word, tip, total > 0.0, true).clicked() {
        if total > 0.0 && !sim.playing && sim.t >= total {
            sim.t = 0.0;
            sim.playing = true;
        } else {
            sim.playing = !sim.playing;
        }
    }
}

/// The speed box: 1×, 2×, 4×, 8×.
fn speed_box(ui: &mut Ui, sim: &mut Sim, width: f32) {
    let speed = egui::ComboBox::from_id_salt("sim_speed").width(width).selected_text(speed_text(sim.speed)).show_ui(ui, |ui| {
        for sp in SPEEDS {
            ui.selectable_value(&mut sim.speed, sp, speed_text(sp));
        }
    });
    let _ = super::fields::named(speed.response, SPEED_NAME);
}

