//! #7889: the hover of the playback card's timeline. With the pointer on
//! an operation's part of the bar, or on its name, a tip names the
//! operation and gives its time, and its start and end on the timeline.
//! The numbers are the timeline's own spans (`timeline::spans`), which end
//! at the total that the clock shows. The spans meet, so every second of
//! the total is in one operation: a dwell is in the operation that it
//! belongs to, and the rapid between two operations is in the operation
//! that it goes to. The timeline has no time for a tool change, a pause or
//! a new setup, so no operation has it, and the total does not have it.
//! Nothing is calculated while no tip shows. Display only.
//! Provenance: our own playback display; nothing from vendor material.

use egui::{Rect, Response, Tooltip, Ui};

use camcraft_app::sim::{OpStarts, Script};

use super::timeline::{CLOCK_MAX, Rows, Span, clock, spans, x_of};
use super::tools::Mark;

/// The least width (points) in which the pointer finds an operation. A
/// narrower one is found around its middle, so an operation that runs for
/// a second in a program of an hour still has its tip.
pub(crate) const GRAB_W: f32 = 8.0;

/// The space between the pointer and the tip (egui's own for a tip at the
/// pointer).
const TIP_GAP: f32 = 12.0;

/// The place (in program order) of the operation run under screen x, on a
/// bar from `left`, `width` wide. A run narrower than [`GRAB_W`] whose
/// middle is near wins over its neighbours, the nearest one first.
#[must_use]
pub(crate) fn run_at(sc: &Script, starts: &OpStarts, x: f32, left: f32, width: f32) -> Option<usize> {
    let timed = sc.total > 0.0 && width > 0.0 && x.is_finite();
    if !timed {
        return None;
    }
    let mut under = None;
    let mut near: Option<(f32, usize)> = None;
    for (i, s) in spans(sc, starts).enumerate() {
        let (x0, x1) = (x_of(s.start, sc.total, left, width), x_of(s.end, sc.total, left, width));
        if x0 <= x || i == 0 {
            under = Some(i);
        }
        let off = (x - (x0 + x1) / 2.0).abs();
        if x1 - x0 < GRAB_W && off <= GRAB_W / 2.0 && near.is_none_or(|(d, _)| off < d) {
            near = Some((off, i));
        }
    }
    near.map(|(_, i)| i).or(under)
}

/// The time of one run as the clock shows it. It is the difference of the
/// two clock readings, so the times of all runs add up to the total on the
/// card to the second (each one rounded alone would not).
#[must_use]
pub(crate) fn run_time(start: f64, end: f64) -> String {
    let secs = if end > CLOCK_MAX { end - start } else { end.floor() - start.floor() };
    if secs < 1.0 { format!("under {}", clock(1.0)) } else { clock(secs) }
}

/// The operation's name. An operation that runs more than once says which
/// run this is.
#[must_use]
pub(crate) fn run_name(sc: &Script, starts: &OpStarts, i: usize) -> String {
    let Some(name) = spans(sc, starts).nth(i).map(|s| s.name) else { return String::new() };
    let of = spans(sc, starts).filter(|s| s.name == name).count();
    if of < 2 {
        return name.to_owned();
    }
    let run = spans(sc, starts).take(i + 1).filter(|s| s.name == name).count();
    format!("{name} (run {run} of {of})")
}

/// The time line of the tip: the run's own time, its start and its end.
#[must_use]
pub(crate) fn time_line(s: &Span<'_>) -> String {
    format!("Time {}, from {} to {}", run_time(s.start, s.end), clock(s.start), clock(s.end))
}

/// The lines of a tip, each whole on its own line. A tip area keeps the
/// width of its last words, so without the width limit of egui's own text
/// tips a longer line would wrap when the pointer goes to the next operation.
pub(crate) fn tip_lines(ui: &mut Ui, lines: &[&str]) {
    ui.set_max_width(ui.spacing().tooltip_width);
    for l in lines {
        ui.label(*l);
    }
}

/// The tool change mark (#7968) under screen x: the one at `start`, where
/// the named run starts, before a nearer one of another run. A mark takes
/// the pointer over the bar's height on each side, as it does on its own.
#[must_use]
pub(crate) fn mark_at(marks: &[Mark], x: f32, start: f64, total: f64, bar: Rect) -> Option<&Mark> {
    let off = |m: &Mark| (x - x_of(m.at, total, bar.left(), bar.width())).abs();
    let near = marks.iter().filter(|m| off(m) <= bar.height());
    near.min_by(|a, b| (a.at != start).cmp(&(b.at != start)).then(off(a).total_cmp(&off(b))))
}

/// The tip of the bar: the operation under the pointer, and the tool change
/// when the pointer is on its mark (egui shows one tip at a time, so the two
/// share it). It also shows while the stock removal is calculated and the
/// bar is held.
pub(crate) fn bar_tip(bar: &Response, sc: &Script, starts: &OpStarts, rows: Rows<'_>) {
    let tip = if bar.enabled() { Tooltip::for_enabled(bar) } else { Tooltip::for_disabled(bar) };
    tip.at_pointer().gap(TIP_GAP).show(|ui| {
        let Some(x) = ui.input(|i| i.pointer.hover_pos()).map(|p| p.x) else { return };
        let Some(i) = run_at(sc, starts, x, rows.bar.left(), rows.bar.width()) else { return };
        let Some(s) = spans(sc, starts).nth(i) else { return };
        tip_lines(ui, &[&run_name(sc, starts, i), &time_line(&s)]);
        if let Some(m) = mark_at(&rows.tools.marks, x, s.start, sc.total, rows.bar) {
            tip_lines(ui, &[&m.tip]);
        }
    });
}
