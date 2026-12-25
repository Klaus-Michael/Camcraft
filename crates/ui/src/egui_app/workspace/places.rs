//! The placement law of the panes, behind the workspace seam (#5229): the
//! default layout (Browser left, Properties right, the view the ground
//! between), the permanence law and the asks of View > Panels (open, close,
//! toggle, reset) as panel-layout mutations. Layout is view state -
//! immediate-mode, never a command, never written to the project file.
//! Provenance: our own code (the rules of #287, #667 and #5228, moved from
//! the old dock seam), specced from the panel-layout crate's public API;
//! no HSMWorks material involved.

use solidcraft_panel_layout::{
    Destination, InstanceId, Layout, Mutation, SectionId, SectionLocation, Section, Size, Zone,
};

use super::below_view;
use super::engine::{self, Engine, BROWSER_WIDTH, ISSUES_HEIGHT, PROPERTIES_WIDTH};
use crate::egui_app::shell::Tab;
use crate::state::Panel;

/// A new card's height before the column fills it (the side columns fill
/// their height; the number only seeds the section).
const SEED_HEIGHT: f32 = 600.0;

/// The permanence law: the viewport never closes, never floats and never
/// folds - it is no panel at all, but the ground the cards leave free.
pub(crate) fn closeable(tab: &Tab) -> bool {
    !matches!(tab, Tab::Viewport)
}

pub(super) fn tab_of_panel(p: Panel) -> Tab {
    match p {
        Panel::Browser => Tab::Browser,
        Panel::Properties => Tab::Properties,
        Panel::AiChat => Tab::AiChat,
        Panel::OperationGraph => Tab::OperationGraph,
    }
}

fn section_id(name: &str) -> Result<SectionId, String> {
    SectionId::new(name).map_err(|e| engine::err(&e))
}

fn id(tab: &Tab) -> Result<InstanceId, String> {
    engine::instance_of(tab).ok_or_else(|| format!("{} is not a panel", tab.title()))
}

fn new_section(tab: &Tab, layout: &Layout, name: &str) -> Result<Mutation, String> {
    let (zone, width, height) = match tab {
        Tab::Browser => (Zone::Left, BROWSER_WIDTH, SEED_HEIGHT),
        // #5503: the Issues card is the bottom card under the view.
        Tab::Issues => (Zone::Bottom, PROPERTIES_WIDTH, ISSUES_HEIGHT),
        _ => (Zone::Right, PROPERTIES_WIDTH, SEED_HEIGHT),
    };
    Ok(Mutation::Open {
        kind: engine::kind_of(tab).ok_or_else(|| format!("{} is not a panel", tab.title()))?,
        instance: id(tab)?,
        destination: Some(Destination::NewSection {
            section: section_id(name)?,
            index: layout.sections.len(),
            location: SectionLocation::Dock { zone },
            size: Size { width, height },
        }),
    })
}

/// The default layout: the Browser card at the left, the Properties card
/// at the right, the view between them. The Issues card (#5503) starts
/// folded to its pill at the view's lower left: open, the host's bottom
/// row takes its height from both side cards.
pub(super) fn default_layout() -> Result<Layout, String> {
    let empty = Layout::empty(engine::workspace_id().map_err(|e| engine::err(&e))?);
    let mut fresh = Engine::new(empty)?;
    let browser = new_section(&Tab::Browser, fresh.layout(), "left")?;
    fresh.apply(vec![browser])?;
    let props = new_section(&Tab::Properties, fresh.layout(), "right")?;
    fresh.apply(vec![props])?;
    Ok(fresh.layout().clone())
}

/// Whether the engine holds `tab` open - docked or floating.
pub(super) fn is_open(layout: &Layout, tab: &Tab) -> bool {
    engine::instance_of(tab).is_some_and(|i| layout.instance(&i).is_ok_and(|p| p.requested_open))
}

/// The section (card) that holds the open `tab`.
pub(super) fn section_of<'a>(layout: &'a Layout, tab: &Tab) -> Option<&'a Section> {
    let i = engine::instance_of(tab)?;
    if !is_open(layout, tab) {
        return None;
    }
    layout.containing(&i).ok()
}

/// Whether `tab` draws this frame (#667): open, the active tab of its
/// card, and that card not folded.
pub(super) fn is_shown(layout: &Layout, tab: &Tab) -> bool {
    let Some(i) = engine::instance_of(tab) else { return false };
    section_of(layout, tab).is_some_and(|s| s.active == i && !s.collapsed)
}

/// The width of the column that holds the docked side card `s`.
pub(super) fn column_width(layout: &Layout, s: &Section) -> Option<f32> {
    let column = s.column.as_ref()?;
    layout.column(column).ok().map(|c| c.width)
}

/// Bring a closed panel back. #287: AI Chat and Debug info open
/// as a tab beside Properties when that is open (same side, same width);
/// otherwise a panel comes back where it was closed, or at its default
/// side the first time. #7534: the Operation graph opens below the 3D view,
/// wide and low, and never as a column that narrows the view.
fn reopen(engine: &mut Engine, tab: &Tab) -> Result<(), String> {
    let layout = engine.layout();
    if is_open(layout, tab) {
        return Ok(());
    }
    if matches!(tab, Tab::OperationGraph) {
        return below_view::open(engine, tab).map(|_| ());
    }
    let kind = engine::kind_of(tab).ok_or_else(|| format!("{} is not a panel", tab.title()))?;
    let instance = id(tab)?;
    let beside = matches!(tab, Tab::AiChat | Tab::DebugInfo)
        .then(|| section_of(layout, &Tab::Properties))
        .flatten()
        .map(|s| Destination::JoinTab { section: s.id.clone(), index: s.tabs.len() });
    let open = match beside {
        Some(destination) => Mutation::Open { kind, instance, destination: Some(destination) },
        None if layout.instance(&instance).is_ok() => Mutation::Open { kind, instance, destination: None },
        None => new_section(tab, layout, &format!("card.{}", instance.0))?,
    };
    engine.apply(vec![open])
}

/// Show `tab`: open it, make it the active tab of its card, and unfold
/// that card.
pub(super) fn show(engine: &mut Engine, tab: &Tab) -> Result<(), String> {
    reopen(engine, tab)?;
    let instance = id(tab)?;
    let mut steps = vec![Mutation::Activate { instance }];
    if let Some(s) = section_of(engine.layout(), tab).filter(|s| s.collapsed) {
        steps.push(Mutation::Collapse { section: s.id.clone(), collapsed: false });
    }
    engine.apply(steps)
}

/// Take `tab` out, as its card's close does. The viewport refuses.
pub(super) fn close(engine: &mut Engine, tab: &Tab) -> Result<(), String> {
    if !closeable(tab) || !is_open(engine.layout(), tab) {
        return Ok(());
    }
    engine.apply(vec![Mutation::Close { instance: id(tab)? }])
}
