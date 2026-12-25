//! #6137: the Recipes tab says which of the feed and the chip load stays
//! while the user edits the spindle rpm or the flute count. The feed is
//! F = rpm x teeth x chip load. "Hold feed" keeps F and the chip load
//! follows; "Hold chip load" keeps fz and F follows. The choice is the
//! user's alone: no edit swaps it. A result that cannot be derived, or
//! that is not a finite number of zero or more (or is over a stated
//! limit), is refused by name and the edit is put back; nothing is
//! clamped. A feed the user enters (the Feed field, or the Chip load
//! field that sets it) is judged by the same limits and put back the
//! same way. The state line is the one short line of the editor.
//! #6889: the limits an edit is judged by are the machine's stated
//! limits (`camcraft_app::cutting_limits`), read from the same judged
//! machine the suggestion reads; the formulas are `camcraft_app::tool_cutting`.
//! Provenance: the handbook relation F = fz x z x n (`recipes_fill`); no
//! HSMWorks material involved.

use std::sync::Arc;

use egui::{RichText, Ui};
use flecs_ecs::prelude::World;

use camcraft_app::cutting_limits::Limits;
use camcraft_app::tool_cutting;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::units::{Unit, to_display};

use crate::state::ToolUi;

use super::recipes_fill::feed_per_tooth;

/// Which value an rpm or flute edit leaves as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Held {
    #[default]
    Feed,
    ChipLoad,
}

/// What an edit of the rpm or the flute count leaves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Outcome {
    /// The row after the edit, and its chip load when it has one.
    Done { feed: f64, chip_load: Option<f64> },
    /// The edit is refused by name; the caller puts it back.
    Refused(String),
}

fn within(name: &str, v: f64, hi: Option<f64>) -> Result<(), String> {
    if !(v >= 0.0 && v.is_finite()) {
        return Err(format!("{name} {v} is not a number of zero or more"));
    }
    match hi {
        Some(h) if v > h => Err(format!("{name} {v:.4} is over the limit {h:.4}")),
        _ => Ok(()),
    }
}

/// The row after rpm or flutes moved from `before` (rpm, feed, flutes)
/// to `rpm` and `flutes`, with `held` kept.
#[must_use]
pub(crate) fn apply(held: Held, before: (f64, f64, Option<u32>), rpm: f64, flutes: Option<u32>, lim: Limits) -> Outcome {
    let (r0, f0, z0) = before;
    let check = |feed: f64| -> Result<Outcome, String> {
        within("Spindle rpm", rpm, lim.max_rpm)?;
        within("Feed", feed, lim.max_feed)?;
        let chip_load = feed_per_tooth(feed, rpm, flutes);
        if let Some(fz) = chip_load {
            within("Chip load", fz, lim.max_chip_load)?;
        }
        Ok(Outcome::Done { feed, chip_load })
    };
    let r = match held {
        Held::Feed => check(f0),
        Held::ChipLoad => match (feed_per_tooth(f0, r0, z0), flutes.filter(|z| *z > 0)) {
            // A flute edit of a row with no chip load yet (flutes not stated, or rpm 0)
            // states the count: there is no chip load to hold, the feed stays.
            (None, Some(_)) if rpm == r0 => check(f0),
            (None, _) => Err("Chip load is held but the row has no chip load before the edit".to_owned()),
            (Some(_), None) => Err("Chip load is held but the flute count is not stated".to_owned()),
            (Some(_), _) if rpm <= 0.0 || rpm.is_nan() => Err("Chip load is held but the spindle rpm is not above zero".to_owned()),
            (Some(fz), Some(z)) => check(tool_cutting::feed_for(fz, z, rpm)),
        },
    };
    r.unwrap_or_else(Outcome::Refused)
}

/// The state line for a row: what is held, what is derived.
#[must_use]
pub(crate) fn line(held: Held, feed: f64, chip_load: Option<f64>, u: Unit) -> String {
    let fz = chip_load.map_or_else(|| "no chip load".to_owned(), |c| format!("{:.4} {}/tooth", to_display(c, u), u.suffix()));
    let f = format!("{:.0} {}", to_display(feed, u), u.feed_suffix());
    match held {
        Held::Feed => format!("Feed {f} held; chip load derived: {fz}"),
        Held::ChipLoad => format!("Chip load held; feed derived: {f} ({fz})"),
    }
}

/// The text of the last edit, shown while its row still stands.
#[derive(Clone, Debug)]
pub(crate) struct Notice {
    /// The tool whose draft the edit was made on: another tool with the same
    /// rpm, feed and flutes does not show it.
    pub tool: Arc<ToolKey>,
    pub rpm: f64,
    pub feed: f64,
    pub flutes: Option<u32>,
    pub text: Arc<str>,
}

fn held_id() -> egui::Id {
    egui::Id::unique("recipes_held_choice")
}
pub(crate) fn notice_id() -> egui::Id {
    egui::Id::unique("recipes_held_notice")
}
fn owner_id() -> egui::Id {
    egui::Id::unique("recipes_held_owner")
}

/// The identity of the draft in the editor: its name, its tool number and
/// whether it is a tool of the document yet. The draft has no entity id.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ToolKey {
    pub name: String,
    pub number: u32,
    pub exists: bool,
}

/// The identity of the draft, kept as one shared value. A frame with the same
/// tool compares in place and builds nothing; the value is made when the tool
/// changes.
pub(crate) fn owner(ui: &Ui, t: &ToolUi) -> Arc<ToolKey> {
    if let Some(o) = ui.data(|d| d.get_temp::<Arc<ToolKey>>(owner_id()))
        && o.name == t.name
        && o.number == t.number
        && o.exists == t.exists
    {
        return o;
    }
    #[cfg(test)]
    OWNER_BUILDS.with(|c| c.set(c.get() + 1));
    let o = Arc::new(ToolKey { name: t.name.clone(), number: t.number, exists: t.exists });
    ui.data_mut(|d| d.insert_temp(owner_id(), o.clone()));
    o
}

pub(crate) fn held(ui: &Ui) -> Held {
    ui.data(|d| d.get_temp::<Held>(held_id())).unwrap_or_default()
}

pub(crate) fn set_held(ui: &Ui, h: Held) {
    ui.data_mut(|d| d.insert_temp(held_id(), h));
}

pub(crate) fn set_notice(ui: &Ui, n: Notice) {
    ui.data_mut(|d| d.insert_temp(notice_id(), n));
}

/// The choice and the line under it. A notice of a row that no longer
/// stands, or of another tool, is dropped (stale); the plain rule reads in its place. No row
/// list is built: the row check walks the draft.
pub(crate) fn strip(ui: &mut Ui, t: &ToolUi) {
    let mut h = held(ui);
    ui.horizontal(|ui| {
        ui.selectable_value(&mut h, Held::Feed, "Hold feed").on_hover_text("an rpm or flute edit keeps the feed; the chip load follows");
        ui.selectable_value(&mut h, Held::ChipLoad, "Hold chip load")
            .on_hover_text("an rpm or flute edit keeps the chip load; the feed follows");
    });
    set_held(ui, h);
    let notice = ui.data(|d| d.get_temp::<Notice>(notice_id()));
    let who = owner(ui, t);
    let live = notice.filter(|n| n.tool == who && n.flutes == t.flutes && stands(t, n.rpm, n.feed));
    if live.is_none() {
        ui.data_mut(|d| d.remove::<Notice>(notice_id()));
    }
    let text = live.as_ref().map_or_else(|| rule(h), |n| &*n.text);
    ui.label(RichText::new(text).weak());
}

/// The plain rule of a choice: static text, nothing is built for it.
#[must_use]
pub(crate) fn rule(h: Held) -> &'static str {
    match h {
        Held::Feed => "An rpm or flute edit keeps the feed; the chip load follows.",
        Held::ChipLoad => "An rpm or flute edit keeps the chip load; the feed follows.",
    }
}

/// Whether a drawn input has this rpm and feed: the base fields (`cutting_base` draws them
/// under the table, with or without a stored Unknown row) or a plain row of the table.
fn stands(t: &ToolUi, rpm: f64, feed: f64) -> bool {
    (t.rpm == rpm && t.feed == feed) || t.cutting.iter().filter(|r| !r.is_recipe()).any(|r| r.rpm == rpm && r.feed == feed)
}

/// The limits an edit is judged by (#6889): the stated limits of the
/// machine the document answers to, read through the app - the same
/// judged machine the cutting suggestion reads - with the draft tool's
/// stated maximum chip load (#6137). Read once per drawn frame, never
/// per row.
#[must_use]
pub(crate) fn limits_of(world: &World, t: &ToolUi) -> Limits {
    Limits::judged(world, None).with_tool_chip_load(t.max_chip_load)
}

#[cfg(test)]
thread_local! {
    /// Row snapshots built on this thread (the per-frame pin counts them).
    pub(crate) static ROW_BUILDS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Notice texts made on this thread (none while the frames are idle).
    pub(crate) static NOTICE_BUILDS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Tool identities made on this thread (one for each tool change, none while idle).
    pub(crate) static OWNER_BUILDS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The (rpm, feed) of each drawn row, top down: the default row first
/// when the draft stores no Unknown row, then the plain rows.
fn rows_iter(t: &ToolUi) -> impl Iterator<Item = (f64, f64)> + Clone + '_ {
    let lead = (!t.cutting.iter().any(CuttingRow::is_unknown)).then_some((t.rpm, t.feed));
    lead.into_iter().chain(t.cutting.iter().filter(|r| !r.is_recipe()).map(|r| (r.rpm, r.feed)))
}

/// The rows as a list. Built when the flute count changed, never per frame.
#[must_use]
pub(crate) fn held_rows(t: &ToolUi) -> Vec<(f64, f64)> {
    #[cfg(test)]
    ROW_BUILDS.with(|c| c.set(c.get() + 1));
    rows_iter(t).collect()
}

/// Bring `snap` to the rows as they stand at the start of the frame. It
/// is rebuilt only when a row differs (a frame with nothing changed walks
/// the rows and builds nothing); the length is the drawn rows, so it
/// never grows past them.
pub(crate) fn sync_rows(snap: &mut Vec<(f64, f64)>, t: &ToolUi) {
    let it = rows_iter(t);
    if snap.len() == it.clone().count() && snap.iter().copied().eq(it.clone()) {
        return;
    }
    #[cfg(test)]
    ROW_BUILDS.with(|c| c.set(c.get() + 1));
    snap.clear();
    snap.extend(it);
}

pub(crate) fn notice(ui: &Ui, tool: &Arc<ToolKey>, rpm: f64, feed: f64, flutes: Option<u32>, text: String) {
    #[cfg(test)]
    NOTICE_BUILDS.with(|c| c.set(c.get() + 1));
    set_notice(ui, Notice { tool: Arc::clone(tool), rpm, feed, flutes, text: text.into() });
}

/// A new tool type seeds its own spindle rpm (a type with no spindle has
/// none). That is not an rpm edit: the hold does not apply, the feed
/// stays as it was. The line is a state word only: the reason is not on
/// the page (a draft is no document row, so no Issues card row either).
pub(crate) fn kind_switched(ui: &Ui, t: &ToolUi, rpm0: f64) {
    if t.rpm != rpm0 {
        let text = format!("Rpm set by tool type: {:.0}", t.rpm);
        notice(ui, &owner(ui, t), t.rpm, t.feed, t.flutes, text);
    }
}

/// Whether an input moved from `v0` (a NaN that stays NaN did not).
fn moved(v: f64, v0: f64) -> bool {
    v != v0 && !(v.is_nan() && v0.is_nan())
}

/// #6137: a feed the user entered - the Feed field, or the Chip load field
/// that sets it - is judged as it stands: the rpm, the feed and the chip
/// load it gives against the stated limits, the same `apply` check as an
/// rpm edit. Nothing is held (the feed is the input); the refusal, if any.
fn entered_feed(rpm: f64, feed: f64, z: Option<u32>, lim: Limits) -> Option<String> {
    match apply(Held::Feed, (rpm, feed, z), rpm, z, lim) {
        Outcome::Refused(why) => Some(why),
        Outcome::Done { .. } => None,
    }
}

/// One row after the user edited it. A feed or chip load edit is judged
/// against the limits and put back when refused; an rpm edit (the feed as
/// it was) keeps the held value, or puts the rpm back and says why.
pub(crate) fn held_edit(ui: &Ui, who: &Arc<ToolKey>, choice: Held, before: (f64, f64, Option<u32>), row: &mut CuttingRow, u: Unit, lim: Limits) {
    let (rpm0, feed0, z) = before;
    if moved(row.feed, feed0) {
        if let Some(why) = entered_feed(row.rpm, row.feed, z, lim) {
            (row.rpm, row.feed) = (rpm0, feed0);
            notice(ui, who, rpm0, feed0, z, format!("Refused: {why}. The feed stays."));
        }
        return;
    }
    if !moved(row.rpm, rpm0) {
        return;
    }
    match apply(choice, before, row.rpm, z, lim) {
        Outcome::Done { feed, chip_load } => {
            row.feed = feed;
            notice(ui, who, row.rpm, feed, z, line(choice, feed, chip_load, u));
        }
        Outcome::Refused(why) => {
            row.rpm = rpm0;
            notice(ui, who, rpm0, feed0, z, format!("Refused: {why}. The rpm stays."));
        }
    }
}

/// The tool's own spindle rpm and feed (the base row under the table) after
/// the user edited one: the same judgement and hold as a table row.
/// A frame with no edit returns first and builds nothing.
pub(crate) fn held_base(ui: &Ui, before: (f64, f64), t: &mut ToolUi, u: Unit, lim: Limits) {
    let (rpm0, feed0) = before;
    if moved(t.feed, feed0) {
        if let Some(why) = entered_feed(t.rpm, t.feed, t.flutes, lim) {
            (t.rpm, t.feed) = (rpm0, feed0);
            let who = owner(ui, t);
            notice(ui, &who, rpm0, feed0, t.flutes, format!("Refused: {why}. The feed stays."));
        }
        return;
    }
    if !moved(t.rpm, rpm0) {
        return;
    }
    let (choice, who) = (held(ui), owner(ui, t));
    match apply(choice, (rpm0, feed0, t.flutes), t.rpm, t.flutes, lim) {
        Outcome::Done { feed, chip_load } => {
            t.feed = feed;
            notice(ui, &who, t.rpm, feed, t.flutes, line(choice, feed, chip_load, u));
        }
        Outcome::Refused(why) => {
            t.rpm = rpm0;
            notice(ui, &who, rpm0, feed0, t.flutes, format!("Refused: {why}. The rpm stays."));
        }
    }
}

/// A flute count edit of the draft: when it moved from `z0`, every row
/// keeps the held value. No rows are read while the count stands.
pub(crate) fn flutes_after(ui: &Ui, t: &mut ToolUi, z0: Option<u32>, u: Unit, lim: Limits) {
    if t.flutes != z0 {
        let rows0 = held_rows(t);
        held_flutes(ui, t, &rows0, z0, u, lim);
    }
}

/// The draft after the flute count moved from `z0`: every row keeps the
/// held value. One refused row puts the flute count back for all rows.
pub(crate) fn held_flutes(ui: &Ui, t: &mut ToolUi, rows0: &[(f64, f64)], z0: Option<u32>, u: Unit, lim: Limits) {
    let choice = held(ui);
    let who = owner(ui, t);
    let z = t.flutes;
    let mut out = Vec::with_capacity(rows0.len());
    for &(rpm, feed) in rows0 {
        match apply(choice, (rpm, feed, z0), rpm, z, lim) {
            Outcome::Done { feed, chip_load } => out.push((feed, chip_load)),
            Outcome::Refused(why) => {
                t.flutes = z0;
                let at = rows0.first().copied().unwrap_or_default();
                notice(ui, &who, at.0, at.1, z0, format!("Refused: {why}. The flute count stays."));
                return;
            }
        }
    }
    let mut it = out.iter();
    let lead = t.cutting.iter().any(CuttingRow::is_unknown);
    if !lead && let Some((f, _)) = it.next() {
        t.feed = *f;
    }
    for (row, (f, _)) in t.cutting.iter_mut().filter(|r| !r.is_recipe()).zip(it) {
        row.feed = *f;
    }
    if let (Some(&(rpm, _)), Some(&(f, c))) = (rows0.first(), out.first()) {
        notice(ui, &who, rpm, f, z, line(choice, f, c, u));
    }
}

#[cfg(test)]
mod tests;
