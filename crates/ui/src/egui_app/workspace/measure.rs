//! Where the panes are, as the last frame laid them out (#5228, engine
//! #5229): the cards, their bodies, and the view's room. Read by checks,
//! overlays and the tests; engine-free in its signatures.
//! Provenance: our own code; no HSMWorks material involved.

use egui::Rect;
use solidcraft_ui_kit::panel_runtime::{HostSection, egui_rect};

use super::engine::{self, Engine};
use super::{places, PaneRect, Workspace};
use crate::egui_app::shell::Tab;
use crate::state::PanelsOpen;

impl Workspace {
    /// The closable panels' presence, for the checkmarks of View > Panels.
    pub(crate) fn panels_open(&self) -> PanelsOpen {
        PanelsOpen {
            browser: self.is_open(&Tab::Browser),
            properties: self.is_open(&Tab::Properties),
            ai_chat: self.is_open(&Tab::AiChat),
            operation_graph: self.is_open(&Tab::OperationGraph),
        }
    }

    /// The cards of the last frame, then the view.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn rects(&self) -> Vec<PaneRect> {
        let mut out: Vec<PaneRect> = self
            .engine
            .as_ref()
            .and_then(Engine::frame)
            .map(|f| {
                f.layout
                    .sections
                    .iter()
                    .filter_map(|s| {
                        let card = egui_rect(s.outer);
                        Some(PaneRect {
                            tab: engine::tab_of(&s.instance.0)?,
                            card,
                            body: s.body.map_or(card, egui_rect),
                            folded: s.collapsed,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if self.view.is_positive() {
            out.push(PaneRect { tab: Tab::Viewport, card: self.view, body: self.view, folded: false });
        }
        out
    }

    /// The card of the section that holds `tab` in the last frame.
    fn host_section(&self, tab: &Tab) -> Option<&HostSection> {
        let engine = self.engine.as_ref()?;
        let section = places::section_of(engine.layout(), tab)?.id.clone();
        engine.frame()?.layout.sections.iter().find(|s| s.section == section)
    }

    /// The card that holds `tab` (header and body), if laid out. Docked or
    /// floating; the view's room for the view.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn rect_of(&self, tab: &Tab) -> Option<Rect> {
        if matches!(tab, Tab::Viewport) {
            return self.view.is_positive().then_some(self.view);
        }
        self.host_section(tab).map(|s| egui_rect(s.outer))
    }

    /// The body of the card that holds `tab` (under its header).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn body_of(&self, tab: &Tab) -> Option<Rect> {
        if matches!(tab, Tab::Viewport) {
            return self.rect_of(tab);
        }
        self.host_section(tab).map(|s| s.body.map_or(egui_rect(s.outer), egui_rect))
    }

    /// Whether `a` and `b` are tabs of one card.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn same_pane(&self, a: &Tab, b: &Tab) -> bool {
        let Some(l) = self.layout() else { return false };
        match (places::section_of(l, a), places::section_of(l, b)) {
            (Some(x), Some(y)) => x.id == y.id,
            _ => false,
        }
    }

}
