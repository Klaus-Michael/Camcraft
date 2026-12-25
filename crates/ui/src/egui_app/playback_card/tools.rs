//! #7968: the tools on the Simulate playback card. The place line names
//! the tool that cuts (its T number and name), the tip of each timeline
//! segment gives the T number of its operation, and the timeline marks
//! each tool change. A job with two tools of near sizes no longer looks
//! like a job with one tool.
//!
//! The tools come from the document: the operation's tool and the number
//! it posts as (`tool_numbers::numbers`, the post's own numbers). They are
//! read one time for each script, and the change marks with their labels
//! are built at the same time. The cache key is the `Script` itself, an
//! `Arc` that a change replaces (crates/ui/AGENTS.md, "Frame cost"): an
//! edit of a tool bumps the document, and the shell builds a new script.
//! A still frame builds no list and no label.
//! A section of an external NC program is no operation of the document,
//! so it gets no tool here (its name already says `T<n>`). Display only:
//! no verify check, collision check or post reads this.
//! Provenance: our own playback display. A T word that names the tool is
//! general CNC practice (RS-274, ISO 6983); no vendor material involved.

#[cfg(test)]
use std::cell::Cell;
use std::sync::{Arc, Weak};

use egui::{Rect, Sense, Stroke, Ui, WidgetInfo, pos2};
use flecs_ecs::prelude::World;

use camcraft_app::model;
use camcraft_app::sim::{OpStarts, Script};

use super::timeline::{self, Rows};
use crate::egui_app::theme::Tokens;

/// The tool of one operation: the number it posts as, and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpTool {
    /// `None` when no number is free for an unnumbered tool, or when the
    /// operation names a tool that the document does not have.
    pub number: Option<u32>,
    pub name: String,
}

impl OpTool {
    /// `T2 EM-0300-2FL`, or `T? EM-0300-2FL` with no number.
    #[must_use]
    pub(crate) fn label(&self) -> String {
        match self.number {
            Some(n) => format!("T{n} {}", self.name),
            None => format!("T? {}", self.name),
        }
    }
}

/// One tool change mark: where it stands, its AccessKit label and its tip.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    pub at: f64,
    pub label: String,
    pub tip: String,
}

/// What the card shows of the tools of one script: the tool of each
/// operation, by `Script::ops` index, and the marks of the tool changes.
#[derive(Debug, Default)]
pub(crate) struct CardTools {
    pub tools: Vec<Option<OpTool>>,
    pub marks: Vec<Mark>,
}

/// No tools known: no marks, and the tips name no tool (the timeline tests).
#[cfg(test)]
pub(crate) static NO_TOOLS: CardTools = CardTools { tools: Vec::new(), marks: Vec::new() };

#[cfg(test)]
thread_local! {
    static MARK_BUILDS: Cell<u64> = const { Cell::new(0) };
}

/// How many mark lists this thread built (counter tests).
#[cfg(test)]
pub(crate) fn mark_builds() -> u64 {
    MARK_BUILDS.with(Cell::get)
}

impl CardTools {
    /// The tools of one script and the marks of their changes.
    #[must_use]
    pub(crate) fn new(sc: &Script, starts: &OpStarts, tools: Vec<Option<OpTool>>) -> Self {
        #[cfg(test)]
        MARK_BUILDS.with(|n| n.set(n.get() + 1));
        let marks = changes(sc, starts, &tools)
            .into_iter()
            .map(|c| {
                let label = change_label(c.tool);
                Mark { at: c.at, tip: format!("{label} at {}", timeline::clock(c.at)), label }
            })
            .collect();
        Self { tools, marks }
    }
}

/// The card's tools of one script, kept until the shell replaces the script.
#[derive(Debug, Default)]
pub(crate) struct ToolsCache {
    script: Weak<Script>,
    card: Arc<CardTools>,
    /// How many times the tools were read (counter tests).
    #[cfg(test)]
    pub(crate) built: usize,
}

impl ToolsCache {
    /// The tools of `sc` and their marks: read from `world` and built only
    /// when `sc` is a new script. `starts` are the operation starts of `sc`.
    pub(crate) fn of(&mut self, world: &World, sc: &Arc<Script>, starts: &OpStarts) -> Arc<CardTools> {
        if !std::ptr::eq(self.script.as_ptr(), Arc::as_ptr(sc)) {
            self.card = Arc::new(CardTools::new(sc, starts, tools_of(world, &sc.ops)));
            self.script = Arc::downgrade(sc);
            #[cfg(test)]
            {
                self.built += 1;
            }
        }
        Arc::clone(&self.card)
    }
}

/// The tool of each named operation, read from the document. `None` for a
/// name that is no operation of the document, and for an operation with no
/// tool.
#[must_use]
pub(crate) fn tools_of(world: &World, ops: &[String]) -> Vec<Option<OpTool>> {
    let numbers = camcraft_app::tool_numbers::numbers(world).unwrap_or_default();
    ops.iter()
        .map(|op| {
            let e = model::find_by_name(world, op)?;
            let name = model::operation_of(world, &e)?.tool;
            if name.is_empty() {
                return None;
            }
            let number = numbers.iter().find(|(n, _)| *n == name).map(|(_, t)| *t);
            Some(OpTool { number, name })
        })
        .collect()
}

/// One tool change on the timeline: the program time where the new tool
/// starts, and that tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Change<'a> {
    pub at: f64,
    pub tool: &'a OpTool,
}

/// The tool changes of the program, in order: the start of the first tool,
/// then the start of each operation run whose tool is not the tool before
/// it. An operation with no known tool changes nothing.
#[must_use]
pub(crate) fn changes<'a>(sc: &'a Script, starts: &'a OpStarts, tools: &'a [Option<OpTool>]) -> Vec<Change<'a>> {
    let mut out: Vec<Change<'a>> = Vec::new();
    for span in timeline::spans(sc, starts) {
        let Some(Some(tool)) = tools.get(span.op) else { continue };
        if out.last().is_some_and(|c| c.tool.name == tool.name) {
            continue;
        }
        out.push(Change { at: span.start, tool });
    }
    out
}

/// The AccessKit name of a tool change mark.
#[must_use]
pub(crate) fn change_label(tool: &OpTool) -> String {
    format!("Tool change to {}", tool.label())
}

/// The tip of a timeline segment: what a click does, and the tool of its
/// operation when the document knows it.
#[must_use]
pub(crate) fn segment_tip(name: &str, tool: Option<&OpTool>) -> String {
    match tool {
        Some(t) => format!("{} ({})", timeline::segment_tip(name), t.label()),
        None => timeline::segment_tip(name),
    }
}

/// The place line with the tool that cuts at the playhead `t`:
/// `{op} · {tool} · {move}`. `place` is `shell::sim_place`, which starts
/// with the operation's name. With no operation or no known tool the place
/// stays as it is.
#[must_use]
pub(crate) fn place(sc: &Script, t: f64, place: String, tools: &[Option<OpTool>]) -> String {
    let Some(op) = sc.at(t).op else { return place };
    let (Some(name), Some(tool)) = (sc.op_name(op), tools.get(op).and_then(Option::as_ref)) else { return place };
    let head = format!("{name} \u{b7} ");
    match place.strip_prefix(head.as_str()) {
        Some(rest) => format!("{head}{} \u{b7} {rest}", tool.label()),
        None => place,
    }
}

/// Paint a mark across the bar at each tool change, with a hover tip and an
/// AccessKit label that name the new tool. The marks and their texts come
/// from the cache (`rows.tools`): a frame builds no list and no label. A
/// mark senses hover only, so a press on it still moves the playhead.
pub(crate) fn draw_marks(ui: &mut Ui, rows: Rows<'_>, total: f64, pal: &Tokens) {
    let _span = crate::frame_cost::span("ui/playback_tool_marks");
    let total = total.max(0.0);
    let (left, width) = (rows.bar.left(), rows.bar.width());
    let reach = rows.bar.height();
    let id = egui::Id::unique("sim-tool-changes");
    for (i, m) in rows.tools.marks.iter().enumerate() {
        let x = timeline::x_of(m.at, total, left, width);
        let (top, bottom) = (rows.bar.top() - reach, rows.bar.bottom() + reach);
        ui.painter().line_segment([pos2(x, top), pos2(x, bottom)], Stroke::new((reach / 3.0).max(1.0), pal.text_dim));
        let mark = ui.interact(Rect::from_min_max(pos2(x - reach, top), pos2(x + reach, bottom)), id.with(i), Sense::hover());
        mark.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, m.label.as_str()));
        let _ = mark.on_hover_ui(|ui| {
            ui.label(m.tip.as_str());
        });
    }
}
