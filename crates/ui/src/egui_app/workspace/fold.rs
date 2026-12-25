//! Pane folds (#4483, #5230, #5888) on the panel engine (#5229). The fold
//! arrow is the kit's own collapse button on each card; the fact "this
//! card is folded" is the engine's `collapsed` flag, so a saved setup
//! keeps it. #5888: a folded card stays where it is, as SolidCraft's
//! panel host draws it - its header strip (grip, title, the expand
//! arrow) at the top of its column; a click on that arrow opens it there
//! again. No pill: the pill of #5230 went to a corner of the view and named
//! the operation rather than the card. The view takes the room under a
//! folded side card (`cards::view_room`). This module keeps what the
//! engine has no field for - the card's tabs, its active tab and its open
//! width, given back on unfold.
//! - The viewport never folds: it is no panel (the permanence law).
//! - A card stacked with another, a floating or a bottom card folds the
//!   same way, to its header strip.
//!
//! Folds are view state: immediate-mode, never a command, never in the
//! project file.
//! Provenance: our own code, specced from the collapse behaviour of the
//! SolidCraft UI kit's panel runtime (the pinned crate's public API); no
//! HSMWorks material involved.

use solidcraft_panel_layout::{Layout, Mutation, Zone};

use super::engine::{self, Engine};
use super::places;
use crate::egui_app::shell::Tab;

/// One folded side card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PaneFold {
    /// The card's active tab when it folded.
    pub(crate) key: Tab,
    /// The card's tabs, in their order.
    pub(crate) tabs: Vec<Tab>,
    /// The card's open width, put back on unfold.
    pub(crate) width: f32,
}

/// Whether `zone` is a side column (a side card keeps its open width here).
fn is_side(zone: Zone) -> bool {
    matches!(zone, Zone::Left | Zone::Right)
}

/// Whether the side card `s` is the only card of its column. A card
/// stacked over or under another keeps the kit's own collapse (its header
/// strip in the column), as a stacked pane always folded to its tab bar.
fn alone_in_column(layout: &Layout, s: &solidcraft_panel_layout::Section) -> bool {
    s.column.as_ref().is_some_and(|c| layout.sections.iter().filter(|o| o.column.as_ref() == Some(c)).count() == 1)
}

/// The tabs of a section, as panes.
fn tabs_of(ids: &[solidcraft_panel_layout::InstanceId]) -> Vec<Tab> {
    ids.iter().filter_map(|i| engine::tab_of(&i.0)).collect()
}

/// Fold the docked card that holds `tab`, the way its collapse button
/// does. The viewport (and a closed or floating pane) refuses. Returns
/// whether the card is folded now.
pub(super) fn fold(engine: &mut Engine, folds: &[PaneFold], tab: &Tab) -> Result<bool, String> {
    if folds.iter().any(|f| f.tabs.contains(tab)) {
        return Ok(true);
    }
    let Some(s) = places::section_of(engine.layout(), tab) else { return Ok(false) };
    if !s.location.zone().docked() {
        return Ok(false);
    }
    if s.collapsed {
        return Ok(true);
    }
    let section = s.id.clone();
    engine.apply(vec![Mutation::Collapse { section, collapsed: true }])?;
    Ok(true)
}

/// Whether the card that holds `tab` is folded.
pub(super) fn is_folded(layout: &Layout, folds: &[PaneFold], tab: &Tab) -> bool {
    folds.iter().any(|f| f.tabs.contains(tab)) || places::section_of(layout, tab).is_some_and(|s| s.collapsed)
}

/// Put the card back into the engine: each tab reopens at the place the
/// engine remembered for it (the engine restores the collapsed flag).
fn bring_back(engine: &mut Engine, fold: &PaneFold) -> Result<(), String> {
    for tab in &fold.tabs {
        if places::is_open(engine.layout(), tab) {
            continue;
        }
        let (Some(kind), Some(instance)) = (engine::kind_of(tab), engine::instance_of(tab)) else { continue };
        engine.apply(vec![Mutation::Open { kind, instance, destination: None }])?;
    }
    Ok(())
}

/// Unfold the card of `fold`: back in the engine, open, its active tab
/// active, at its open width.
fn open_again(engine: &mut Engine, fold: &PaneFold) -> Result<(), String> {
    bring_back(engine, fold)?;
    let layout = engine.layout();
    let Some(s) = places::section_of(layout, &fold.key) else { return Ok(()) };
    let mut steps = vec![Mutation::Collapse { section: s.id.clone(), collapsed: false }];
    if let Some(instance) = engine::instance_of(&fold.key) {
        steps.push(Mutation::Activate { instance });
    }
    engine.apply(steps)?;
    // The width is best effort: a window too narrow for the stored width
    // keeps the engine's own.
    if let Some(s) = places::section_of(engine.layout(), &fold.key)
        && let Some(column) = s.column.clone()
        && engine.apply(vec![Mutation::SetColumnWidth { column, width: fold.width }]).is_err()
    {
        diag_info!("pane fold: the open width {} does not fit; the engine keeps its own", fold.width);
    }
    Ok(())
}

/// Unfold the card that holds `tab` and give it its open width back.
pub(super) fn unfold(engine: &mut Engine, folds: &mut Vec<PaneFold>, tab: &Tab) -> Result<(), String> {
    if let Some(at) = folds.iter().position(|f| f.tabs.contains(tab)) {
        let fold = folds.remove(at);
        return open_again(engine, &fold);
    }
    let Some(s) = places::section_of(engine.layout(), tab).filter(|s| s.collapsed) else { return Ok(()) };
    let section = s.id.clone();
    engine.apply(vec![Mutation::Collapse { section, collapsed: false }])
}

/// Drop `tab` from the folds (View > Panels closed it while folded).
/// Returns whether a fold held it.
pub(super) fn forget(folds: &mut Vec<PaneFold>, tab: &Tab) -> bool {
    let Some(at) = folds.iter().position(|f| f.tabs.contains(tab)) else { return false };
    let fold = &mut folds[at];
    fold.tabs.retain(|t| t != tab);
    if fold.tabs.is_empty() {
        folds.remove(at);
    } else if fold.key == *tab {
        fold.key = fold.tabs[0].clone();
    }
    true
}

/// The fold law, once a frame before the cards lay out. Each collapsed
/// docked side card is recorded with its open width; it stays in the
/// engine as its header strip, where it was (#5888). A card that the
/// kit's own button unfolded gets its width back. Returns whether anything
/// moved, so the shell asks for one more frame.
pub(super) fn settle(engine: &mut Engine, folds: &mut Vec<PaneFold>) -> Result<bool, String> {
    let mut moved = false;
    // Record each newly collapsed side card.
    let collapsed: Vec<PaneFold> = engine
        .layout()
        .sections
        .iter()
        .filter(|s| s.collapsed)
        .filter(|s| alone_in_column(engine.layout(), s) && is_side(s.location.zone()))
        .filter_map(|s| {
            let key = engine::tab_of(&s.active.0)?;
            let width = places::column_width(engine.layout(), s).unwrap_or(s.size.width);
            Some(PaneFold { key, tabs: tabs_of(&s.tabs), width })
        })
        .collect();
    for fold in collapsed {
        if !folds.iter().any(|f| f.key == fold.key) {
            folds.push(fold);
            moved = true;
        }
    }
    let mut keep = Vec::with_capacity(folds.len());
    for fold in std::mem::take(folds) {
        if !places::is_open(engine.layout(), &fold.key) {
            // Closed by its own close while folded: a closed pane forgets
            // its fold, and a reopened one starts open.
            moved = true;
            continue;
        }
        if places::section_of(engine.layout(), &fold.key).is_some_and(|s| !s.collapsed) {
            // Unfolded by the kit's own button: the open width comes back.
            open_again(engine, &fold)?;
            moved = true;
            continue;
        }
        keep.push(fold);
    }
    *folds = keep;
    Ok(moved)
}

/// A copy of `layout` for a saved setup: each folded card back in the
/// engine, collapsed, at its open width - so a load unfolds it to the
/// width it had (#4483).
pub(super) fn saved_copy(layout: &Layout, folds: &[PaneFold]) -> Result<Layout, String> {
    if folds.is_empty() {
        return Ok(layout.clone());
    }
    let mut copy = Engine::new(layout.clone())?;
    for fold in folds {
        bring_back(&mut copy, fold)?;
        if let Some(s) = places::section_of(copy.layout(), &fold.key)
            && let Some(column) = s.column.clone()
            && copy.apply(vec![Mutation::SetColumnWidth { column, width: fold.width }]).is_err()
        {
            diag_info!("pane fold: the open width {} does not fit the saved column", fold.width);
        }
    }
    Ok(copy.layout().clone())
}
