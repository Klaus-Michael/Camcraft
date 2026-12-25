//! The playback card's timeline (#5506): one segment for each operation
//! run, in program order, each as wide as its share of the program time,
//! with the operation's name under it. A press or a drag on the bar moves
//! the playhead to the time under the pointer; a click on a name moves it
//! to that operation's start and pauses there (as the op steps do,
//! #2608). A hover names the operation and its time (`hover`, #7889).
//! The spans come from the cached operation starts
//! (`sim_steps::cached_op_starts`), so a still frame walks no segment.
//! The playhead is immediate-mode view state (AGENTS.md), never a command.
//! Provenance: our own timeline control; nothing from vendor material.

use egui::{Align2, FontId, Rect, Sense, Stroke, Ui, WidgetInfo, pos2};

use camcraft_app::sim::{OpStarts, Script};

use super::hover;
use super::tools::{self, CardTools};
use crate::egui_app::theme::Tokens;
use crate::state::Sim;

/// The bar's AccessKit name: the scrub has no visible label (#1119).
pub(crate) const SCRUB_NAME: &str = "Simulation time";

/// The longest time the clock shows: 99 h 59 min 59 s.
pub(crate) const CLOCK_MAX: f64 = 359_999.0;

/// One operation run on the timeline: its index in the script's `ops`,
/// its name and its window in program seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Span<'a> {
    pub op: usize,
    pub name: &'a str,
    pub start: f64,
    pub end: f64,
}

/// The spans of the timeline in program order. A run ends where the next
/// one starts; the last one ends at the program's end.
pub(crate) fn spans<'a>(sc: &'a Script, starts: &'a OpStarts) -> impl Iterator<Item = Span<'a>> + 'a {
    let s = starts.as_slice();
    s.iter().enumerate().map(move |(i, &(op, start))| {
        let end = s.get(i + 1).map_or(sc.total, |next| next.1);
        Span { op, name: sc.op_name(op).unwrap_or_default(), start, end: end.max(start) }
    })
}

/// The screen x of program time `t` on a bar from `left`, `width` wide.
#[must_use]
pub(crate) fn x_of(t: f64, total: f64, left: f32, width: f32) -> f32 {
    let timed = total > 0.0 && t.is_finite();
    if !timed {
        return left;
    }
    let share = (t / total).clamp(0.0, 1.0) as f32;
    left + share * width.max(0.0)
}

/// The program time under screen x: the inverse of [`x_of`], clamped to
/// the program. A bar with no width or a program with no time gives 0.
#[must_use]
pub(crate) fn t_of(x: f32, total: f64, left: f32, width: f32) -> f64 {
    let room = width > 0.0 && total > 0.0 && x.is_finite();
    if !room {
        return 0.0;
    }
    f64::from(((x - left) / width).clamp(0.0, 1.0)) * total
}

/// Seconds one arrow press moves the playhead; Shift moves ten times as far.
const KEY_STEP: f64 = 1.0;

/// The playhead step (seconds, signed) of the arrow keys taken from the
/// input through `take`.
pub(crate) fn key_seek(mut take: impl FnMut(egui::Modifiers, egui::Key) -> bool) -> f64 {
    let mut d = 0.0;
    for (mods, scale) in [(egui::Modifiers::SHIFT, 10.0), (egui::Modifiers::NONE, 1.0)] {
        if take(mods, egui::Key::ArrowRight) {
            d += KEY_STEP * scale;
        }
        if take(mods, egui::Key::ArrowLeft) {
            d -= KEY_STEP * scale;
        }
    }
    d
}

/// The playhead moved by `d` seconds, kept inside the program.
#[must_use]
pub(crate) fn seek_by(t: f64, d: f64, total: f64) -> f64 {
    let t = if t.is_finite() { t } else { 0.0 };
    (t + d).clamp(0.0, total.max(0.0))
}

/// The playhead a screen reader asked for through `requests`, from time
/// `t`: the last `SetValue` of the frame wins, then each `Increment` and
/// `Decrement` moves one step. `None` when nothing was asked. The result
/// stays inside the program; a value that is not finite is ignored.
#[must_use]
pub(crate) fn assist_seek(t: f64, total: f64, requests: &[(egui::accesskit::Action, Option<f64>)]) -> Option<f64> {
    use egui::accesskit::Action;
    let set = requests.iter().rev().find_map(|(a, v)| (*a == Action::SetValue).then_some(*v).flatten().filter(|v| v.is_finite()));
    let steps: f64 = requests
        .iter()
        .map(|(a, _)| match a {
            Action::Increment => KEY_STEP,
            Action::Decrement => -KEY_STEP,
            _ => 0.0,
        })
        .sum();
    if set.is_none() && steps == 0.0 {
        return None;
    }
    Some(seek_by(set.unwrap_or(t), steps, total))
}

/// Seconds as a clock: `mm:ss`, or `h:mm:ss` from one hour.
#[must_use]
pub(crate) fn clock(secs: f64) -> String {
    let s = if secs.is_finite() { secs.clamp(0.0, CLOCK_MAX).floor() as u64 } else { 0 };
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

/// The card's time: the playhead over the program's length.
#[must_use]
pub(crate) fn time_text(t: f64, total: f64) -> String {
    format!("{} / {}", clock(t), clock(total))
}

/// The tip and AccessKit description of an operation's name.
#[must_use]
pub(crate) fn segment_tip(name: &str) -> String {
    format!("Go to the start of {name}")
}

/// Where the timeline draws: the bar and the row of names under it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rows<'a> {
    pub bar: Rect,
    pub names: Rect,
    /// False in a narrow card: the names are dropped, the bar stays.
    pub show_names: bool,
    /// #7968: the tools of the script and their change marks, from the
    /// cache.
    pub tools: &'a CardTools,
}

/// Draw the timeline and apply a press, a drag or a click on it. `held`
/// is true while the stock removal is calculated: the playhead stays.
pub(crate) fn draw(ui: &mut Ui, rows: Rows<'_>, sim: &mut Sim, sc: &Script, starts: &OpStarts, held: bool, pal: &Tokens) {
    let total = sc.total.max(0.0);
    let (left, width) = (rows.bar.left(), rows.bar.width());
    let id = egui::Id::unique("sim-timeline");
    // The bar's hit area reaches up to the place line and down to the
    // names, so a thin bar is still easy to take.
    let hit = Rect::from_min_max(pos2(left, rows.bar.top() - pal.item_spacing_y), pos2(rows.bar.right(), rows.names.top()));
    let resp = ui.add_enabled_ui(!held, |ui| ui.interact(hit, id, Sense::click_and_drag())).inner;
    if !held
        && (resp.is_pointer_button_down_on() || resp.dragged() || resp.clicked())
        && let Some(p) = resp.interact_pointer_pos()
    {
        sim.t = t_of(p.x, total, left, width);
    }
    // Keyboard seek (the built-in slider had it): with the bar focused,
    // Left/Right move the playhead one second, Shift ten. Held while the
    // stock removal is calculated, like the pointer.
    if !held && resp.has_focus() {
        let d = ui.input_mut(|i| key_seek(|m, k| i.consume_key(m, k)));
        sim.t = seek_by(sim.t, d, total);
    }
    // Assistive seek (the built-in slider had it): `SetValue`, `Increment`
    // and `Decrement` from a screen reader, held like the pointer.
    if !held {
        let asked = ui.input(|i| {
            use egui::accesskit::{Action, ActionData};
            let mut v = Vec::new();
            for a in [Action::SetValue, Action::Increment, Action::Decrement] {
                v.extend(i.accesskit_action_requests(resp.id, a).map(|r| (a, if let Some(ActionData::NumericValue(n)) = r.data { Some(n) } else { None })));
            }
            v
        });
        if let Some(t) = assist_seek(sim.t, total, &asked) {
            sim.t = t;
        }
    }
    let t = sim.t;
    resp.widget_info(|| WidgetInfo::slider(!held, t, SCRUB_NAME));
    // Publish the bounds and the actions, as the built-in slider did.
    ui.ctx().accesskit_node_builder(resp.id, |b| {
        use egui::accesskit::Action;
        b.set_min_numeric_value(0.0);
        b.set_max_numeric_value(total);
        b.set_numeric_value_step(KEY_STEP);
        if !held {
            b.add_action(Action::SetValue);
            if t < total {
                b.add_action(Action::Increment);
            }
            if t > 0.0 {
                b.add_action(Action::Decrement);
            }
        }
    });
    hover::bar_tip(&resp, sc, starts, rows);
    let gap = pal.item_spacing_x / 2.0;
    let round = rows.bar.height() / 2.0;
    let font = FontId::proportional(pal.font_caption);
    let mut go = None;
    for (i, span) in spans(sc, starts).enumerate() {
        let (x0, x1) = (x_of(span.start, total, left, width), x_of(span.end, total, left, width));
        let track = Rect::from_min_max(pos2(x0 + gap / 2.0, rows.bar.top()), pos2(x1 - gap / 2.0, rows.bar.bottom()));
        if track.width() > 0.0 {
            ui.painter().rect_filled(track, round, pal.border);
            let done = track.with_max_x(x_of(t, total, left, width).min(track.right()));
            if done.width() > 0.0 {
                ui.painter().rect_filled(done, round, pal.accent);
            }
        }
        if rows.show_names {
            let cell = Rect::from_min_max(pos2(x0, rows.names.top()), pos2(x1.max(x0), rows.names.bottom()));
            let here = t >= span.start && (t < span.end || (i + 1 == starts.as_slice().len()));
            let tip = tools::segment_tip(span.name, rows.tools.tools.get(span.op).and_then(Option::as_ref));
            let name = ui.add_enabled_ui(!held, |ui| ui.interact(cell, id.with(("op", i)), Sense::click())).inner;
            name.widget_info(|| WidgetInfo::labeled(egui::Role::Button, !held, span.name));
            ui.ctx().accesskit_node_builder(name.id, |b| b.set_description(tip.as_str()));
            let ink = if here || name.hovered() { pal.text } else { pal.text_dim };
            if cell.width() > 0.0 {
                let clip = cell.intersect(ui.clip_rect());
                ui.painter().with_clip_rect(clip).text(pos2(track.left(), cell.center().y), Align2::LEFT_CENTER, span.name, font.clone(), ink);
            }
            let name = name.on_hover_ui(|ui| hover::tip_lines(ui, &[&tip, &hover::time_line(&span)]));
            if name.clicked() && !held {
                go = Some(span.start);
            }
        }
    }
    if let Some(start) = go {
        sim.t = start;
        sim.playing = false;
    }
    tools::draw_marks(ui, rows, total, pal);
    // The playhead: a line across the bar with a knob on top.
    let x = x_of(sim.t, total, left, width);
    let reach = rows.bar.height();
    ui.painter().line_segment(
        [pos2(x, rows.bar.top() - reach), pos2(x, rows.bar.bottom() + reach)],
        Stroke::new(reach / 2.0, pal.text),
    );
    ui.painter().circle_filled(pos2(x, rows.bar.top() - reach), reach * 0.8, pal.text);
}
