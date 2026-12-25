//! #7534: the 3D view keeps a least size when cards dock round it. After a
//! change of the layout by the user in a window that kept its size (a drag,
//! a resize of a card, a panel that opens), the side columns give back width, widest
//! first, and the full-width bottom row gives back height, until the view
//! is `VIEW_MIN_WIDTH` x `VIEW_MIN_HEIGHT` again, or the cards are at their
//! least size. A change of the window size alone moves nothing: a small
//! window does not take the widths that the user set for a large one.
//! Provenance: our own code over the public API of the panel-layout crate;
//! no HSMWorks material involved.

use std::hash::{Hash, Hasher};

use egui::Rect;
use solidcraft_panel_layout::{Layout, Mutation, SectionLocation, Zone};

use super::engine::{Engine, MIN_HEIGHT, MIN_WIDTH};

/// The least width of the 3D view's room.
pub(crate) const VIEW_MIN_WIDTH: f32 = 320.0;
/// The least height of the 3D view's room.
pub(crate) const VIEW_MIN_HEIGHT: f32 = 200.0;

/// `widths` less `deficit` in all, taken from the widest first and never
/// under `least`. Non-finite inputs give the widths back unchanged.
pub(crate) fn shrink(widths: &[f32], deficit: f32, least: f32) -> Vec<f32> {
    let mut out = widths.to_vec();
    if !deficit.is_finite() || deficit <= 0.0 || !least.is_finite() || out.iter().any(|w| !w.is_finite()) {
        return out;
    }
    let mut left = deficit;
    // Level the widest down toward the next one, a step at a time, so the
    // widths that are given back are shared by the widest columns.
    for _ in 0..out.len().saturating_mul(2).max(1) {
        if left <= 0.0 {
            break;
        }
        let Some(top) = out.iter().copied().fold(None, |m: Option<f32>, w| Some(m.map_or(w, |m| m.max(w)))) else { break };
        if top <= least {
            break;
        }
        let next = out.iter().copied().filter(|w| *w < top - 1e-3).fold(least, f32::max);
        let widest = out.iter().filter(|w| (**w - top).abs() <= 1e-3).count().max(1) as f32;
        let each = ((top - next).min(left / widest)).max(0.0);
        for w in out.iter_mut().filter(|w| (**w - top).abs() <= 1e-3) {
            *w = (*w - each).max(least);
        }
        left -= each * widest;
    }
    out
}

/// A cheap print of what places the cards: the columns' widths and each
/// section's place, size and fold. Two prints differ when the layout moved.
pub(super) fn print(layout: &Layout) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for c in &layout.columns {
        (&c.id.0, c.width.to_bits()).hash(&mut h);
    }
    for s in &layout.sections {
        (&s.id.0, s.location.zone() as u8, s.size.width.to_bits(), s.size.height.to_bits(), s.collapsed, s.tabs.len()).hash(&mut h);
        if let SectionLocation::Floating { origin } = &s.location {
            (origin.x.to_bits(), origin.y.to_bits()).hash(&mut h);
        }
    }
    h.finish()
}

/// Give the view back its least size in `room`. Returns whether the
/// layout changed.
pub(super) fn hold(engine: &mut Engine, room: Rect) -> Result<bool, String> {
    if !room.is_finite() {
        return Ok(false);
    }
    let layout = engine.layout();
    let mut steps = Vec::new();
    let wide = VIEW_MIN_WIDTH - room.width();
    if wide > 0.5 {
        let shown: Vec<_> = layout
            .columns
            .iter()
            .filter(|c| c.zone.side() && layout.sections.iter().any(|s| s.column.as_ref() == Some(&c.id) && !s.collapsed))
            .collect();
        let widths: Vec<f32> = shown.iter().map(|c| c.width).collect();
        for (column, width) in shown.iter().zip(shrink(&widths, wide, MIN_WIDTH)) {
            if (width - column.width).abs() > 0.5 {
                steps.push(Mutation::SetColumnWidth { column: column.id.clone(), width });
            }
        }
    }
    let high = VIEW_MIN_HEIGHT - room.height();
    if high > 0.5 {
        let bottom: Vec<_> = layout.sections.iter().filter(|s| s.location.zone() == Zone::Bottom && !s.collapsed).collect();
        let now = bottom.iter().map(|s| s.size.height).fold(0.0_f32, f32::max);
        let height = (now - high).max(MIN_HEIGHT);
        if now - height > 0.5 {
            for s in bottom {
                steps.push(Mutation::SetBottomHeight { section: s.id.clone(), height });
            }
        }
    }
    if steps.is_empty() {
        return Ok(false);
    }
    engine.apply(steps)?;
    Ok(true)
}
