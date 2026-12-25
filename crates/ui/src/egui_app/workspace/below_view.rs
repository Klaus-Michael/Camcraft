//! #7534: the zone below the 3D view. A card there sits directly under the
//! view (under its toolbar row and its hint line), between the left and the
//! right columns and over the full-width bottom row; the view keeps the
//! room above it. The card is the panel engine's own floating card with
//! the fixed section id `below-view`, which this module pins each frame to
//! the bottom of the view's room: so the card has the kit's header, tabs,
//! close and fold, it resizes by its top edge, and a saved setup keeps it
//! with no new field (an older setup has no such section and loads as it
//! was). A floating card that the user drops with its lower edge on the
//! bottom of the view snaps into the zone; a drag of the zone's card away
//! from that edge makes it a free floating card again.
//! Provenance: our own code over the public API of the panel-layout crate;
//! no HSMWorks material involved.

use egui::{pos2, vec2, Rect};
use solidcraft_panel_layout::{Destination, InstanceId, Layout, Mutation, Point, Section, SectionId, SectionLocation, Size};

use super::cards::CARD_GAP;
use super::engine::{self, Engine, MIN_HEIGHT, MIN_WIDTH};
use super::view_min::{self, VIEW_MIN_HEIGHT};
use crate::egui_app::shell::Tab;

/// The section id of the card below the view.
pub(super) const SECTION: &str = "below-view";
/// How near the view's lower edge a dropped card's lower edge must be to
/// snap into the zone (and how far the zone's card must leave it to float).
pub(crate) const SNAP: f32 = 48.0;
/// A new card below the view takes this share of the view's height.
pub(crate) const SHARE: f32 = 1.0 / 3.0;
/// A new card's size before the first pin places it; a card at exactly
/// this size that no pin placed yet is new, and takes `SHARE` of the view.
pub(super) const SEED: Size = Size { width: 600.0, height: 240.0 };
/// Two rects within this distance are one.
const SAME: f32 = 0.5;

/// What the zone remembers between frames (view state, never saved).
#[derive(Default)]
pub(super) struct BelowView {
    /// The rect the last pin gave the card: a different rect is the user's
    /// own move or resize.
    pinned: Option<Rect>,
    /// The free floating cards as the last frame held them.
    floats: Vec<(SectionId, Rect)>,
    /// The workspace area of the last frame.
    area: Option<Rect>,
    /// The print of the layout as the last frame left it (`view_min::print`).
    print: Option<u64>,
}

fn same(a: Rect, b: Rect) -> bool {
    (a.min - b.min).length() <= SAME && (a.size() - b.size()).length() <= SAME
}

/// A floating section's rect as the engine holds it.
fn float_rect(s: &Section) -> Option<Rect> {
    match &s.location {
        SectionLocation::Floating { origin } => {
            let r = Rect::from_min_size(pos2(origin.x, origin.y), vec2(s.size.width, s.size.height));
            r.is_finite().then_some(r)
        }
        _ => None,
    }
}

/// Whether `s` is the card below the view.
pub(super) fn is_below(s: &Section) -> bool {
    s.id.0 == SECTION && matches!(s.location, SectionLocation::Floating { .. })
}

/// The card below the view, if one is open.
pub(super) fn anchored(layout: &Layout) -> Option<&Section> {
    layout.sections.iter().find(|s| is_below(s))
}

/// The card's rect in `room` (the room that the docked cards leave the
/// view): the room's whole width at its bottom, `wanted` high, but never
/// so high that the view keeps less than `VIEW_MIN_HEIGHT`, and never less
/// than a panel's least height. `None` for a room that is not a finite,
/// positive rect.
pub(crate) fn zone_rect(room: Rect, wanted: f32) -> Option<Rect> {
    if !room.is_finite() || !room.is_positive() {
        return None;
    }
    let wanted = if wanted.is_finite() { wanted } else { MIN_HEIGHT };
    let most = (room.height() - VIEW_MIN_HEIGHT - CARD_GAP).max(MIN_HEIGHT);
    let height = wanted.clamp(MIN_HEIGHT, most);
    Some(Rect::from_min_size(pos2(room.min.x, room.max.y - height), vec2(room.width().max(MIN_WIDTH), height)))
}

/// Whether a floating card at `card` lies on the bottom of the view's
/// `room`: its lower edge within `SNAP` of the room's lower edge (or under
/// it), its middle over the room.
pub(crate) fn on_band(room: Rect, card: Rect) -> bool {
    room.is_finite() && card.is_finite() && card.bottom() >= room.bottom() - SNAP && room.x_range().contains(card.center().x)
}

fn section_id(name: &str) -> Result<SectionId, String> {
    SectionId::new(name).map_err(|e| engine::err(&e))
}

/// Move each tab of `s` into a new section `into` at `rect` (`Floating`).
fn regroup(layout: &Layout, s: &Section, into: &str, rect: Rect) -> Result<Vec<Mutation>, String> {
    let target = section_id(into)?;
    let mut steps = Vec::new();
    let join_only = layout.sections.iter().any(|o| o.id == target);
    let first = layout.section(&target).map_or(0, |o| o.tabs.len());
    for (n, instance) in s.tabs.iter().enumerate() {
        let index = first.saturating_add(n);
        let destination = if n == 0 && !join_only {
            Destination::NewSection {
                section: target.clone(),
                // The last place; a one-tab section leaves the list first.
                index: layout.sections.len().saturating_sub(usize::from(s.tabs.len() == 1)),
                location: SectionLocation::Floating { origin: Point { x: rect.min.x, y: rect.min.y } },
                size: Size { width: rect.width(), height: rect.height() },
            }
        } else {
            Destination::JoinTab { section: target.clone(), index }
        };
        steps.push(Mutation::Move { instance: instance.clone(), destination });
    }
    steps.push(Mutation::Activate { instance: s.active.clone() });
    Ok(steps)
}

/// Open the closed `tab` in the card below the view (a tab of it when it
/// is there already).
pub(super) fn open(engine: &mut Engine, tab: &Tab) -> Result<(), String> {
    let kind = engine::kind_of(tab).ok_or_else(|| format!("{} is not a panel", tab.title()))?;
    let instance: InstanceId = engine::instance_of(tab).ok_or_else(|| format!("{} is not a panel", tab.title()))?;
    let layout = engine.layout();
    let destination = match anchored(layout) {
        Some(s) => Destination::JoinTab { section: s.id.clone(), index: s.tabs.len() },
        None => Destination::NewSection {
            section: section_id(SECTION)?,
            index: layout.sections.len(),
            location: SectionLocation::Floating { origin: Point { x: 0.0, y: 0.0 } },
            size: SEED,
        },
    };
    engine.apply(vec![Mutation::Open { kind, instance, destination: Some(destination) }])
}

impl BelowView {
    /// Forget the frame memory (a new or reset layout).
    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }

    /// Note this frame's workspace `area`. Returns whether the last frame
    /// had the same size: only then is a change of the layout the user's.
    pub(super) fn steady(&mut self, area: Rect) -> bool {
        let steady = self.area.is_some_and(|a| (a.size() - area.size()).length() <= SAME);
        self.area = Some(area);
        steady
    }

    /// Whether the layout moved since the last frame left it: a gesture or
    /// an ask of the user, never the window.
    pub(super) fn moved(&self, layout: &Layout) -> bool {
        self.print.is_some_and(|p| p != view_min::print(layout))
    }

    /// Note the layout as this frame leaves it.
    pub(super) fn leave(&mut self, layout: &Layout) {
        self.print = Some(view_min::print(layout));
    }

    /// The step of one frame, after the cards are prepared (`steady`: in an
    /// area the size of the last frame's): snap a dropped floating card
    /// into the zone, let a dragged-away card float, and pin the zone's card
    /// under the view's `room`. Returns whether the layout changed (the
    /// caller prepares the cards again).
    pub(super) fn step(&mut self, engine: &mut Engine, room: Rect, steady: bool) -> Result<bool, String> {
        let mut changed = if steady { self.snap(engine, room)? } else { false };
        changed |= self.pin(engine, room)?;
        self.floats = engine.layout().sections.iter().filter(|s| !is_below(s)).filter_map(|s| Some((s.id.clone(), float_rect(s)?))).collect();
        Ok(changed)
    }

    /// A free floating card that the user moved onto the band joins the zone.
    fn snap(&mut self, engine: &mut Engine, room: Rect) -> Result<bool, String> {
        let layout = engine.layout();
        let moved = layout.sections.iter().filter(|s| !is_below(s)).find(|s| {
            let Some(now) = float_rect(s) else { return false };
            let before = self.floats.iter().find(|(id, _)| *id == s.id).map(|(_, r)| *r);
            before.is_some_and(|b| !same(b, now)) && on_band(room, now)
        });
        let Some(s) = moved else { return Ok(false) };
        let rect = float_rect(s).unwrap_or(Rect::NOTHING);
        let steps = regroup(layout, s, SECTION, rect)?;
        engine.apply(steps)?;
        self.pinned = None;
        Ok(true)
    }

    /// Pin the zone's card under `room`, or let it float when the user
    /// dragged it away from the band.
    fn pin(&mut self, engine: &mut Engine, room: Rect) -> Result<bool, String> {
        let layout = engine.layout();
        let Some(s) = anchored(layout) else {
            self.pinned = None;
            return Ok(false);
        };
        let Some(now) = float_rect(s) else { return Ok(false) };
        let folded = s.collapsed;
        if let Some(pinned) = self.pinned
            && !same(now, pinned)
            && (now.bottom() - pinned.bottom()).abs() > SAME
            && (now.bottom() - room.bottom()).abs() > SNAP
            && !folded
        {
            let steps = regroup(layout, s, &format!("float.{}", s.active.0), now)?;
            engine.apply(steps)?;
            self.pinned = None;
            return Ok(true);
        }
        let fresh = self.pinned.is_none() && s.size == SEED;
        let wanted = if fresh { room.height() * SHARE } else { now.height() };
        let Some(mut target) = zone_rect(room, wanted) else { return Ok(false) };
        if folded {
            // A folded card is its header: keep it on the view's lower edge,
            // at its open size, so it unfolds upward.
            let header = Engine::header_height().max(0.0);
            target = Rect::from_min_size(pos2(target.min.x, room.max.y - header), vec2(target.width(), now.height()));
        }
        if same(now, target) {
            self.pinned = Some(now);
            return Ok(false);
        }
        engine.apply(vec![Mutation::SetFloatingRect {
            section: s.id.clone(),
            origin: Point { x: target.min.x, y: target.min.y },
            size: Size { width: target.width(), height: target.height() },
        }])?;
        self.pinned = anchored(engine.layout()).and_then(float_rect);
        Ok(true)
    }
}

#[cfg(test)]
#[path = "below_view_tests.rs"]
mod tests;
