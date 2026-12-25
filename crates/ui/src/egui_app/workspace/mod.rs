//! The workspace layout seam (#5228, UI revD slice 3). The shell, the
//! View door and the tests call only this module to open, close, fold,
//! reset, measure, save, load and draw the panes. The seam's types are our
//! own (`Workspace`, `Tab`, `PaneBody`, `PaneRect`, egui's `Rect`); no
//! file outside it names the panel engine.
//! #5229 (slice 3b): the engine is SolidCraft's panel runtime and its egui
//! host over `solidcraft-panel-layout` (`engine`); the cards, their tabs,
//! the drag and the resize are the kit's. The 3D view is no card: it is
//! the ground the cards leave free. Saved setups of the egui_dock era load
//! through a one-way converter (`convert`).
//! Layout is view state - immediate-mode, never a command, never written
//! to the project file.
//! Provenance: our own code, specced from our design note on the panel
//! layout check (2026-12-02, section 6) and the public API of the
//! SolidCraft UI kit and panel-layout crates; no HSMWorks material involved.

mod below_view;
mod cards;
mod convert;
mod engine;
mod fonts;
// #853 Part 2: bundled CJK face on the SolidCraft UI kit.
pub(crate) mod cjk_fonts;
pub(crate) use engine::{bind_weights, weights_bound};
mod fold;
mod fold_header;
pub(crate) mod fold_state;
mod issues_fold;
pub(crate) mod issues_tip;
mod measure;
mod places;
mod setups;
pub(crate) use setups::keep_at_close;
mod view_min;
#[cfg(test)]
mod convert_tests;
#[cfg(test)]
mod test_hooks;
#[cfg(test)]
pub(crate) use test_hooks::{old_setup, Chrome, PaneSnapshot, Side};

#[cfg(test)]
pub(crate) use cards::CARD_GAP;
#[cfg(test)]
pub(crate) use view_min::{VIEW_MIN_HEIGHT, VIEW_MIN_WIDTH};
pub(crate) use fold::PaneFold;
pub(crate) use cards::shadow as card_shadow;
#[cfg(test)]
pub(crate) use places::closeable;

use egui::Rect;
use solidcraft_panel_layout::Layout;

use crate::state::{LayoutRequest, State};

use super::shell::Tab;
use super::theme::Tokens;
use engine::Engine;

/// What the default Properties card takes at the right of the window: its
/// width and the workspace's edge (the central panel's margin and inset),
/// for a window that opens beside it (#3897).
pub(crate) const PROPERTIES_ROOM: f32 = engine::PROPERTIES_WIDTH + 16.0;

/// The shell's pane bodies, as the seam asks for them: one call for each
/// pane that draws this frame, inside that pane's card (the view in its
/// room).
pub(crate) trait PaneBody {
    fn draw(&mut self, ui: &mut egui::Ui, tab: &Tab);

    /// The picture that is the ground under the cards (#5354): the 3D
    /// view's target, drawn over the whole of `ground_of`. `None` keeps
    /// the plain viewport colour.
    fn ground(&self) -> Option<egui::TextureId> {
        None
    }
}

/// The workspace ground in `ui` (the central panel, its margin included):
/// the area the 3D view covers under the cards (#5354).
pub(crate) fn ground_of(ui: &egui::Ui) -> Rect {
    cards::ground_of(ui)
}

/// One pane of the window as the last frame laid it out: its active tab,
/// its whole card (header and body), its body, and whether it is folded.
/// The view is one too: its card and body are its room.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct PaneRect {
    pub(crate) tab: Tab,
    pub(crate) card: Rect,
    pub(crate) body: Rect,
    pub(crate) folded: bool,
}

/// The panes of the window: where each is, which is open, which is folded.
pub(crate) struct Workspace {
    /// `None` only when the engine refused even the default layout: the
    /// view then fills the window and the status line says why.
    engine: Option<Engine>,
    folds: Vec<PaneFold>,
    /// The view's room as the last frame laid it out.
    view: Rect,
    /// The engine's last refusal, logged once.
    refusal: Option<String>,
    /// A refusal not yet on the status line.
    tell: Option<String>,
    /// Whether the last settle saw the Simulate tab (#5506).
    on_simulate: bool,
    /// The Issues pill's kit state (#5953): view state, never saved.
    issues_pill: solidcraft_ui_kit::StatusPresentation,
    /// The card below the view (#7534): frame memory, never saved.
    zone: below_view::BelowView,
}

impl Workspace {
    fn over(layout: Result<Layout, String>) -> Self {
        let mut refusal = None;
        let engine = match layout.and_then(Engine::new) {
            Ok(e) => Some(e),
            Err(why) => {
                diag_warn!("the panel layout is refused: {why}");
                refusal = Some(why);
                None
            }
        };
        Self {
            engine,
            folds: Vec::new(),
            view: Rect::NOTHING,
            tell: refusal.clone(),
            refusal,
            on_simulate: false,
            issues_pill: Default::default(),
            zone: Default::default(),
        }
    }

    /// The default layout: Browser | view | Properties.
    pub(crate) fn default_layout() -> Self {
        Self::over(places::default_layout())
    }

    /// The layout the window starts with (#2339): the last setup the user
    /// saved or loaded, when auto-load is on and it reads back; otherwise
    /// the default, with the refusal on the status line.
    pub(crate) fn start(state: &mut State) -> Self {
        match setups::start_layout(state) {
            Some(layout) => Self::over(Ok(layout)),
            None => Self::default_layout(),
        }
    }

    /// Note a refusal of the engine: once in the log, on the status line.
    fn note(&mut self, result: Result<(), String>) {
        if result.is_ok() {
            self.refusal = None;
        }
        if let Err(why) = result
            && self.refusal.as_ref() != Some(&why)
        {
            diag_warn!("panel layout: {why}");
            self.tell = Some(why.clone());
            self.refusal = Some(why);
        }
    }

    fn layout(&self) -> Option<&Layout> {
        self.engine.as_ref().map(Engine::layout)
    }

    /// Swap the whole placement (a loaded setup). The folds start over:
    /// the fold law reads them from the collapsed cards.
    fn replace(&mut self, layout: Layout) -> Result<(), String> {
        self.folds.clear();
        self.zone.forget();
        match self.engine.as_mut() {
            Some(e) => e.replace(layout),
            None => {
                *self = Self::over(Ok(layout));
                self.refusal.clone().map_or(Ok(()), Err)
            }
        }
    }

    /// The default layout back, every card unfolded.
    fn reset(&mut self) {
        self.folds.clear();
        self.zone.forget();
        let result = places::default_layout().and_then(|l| match self.engine.as_mut() {
            Some(e) => e.replace(l),
            None => Err(String::from("no panel engine")),
        });
        if result.is_err() {
            *self = Self::default_layout();
        }
    }

    /// Whether `tab` is in the workspace - docked, floating or folded. The
    /// view always is.
    pub(crate) fn is_open(&self, tab: &Tab) -> bool {
        matches!(tab, Tab::Viewport)
            || self.folds.iter().any(|f| f.tabs.contains(tab))
            || self.layout().is_some_and(|l| places::is_open(l, tab))
    }

    /// Whether `tab` draws this frame (#667): open, the active tab of its
    /// card, and that card not folded.
    pub(crate) fn is_shown(&self, tab: &Tab) -> bool {
        matches!(tab, Tab::Viewport) || self.layout().is_some_and(|l| places::is_shown(l, tab))
    }

    /// Carry out one View-door ask: show, toggle or reset.
    pub(crate) fn apply(&mut self, req: LayoutRequest) {
        let tab = match req {
            LayoutRequest::Reset => {
                self.reset();
                return;
            }
            LayoutRequest::Show(p) | LayoutRequest::Toggle(p) => places::tab_of_panel(p),
            LayoutRequest::ToggleDebugInfo => Tab::DebugInfo,
        };
        let toggle = !matches!(req, LayoutRequest::Show(_));
        if toggle && self.is_open(&tab) {
            self.close(&tab);
        } else {
            self.show_tab(&tab);
        }
    }

    fn show_tab(&mut self, tab: &Tab) {
        let Some(engine) = self.engine.as_mut() else { return };
        let mut result = Ok(());
        if self.folds.iter().any(|f| f.tabs.contains(tab)) {
            result = fold::unfold(engine, &mut self.folds, tab);
        }
        let result = result.and_then(|()| places::show(engine, tab));
        self.note(result);
    }

    /// Take `tab` out, as its card's close does. The viewport refuses.
    pub(crate) fn close(&mut self, tab: &Tab) {
        if fold::forget(&mut self.folds, tab) {
            return;
        }
        let Some(engine) = self.engine.as_mut() else { return };
        let result = places::close(engine, tab);
        self.note(result);
    }

    /// The shell's per-frame step: land any pending ask, then mirror the
    /// panes into `state.panels_open`. Called before the ribbon draws (so
    /// its checkmarks are current) and after (so a click lands before the
    /// cards lay out this same frame).
    pub(crate) fn settle(&mut self, state: &mut State) {
        if let Some(req) = state.layout_request.take() {
            self.apply(req);
        }
        // #2339: the Panel setups window files one ask; the layout is
        // read or swapped here, where the shell keeps it.
        if let Some(ask) = state.panel_setup_ask.take() {
            setups::apply_ask(state, self, ask);
        }
        self.fold_issues_on_simulate(state);
        // #5887: a failed generation, or a click on a Browser row's
        // "failed" word, opens the Issues card at that operation's row. The
        // card is a layout change: it takes no focus from a text field.
        if let Some(name) = state.issues_view.reveal.take() {
            self.unfold(&Tab::Issues);
            state.issues_view.arrive(name);
        }
        // #7534: the Operation graph panel is not built while its setting
        // is off: a saved panel setup or a stale ask cannot keep it open.
        if !state.debug_op_graph && self.is_open(&Tab::OperationGraph) {
            self.close(&Tab::OperationGraph);
        }
        state.panels_open = self.panels_open();
        // #2262: the card's own close takes the panel away too, so the
        // flag follows.
        state.debug_info_open = self.is_open(&Tab::DebugInfo);
    }

    /// #5506 (`docs/decisions/5506-playback-card.md`; the pill is
    /// `docs/decisions/5503-issues-card.md`): the Issues card folds to its pill
    /// when the Simulate tab opens, so the playback card has the bottom of
    /// the view. Only on the switch: a click on the pill brings the card
    /// back on the Simulate tab, and the counts stay on the pill.
    fn fold_issues_on_simulate(&mut self, state: &State) {
        let machine = camcraft_app::machine::kind_of(&state.world);
        let on = state.ribbon_view.active(machine) == crate::ribbon_tabs::WorkTab::Simulate;
        if on && !self.on_simulate && self.engine.as_ref().is_some_and(|e| !issues_fold::is_pilled(e)) {
            // Fold, not close: the card keeps its place and size for the pill.
            self.fold(&Tab::Issues);
        }
        self.on_simulate = on;
    }

    /// Fold the docked card that holds `tab`, the way its collapse button
    /// does. The viewport refuses. Returns whether the card is folded now.
    pub(crate) fn fold(&mut self, tab: &Tab) -> bool {
        let Some(engine) = self.engine.as_mut() else { return false };
        match fold::fold(engine, &self.folds, tab) {
            Ok(folded) => folded,
            Err(why) => {
                self.note(Err(why));
                false
            }
        }
    }

    /// Unfold the card that holds `tab` and give it its open width back.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn unfold(&mut self, tab: &Tab) {
        let Some(engine) = self.engine.as_mut() else { return };
        // #5503: the folded Issues card is out of the engine: show it.
        let result = if *tab == Tab::Issues { places::show(engine, tab) } else { fold::unfold(engine, &mut self.folds, tab) };
        self.note(result);
    }

    /// Whether the card that holds `tab` is folded.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn is_folded(&self, tab: &Tab) -> bool {
        if *tab == Tab::Issues {
            return self.engine.as_ref().is_some_and(issues_fold::is_pilled);
        }
        self.layout().is_some_and(|l| fold::is_folded(l, &self.folds, tab))
    }

    /// The folded side cards, for the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn folds(&self) -> &[PaneFold] {
        &self.folds
    }

    /// The fold law (#4483), once a frame before the cards lay out.
    /// Returns whether the shell must ask for one more frame.
    pub(crate) fn hold_folds(&mut self) -> bool {
        let Some(engine) = self.engine.as_mut() else { return false };
        match fold::settle(engine, &mut self.folds).and_then(|m| Ok(issues_fold::settle(engine)? || m)) {
            Ok(moved) => moved,
            Err(why) => {
                self.note(Err(why));
                false
            }
        }
    }

    /// The whole arrangement as one JSON value for a saved setup (#2339),
    /// folded cards at their open width (#4483).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn save(&self) -> Result<serde_json::Value, String> {
        setups::encode_setup(self)
    }

    /// Read a saved arrangement back - this build's, or an older build's
    /// through the converter. A shape neither knows is refused by name.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn load(value: &serde_json::Value) -> Result<Self, String> {
        let layout = setups::decode_setup(value)?;
        let ws = Self::over(Ok(layout));
        match &ws.refusal {
            Some(why) => Err(why.clone()),
            None => Ok(ws),
        }
    }

    /// Draw the view in its room and the cards over it, each body through
    /// `body`. A refusal of the engine goes to the status line; the view
    /// still draws.
    pub(crate) fn show<B: PaneBody + ?Sized>(&mut self, ui: &mut egui::Ui, pal: &Tokens, body: &mut B) {
        let Some(engine) = self.engine.as_mut() else {
            self.view = ui.max_rect();
            body.draw(ui, &Tab::Viewport);
            return;
        };
        let (room, painted) = cards::show(ui, engine, pal, body, &mut self.zone);
        self.view = room;
        self.note(painted);
    }

    /// The Issues pill while its card is folded (#5503), after the cards
    /// drew, and the engine's last refusal on the status line. A folded side
    /// card draws no pill (#5888): it stays at its place as its header
    /// strip, which says the card's state (`fold_header`).
    pub(crate) fn chips(&mut self, ui: &mut egui::Ui, state: &mut State, pal: &Tokens) {
        if let Some(why) = self.tell.take() {
            state.fail("Panel layout", "panel layout refused", why);
        } else if self.refusal.is_none() {
            state.clear_reason("Panel layout");
        }
        let Some(engine) = self.engine.as_mut() else { return };
        fold_header::paint(ui, engine, state, pal);
        // #5503: the Issues pill at the lower left, while its card is folded.
        let _pill_span = crate::frame_cost::span("ui/issues.pill");
        if let Err(why) = issues_fold::pill(ui, engine, state, &mut self.issues_pill, pal) {
            self.note(Err(why));
        }
    }
}
