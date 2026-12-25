//! The panel engine behind the workspace seam (#5229, UI revD slice 3b):
//! SolidCraft's panel runtime and its egui host (`WorkspacePanelHost`) over
//! the `solidcraft-panel-layout` placement model, with our panes as its
//! panels. The host draws the cards, their headers and tabs, and owns the
//! drag, the resize and the close; we give it the pane bodies for each
//! frame and keep the 3D view as the ground that the cards leave free.
//! Only the seam calls this module; no type of it leaves the seam.
//! Layout is view state: never a command, never in the project file.
//! Provenance: our own glue, specced from the public API of the SolidCraft
//! UI kit and panel-layout crates at the pinned rev (MIT OR Apache-2.0);
//! no HSMWorks material involved.

use solidcraft_panel_layout::{
    Availability, ControlId, Direction, EdgeRule, HostCapabilities, HostId, InstanceId, Layout, LayoutAction,
    Mutation, PanelError, PanelFeatures, PanelKind, PanelRegistry, PanelResult, PanelSpec, PanelSurface,
    SideHeightPolicy, Size, ViewportId, WorkspaceId, Zone,
};
use solidcraft_panel_layout::{ActionSink, LayoutService};
use solidcraft_ui_kit::panel_runtime::{
    ContentCommandSink, ContentOwner, ContentServices, ContentSlot, ControllerBinding, FramePanelContent, HostFrame, HostMetrics,
    HostOptions, InAppNativeAdapter, LifecycleEvent, LocalRequest, LocalScope, Motion, Ownership, PanelContext,
    PanelController, PanelLayoutStore, PanelLocalServices, PanelModels, PanelPresentation, PanelRuntime,
    RuntimeEnvironment, WorkspacePanelHost, logical_rect,
};

pub(crate) use super::fonts::{bind_weights, weights_bound};
use super::PaneBody;
use crate::egui_app::shell::Tab;

/// The workspace id of the main window's layout (saved with each setup).
pub(super) const WORKSPACE: &str = "camcraft.main";

/// The panes that are panels, with their kind (the saved name) and their
/// instance id. The viewport is no panel: it is the ground.
const PANELS: [(Tab, &str, &str); 7] = [
    (Tab::Browser, "camcraft.browser", "browser"),
    (Tab::Properties, "camcraft.properties", "properties"),
    (Tab::Machines, "camcraft.machines", "machines"),
    (Tab::AiChat, "camcraft.ai-chat", "ai-chat"),
    (Tab::DebugInfo, "camcraft.debug-info", "debug-info"),
    (Tab::Issues, "camcraft.issues", "issues"),
    (Tab::OperationGraph, "camcraft.operation-graph", "operation-graph"),
];

/// A pane's width bounds as the engine holds them (logical points).
pub(super) const MIN_WIDTH: f32 = 160.0;
pub(super) const MAX_WIDTH: f32 = 900.0;
pub(super) const MIN_HEIGHT: f32 = 120.0;
pub(super) const MAX_HEIGHT: f32 = 4000.0;
/// The default widths of the two side cards: the old split's share at the
/// 1366 pt reference window (the old setups' own widths there), so each
/// page keeps its width (#5228).
pub(super) const BROWSER_WIDTH: f32 = 229.0;
pub(super) const PROPERTIES_WIDTH: f32 = 296.0;
const DEFAULT_HEIGHT: f32 = 600.0;
/// The Issues card (#5503): header, tab row and three rows high; the host's
/// bottom row is full width, so its width bound is the window's.
pub(super) const ISSUES_HEIGHT: f32 = 172.0;
/// #7534: each panel's width bound in the bottom row and in a floating
/// card, so the bottom row spans the whole window for each panel (it was
/// the Issues card's only). The side columns keep `MAX_WIDTH` through the
/// registry's side widths (`registry`).
pub(super) const BOTTOM_MAX_WIDTH: f32 = 10_000.0;

pub(super) fn err(e: &PanelError) -> String {
    format!("{e}")
}

/// The instance id of a pane; `None` for the viewport (and the retired tab).
pub(super) fn instance_of(tab: &Tab) -> Option<InstanceId> {
    PANELS.iter().find(|(t, _, _)| t == tab).and_then(|(_, _, id)| InstanceId::new(*id).ok())
}

pub(super) fn kind_of(tab: &Tab) -> Option<PanelKind> {
    PANELS.iter().find(|(t, _, _)| t == tab).and_then(|(_, kind, _)| PanelKind::new(*kind).ok())
}

/// The pane of an instance id or a kind name.
pub(super) fn tab_of(id: &str) -> Option<Tab> {
    PANELS.iter().find(|(_, kind, inst)| *inst == id || *kind == id).map(|(t, _, _)| t.clone())
}

/// Whether `instance` of `kind` is one of this build's panels: the pair
/// as `PANELS` names it, nothing else.
pub(super) fn is_known(instance: &str, kind: &str) -> bool {
    PANELS.iter().any(|(_, k, i)| *i == instance && *k == kind)
}

fn spec(tab: &Tab, kind: PanelKind) -> PanelSpec {
    let left = matches!(tab, Tab::Browser);
    let bottom = matches!(tab, Tab::Issues);
    let width = if left { BROWSER_WIDTH } else { PROPERTIES_WIDTH };
    let height = if bottom { ISSUES_HEIGHT } else { DEFAULT_HEIGHT };
    let title_key = kind.0.clone();
    PanelSpec {
        kind,
        // An id-shaped key; the card shows the controller's title.
        title_key,
        icon: "list".into(),
        allowed_zones: [Zone::Left, Zone::Right, Zone::Bottom, Zone::Floating].into_iter().collect(),
        default_zone: if bottom { Zone::Bottom } else if left { Zone::Left } else { Zone::Right },
        min_size: Size { width: MIN_WIDTH, height: MIN_HEIGHT },
        default_size: Size { width, height },
        max_size: Size { width: BOTTOM_MAX_WIDTH, height: MAX_HEIGHT },
        edge_rule: EdgeRule::None,
        surface: PanelSurface::FollowZone,
        // One window (the single-OS-window law): no native pop-out.
        features: PanelFeatures { closable: true, collapsible: true, popout: false, tabbable: true, multi_instance: false, ..PanelFeatures::default() },
        side_height_policy: SideHeightPolicy::Fill,
        fixed_bottom_height: None,
        bottom_always_open: false,
        header_actions: Vec::new(),
        text_heavy: false,
    }
}

/// The registry of our panels.
pub(super) fn registry() -> PanelResult<PanelRegistry> {
    let mut registry = PanelRegistry::default();
    for (tab, kind, _) in &PANELS {
        let kind = PanelKind::new(*kind)?;
        registry.register(spec(tab, kind.clone()))?;
        // #7534: a side column stays at most `MAX_WIDTH` wide, as before.
        registry.set_side_widths(&kind, vec![(MIN_WIDTH, MAX_WIDTH)])?;
    }
    Ok(registry)
}

pub(super) fn workspace_id() -> PanelResult<WorkspaceId> {
    WorkspaceId::new(WORKSPACE)
}

/// The retained controller of a pane: its title only. The body is drawn
/// each frame by the shell (`Bridge`), which owns the state it needs.
struct Pane {
    title: &'static str,
}

impl PanelController for Pane {
    fn availability(&self, _owner: &ContentOwner, _models: &dyn PanelModels) -> Availability {
        Availability::Available
    }
    fn update(&mut self, _owner: &ContentOwner, _services: &mut ContentServices<'_>) -> PanelResult<()> {
        Ok(())
    }
    fn presentation(&self) -> PanelPresentation {
        PanelPresentation { title: self.title.to_owned(), icon: "list".into(), status: None, attention: false, actions: Vec::new(), menu_heading: None }
    }
    fn prepare_lifecycle(&self, _event: &LifecycleEvent) -> PanelResult<()> {
        Ok(())
    }
    fn lifecycle(&mut self, _event: &LifecycleEvent) {}
    fn render(&mut self, _slot: ContentSlot, _ui: &mut egui::Ui, _context: &PanelContext, _services: &mut ContentServices<'_>) -> PanelResult<()> {
        Ok(())
    }
    fn action(&mut self, _owner: &ContentOwner, _action: &ControlId, _services: &mut ContentServices<'_>) -> PanelResult<()> {
        Ok(())
    }
}

/// The panes read the State themselves: no model, command or local service
/// passes through the engine.
struct NoModels;
impl PanelModels for NoModels {
    fn read(&self, _owner: &ContentOwner, _key: &str) -> PanelResult<serde_json::Value> {
        Ok(serde_json::Value::Null)
    }
}
struct NoCommands;
impl ContentCommandSink for NoCommands {
    fn execute(&mut self, _owner: &ContentOwner, _command: &str, _input: serde_json::Value) -> PanelResult<serde_json::Value> {
        Ok(serde_json::Value::Null)
    }
}
struct NoLocal;
impl PanelLocalServices for NoLocal {
    fn request(&mut self, scope: &LocalScope, request: LocalRequest) -> PanelResult<()> {
        scope.validate()?;
        request.validate()
    }
    fn release(&mut self, _scope: &LocalScope, _instance: &InstanceId) {}
}
/// The setups are saved by hand (#2339), not on each drag: the store keeps
/// nothing and lets the runtime commit each gesture.
struct NoStore;
impl PanelLayoutStore for NoStore {}

/// The shell's pane bodies as the host's frame content.
struct Bridge<'a, B: PaneBody + ?Sized> {
    body: &'a mut B,
}

impl<B: PaneBody + ?Sized> FramePanelContent for Bridge<'_, B> {
    fn render(
        &mut self,
        slot: ContentSlot,
        ui: &mut egui::Ui,
        context: &PanelContext,
        _content: &mut dyn PanelController,
        _services: &mut ContentServices<'_>,
    ) -> PanelResult<()> {
        if slot == ContentSlot::Body
            && let Some(tab) = tab_of(&context.instance.0)
        {
            // As in the old dock: the body scrolls both ways when a page is
            // larger than its card. The kit already insets the body by its
            // own tokens; the margin only tops that up to the style's
            // window margin, so the card's header costs the page no more
            // height than the old tab bar did.
            let margin = body_margin(ui.style().spacing.window_margin);
            // The Properties pages scroll in their own area, which clips
            // their width: a sideways scroll round them only adds a bar
            // over their fixed bottom row.
            let sideways = !matches!(tab, Tab::Properties);
            egui::ScrollArea::new([sideways, true]).id_salt(("workspace.body", tab.title())).show(ui, |ui| {
                // UX review 4 Dec, finding 1: the page's own scroll shows a
                // solid bar, so the user sees that more is below (egui's
                // floating bar is invisible at rest); its handle takes the
                // text ink, as the kit's resting button fill is flat on the
                // card. This outer scroll stays floating, so a sideways bar
                // never takes the page's bottom row.
                ui.spacing_mut().scroll = egui::style::ScrollStyle { foreground_color: true, ..egui::style::ScrollStyle::solid() };
                egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                    let room = ui.available_rect_before_wrap();
                    ui.expand_to_include_rect(room);
                    self.body.draw(ui, &tab);
                });
            });
        }
        Ok(())
    }
}

/// The margin round a card's page inside the kit's own body inset (its
/// `space_4` at the sides, `space_2` above and below): the style's window
/// margin at the sides, less that inset; none above; and `space_2` below,
/// as the card's rounded lower edge clips the inset's last point.
pub(super) fn body_margin(window: egui::Margin) -> egui::Margin {
    let t = solidcraft_theme::Tokens::get();
    let side = |m: i8| (f32::from(m) - t.space_4).round().clamp(0.0, 127.0) as i8;
    let below = t.space_2.round().clamp(0.0, 127.0) as i8;
    egui::Margin { left: side(window.left), right: side(window.right), top: 0, bottom: below }
}

/// The host's options: our panes draw their own toolbars and have no
/// footer, so the body takes the whole card under the header; the header
/// is one control high (the kit's default is a form header, 4 pt more), so
/// the pages lose as little height to the cards as they can (the Model
/// page's Apply still stands in the card at 1280 x 720).
fn host_options() -> HostOptions {
    let base = HostOptions::default();
    let metrics = HostMetrics { footer_height: 0.0, header_height: base.metrics.control_extent, ..base.metrics };
    HostOptions { content_header_height: 0.0, metrics, ..base }
}

/// The runtime, the host and the services of one workspace.
pub(super) struct Engine {
    runtime: PanelRuntime,
    host: WorkspacePanelHost,
    native: InAppNativeAdapter,
    models: NoModels,
    commands: NoCommands,
    local: NoLocal,
    store: NoStore,
    /// Whether the host's commit already ran once under the modal that is
    /// up now (see `paint`).
    modal_seen: bool,
}

impl Engine {
    /// An engine over `layout`, which the placement model validates.
    pub(super) fn new(layout: Layout) -> Result<Self, String> {
        Self::build(layout).map_err(|e| err(&e))
    }

    fn build(layout: Layout) -> PanelResult<Self> {
        let service = LayoutService::new(registry()?, layout, HostCapabilities::default())?;
        let environment = RuntimeEnvironment {
            workspace: workspace_id()?,
            document: None,
            window: HostId::new("camcraft.window")?,
            viewport: ViewportId::new("camcraft.view")?,
            direction: Direction::Ltr,
            motion: Motion::Reduced,
        };
        let mut runtime = PanelRuntime::new(service, environment)?;
        for (tab, kind, _) in &PANELS {
            let title = tab.title();
            runtime.register(
                PanelKind::new(*kind)?,
                ControllerBinding {
                    ownership: Ownership::Workspace,
                    create: Box::new(move |_instance, _owner| Ok(Box::new(Pane { title }) as Box<dyn PanelController>)),
                },
            )?;
        }
        Ok(Self {
            runtime,
            host: WorkspacePanelHost::new(host_options())?,
            native: InAppNativeAdapter,
            models: NoModels,
            commands: NoCommands,
            local: NoLocal,
            store: NoStore,
            modal_seen: false,
        })
    }

    /// The placement as it stands.
    pub(super) fn layout(&self) -> &Layout {
        self.runtime.layout().layout()
    }

    /// The height of a card's header (a folded card's whole height).
    pub(super) fn header_height() -> f32 {
        host_options().metrics.header_height
    }

    /// Apply `mutations` as one transaction. A refused one changes nothing.
    pub(super) fn apply(&mut self, mutations: Vec<Mutation>) -> Result<(), String> {
        if mutations.is_empty() {
            return Ok(());
        }
        let revision = self.runtime.layout().inspect().revision;
        self.run(LayoutAction::Apply { expected_revision: Some(revision), mutations })
    }

    /// Swap the whole placement (reset, a loaded setup).
    pub(super) fn replace(&mut self, layout: Layout) -> Result<(), String> {
        let revision = self.runtime.layout().inspect().revision;
        self.run(LayoutAction::Replace { expected_revision: Some(revision), layout })
    }

    fn run(&mut self, action: LayoutAction) -> Result<(), String> {
        let Self { runtime, native, models, commands, local, .. } = self;
        let mut services = ContentServices { models: &*models, commands, local };
        runtime.dispatch(action, native, &mut services).map(|_| ()).map_err(|e| err(&e))
    }

    /// The last frame's host layout (cards, tabs, controls), when one drew.
    pub(super) fn frame(&self) -> Option<&HostFrame> {
        self.host.frame()
    }

    /// Lay the cards out in `area` for this frame. Call before `paint`.
    pub(super) fn prepare(&mut self, ctx: &egui::Context, area: egui::Rect, gap: f32) -> Result<(), String> {
        let Self { runtime, host, models, commands, local, store, .. } = self;
        let mut services = ContentServices { models: &*models, commands, local };
        let area = logical_rect(area);
        let mut run = || -> PanelResult<()> {
            runtime.update(&mut services)?;
            host.note_egui_context(ctx, false);
            host.set_gap(gap)?;
            host.set_wide_grab(true);
            host.capture_metrics(runtime, &*models)?;
            host.capture_reservations(runtime, &*store)?;
            host.prepare_in_domain(runtime, area, area, &[])
        };
        run().map_err(|e| err(&e))
    }

    /// Draw the cards into `ui`, each body through `body`, then commit the
    /// gestures of this frame (a drag, a resize, a close, a fold).
    pub(super) fn paint<B: PaneBody + ?Sized>(&mut self, ui: &mut egui::Ui, body: &mut B) -> Result<(), String> {
        if !ui.ctx().fonts(|f| weights_bound(f.definitions())) {
            let fonts = ui.ctx().fonts(|f| f.definitions().clone());
            // The kit's card titles draw in its weight families; a context
            // without them would fail the text layout. Bind them over the
            // fonts in use (they take effect on the next pass) and draw the
            // cards from then on. Fonts that cannot bind them are refused
            // once by name, with no repaint: no blank cards in a busy loop.
            ui.ctx().set_fonts(bind_weights(fonts)?);
            ui.ctx().request_repaint();
            return Ok(());
        }
        let Self { runtime, host, native, models, commands, local, store, modal_seen } = self;
        let mut services = ContentServices { models: &*models, commands, local };
        let painted = host.show_deferred_with_content(ui, runtime, native, &mut services, &mut Bridge { body });
        // While a modal dialog is up the host takes no input; its commit
        // then only cancels a gesture and asks for one more frame, on every
        // frame (the kit's modal rule), so the window would never rest.
        // The commit runs on the modal's first frame (the gesture ends
        // there) and not again until the modal closes.
        let modal = solidcraft_ui_kit::Container::modal_input_blocked(ui.ctx());
        let finished = if modal && *modal_seen { Ok(()) } else { host.finish(ui, runtime, native, &mut services, store) };
        *modal_seen = modal;
        painted.and(finished).map_err(|e| err(&e))
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
