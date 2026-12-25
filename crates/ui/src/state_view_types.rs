//! The view-side state types: display mode, hover, simulation, panels and targets (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

/// How the viewport paints solid geometry. View state - like the camera
/// and [`GeoPick`], never a command; a kept preference since #2818, never
/// in the project file. The wire is
/// always the same feature-edge set (`geometry::feature`, crease and
/// boundary); the modes differ in what happens *behind* it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayMode {
    /// Flat-shaded faces with the CAD wire over them - the default look.
    #[default]
    ShadedEdges,
    /// Flat-shaded faces only (#2818): no wire on the model or the stock.
    Shaded,
    /// Wireframe only: faces go to the depth buffer and nowhere else, so
    /// the model reads as a hidden-line drawing; the stock - never a
    /// surface you trust to occlude anything - draws as its full wire.
    Wireframe,
    /// Shaded with the wire, and the edges behind the faces draw too, in a
    /// lighter tone (#2818).
    ShadedHiddenEdges,
    /// Wireframe with no hidden-line removal (#2636): each edge draws,
    /// front and back, and no face goes to the depth buffer, so the model
    /// hides nothing behind it.
    WireframeSeeThrough,
}

/// The thing under the cursor, from the viewport hover pass: the named
/// entity, the facet index the raycast resolved (into `model::facets_of`'s
/// order for that entity), and - in Face/Edge pick mode - the feature the
/// hover resolves to, so the highlight draws the face boundary loops or the
/// chain instead of one triangle. Ephemeral view state, not a command
/// (AGENTS.md) - it only drives the screen-space highlight, never selection.
#[derive(Clone, Debug, PartialEq)]
pub struct HoverHit {
    pub entity: String,
    pub facet: usize,
    pub feature: Option<FeatureSel>,
}

/// M1.7c move-simulation playhead. View state like the camera and
/// [`DisplayMode`] - never a command, never saved (AGENTS.md exempts
/// playback position explicitly). The timeline itself is not stored
/// here: the viewport pass rebuilds it from the world every frame, so
/// a document switch needs no reset - the same `t` simply indexes the
/// new program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sim {
    /// Playhead, seconds into the script.
    pub t: f64,
    pub playing: bool,
    /// Playback multiplier; real programs run minutes, so watching one
    /// at 1× is not a workflow - 1/2/4/8 are the transport's entries.
    pub speed: f64,
}

impl Sim {
    /// Arm the simulation at the start of the timeline, playing.
    #[must_use]
    pub fn new() -> Self {
        Self {
            t: 0.0,
            playing: true,
            speed: 1.0,
        }
    }

    /// The playback law, pure so the ui tests pin it deterministically
    /// (frames under the harness advance by ~0): time moves only while
    /// playing, clamps at the timeline's end, and stops there - no
    /// wrap. Pathological seconds (NaN dt or total) freeze the
    /// playhead rather than poison it.
    pub fn advance(&mut self, dt: f64, total: f64) {
        if !self.playing || !(dt.is_finite() && total.is_finite()) {
            return;
        }
        self.t = (self.t + dt.max(0.0) * self.speed.max(0.0)).min(total.max(0.0));
        if self.t >= total {
            self.playing = false;
        }
    }
}

impl Default for Sim {
    fn default() -> Self {
        Self::new()
    }
}

/// The M1.7d G-code viewer's content: the program one successful post
/// wrote, plus its scroll cursor. Unlike [`Sim`] - which is a clock over
/// live toolpaths and rebuilds itself every frame - this holds frozen
/// evidence of one specific file, so a document switch retires it (New
/// and Open clear it; an in-document edit does not: the program still
/// truthfully says what was posted, and re-posting replaces it).
#[derive(Clone, Debug)]
pub struct PostView {
    /// The file the program went to - the window's title.
    pub path: std::path::PathBuf,
    pub program: String,
    /// Per program line, the world position of the move it writes
    /// (`posting::Posted::line_pos`).
    pub line_pos: Vec<Option<[f64; 3]>>,
    /// Window visibility (egui::Window::open).
    pub open: bool,
    /// Sync cursor: the program line at the viewer's middle. Immediate
    /// view state like the playhead (AGENTS.md), written by the window's
    /// pass and read by the viewport's highlight.
    pub line: usize,
    /// The block-by-block trace of this same run (M3.3 stage D): which
    /// record wrote which lines. Frozen evidence like the text beside
    /// it - the viewer shows the trace the post actually did, never a
    /// re-derivation.
    pub blocks: Vec<camcraft_app::post::TraceBlock>,
    /// The trace pane's visibility. View state like the camera - not
    /// undoable, not saved; the block list belongs to the one program
    /// on screen, so a document switch retires the whole viewer.
    pub trace: bool,
    /// The header note of this program: the material sim's not-judged line
    /// (`posting::Posted::not_judged`) and the script warnings of the file
    /// (`posting::Posted::warnings`), made by [`PostView::header_note`]; the
    /// viewer shows its word in the header row and the text on hover. `None`
    /// when the sim judged it and the script said nothing. It belongs to the
    /// file, so it stays after an edit of the document (#8720).
    pub not_judged: Option<String>,
}

impl PostView {
    /// The header note of a posted file: the not-judged line, then each other
    /// script warning once, in the words the window shows.
    #[must_use]
    pub fn header_note(not_judged: Option<String>, warnings: &[String]) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        for text in not_judged.iter().chain(warnings) {
            let text = crate::egui_app::post_refusal::words::shop_text(text);
            if !text.is_empty() && !parts.contains(&text) {
                parts.push(text);
            }
        }
        (!parts.is_empty()).then(|| parts.join("; "))
    }
}

/// A dock panel the ribbon's View door can close and reopen. The
/// viewport is not one of them: it is permanent (the dock refuses to
/// close it), so the type cannot even name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Browser,
    Properties,
    /// The in-app AI Chat pane (#1946): closed by default, opened from the
    /// View door beside the properties pane.
    AiChat,
    /// #7534: the read-only "Operation graph" pane. Closed by default; its
    /// View > Panels row is listed only while the "DEBUG Operation graph"
    /// setting is on.
    OperationGraph,
}

/// A dock-layout ask from the View door, applied by the shell on the
/// same frame (the dock lives beside `State`, not in it). Layout is
/// view state like the camera - immediate-mode, never a command, never
/// saved - so this is a one-frame mailbox, not a history entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutRequest {
    /// Close the panel if open, reopen it at its default side if not.
    Toggle(Panel),
    /// Open and focus a panel without toggling it closed.
    Show(Panel),
    /// Open the Debug info panel (#2262) as a dock tab, or close it.
    ToggleDebugInfo,
    /// Rebuild the default three-pane dock.
    Reset,
}

/// A saved-setup ask from the Panel setups window (#2339). The dock lives
/// beside `State` in the shell, so the window cannot read or swap it: the
/// window files one ask and the shell answers on the same frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelSetupAsk {
    /// Save this frame's arrangement under the typed name.
    Save(String),
    /// Put a saved arrangement back.
    Load(String),
    /// Forget a saved arrangement.
    Delete(String),
}

/// Which closable panels the dock holds this frame - mirrored from the
/// dock by the shell before the ribbon draws, so the View door's
/// checkmarks read the truth without the ribbon touching the dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelsOpen {
    pub browser: bool,
    pub properties: bool,
    pub ai_chat: bool,
    /// #7534: the Operation graph panel.
    pub operation_graph: bool,
}

impl PanelsOpen {
    #[must_use]
    pub fn get(self, p: Panel) -> bool {
        match p {
            Panel::Browser => self.browser,
            Panel::Properties => self.properties,
            Panel::AiChat => self.ai_chat,
            Panel::OperationGraph => self.operation_graph,
        }
    }
}

/// Snapshot held by Copy until another operation is copied. Generated
/// toolpaths are intentionally absent: Paste creates a fresh operation.
#[derive(Clone)]
pub struct OperationClipboard {
    /// #8412: how the part lay at the copy, so a paste after a turn follows it.
    pub places: camcraft_app::commands::turn_places::Places,
    pub needs_review: Vec<String>,
    pub label: String,
    pub operation: OperationDef,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeMenuTarget {
    Operation(String),
    Operations,
    /// #339 slice 4: a model row (Models section, or a setup's Fixtures
    /// child) - "Use as fixture" / "Stop using as fixture". `row` is the
    /// clicked row's index, so the menu anchors on the row clicked even
    /// when the name stands in the tree twice.
    Model { name: String, row: usize },
    ModelGroup { name: String, row: usize },
    /// A setup's Fixtures node (`""` - the implicit setup): "Import
    /// fixture…".
    Fixtures(String),
    /// A Pause / Home entry row (#155).
    Entry(String),
}

/// Which page of the Operations pane a refused command's message belongs
/// to (so a refusal lands where the user is looking, not only in the
/// status strip).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorScope {
    /// The Tool page (add/update/delete a tool).
    Tool,
    /// The Operation page (create/edit/generate/delete an operation).
    Operation,
    /// The Stock and WCS pages.
    Setup,
}

/// What the docked context panes should edit. Set by browser-tree and
/// ribbon clicks and the menu through [`crate::actions::target`]; view
/// state, never a command (the `Select` a click mirrors into the world is
/// the command).
#[derive(Clone, Debug, PartialEq)]
pub enum UiTarget {
    /// Nothing targeted: panes fall back to the world selection.
    None,
    /// The stock solid (its page doubles as the creation form).
    Stock,
    /// The active setup's one WCS (#342).
    Wcs,
    /// A model entity: the info page.
    Model(String),
    ModelGroup(String),
    /// A tool entity, or the empty name for the tool page as destination
    /// (the catalog / new-draft form, e.g. CAM > Tool Library).
    Tool(String),
    /// An operation entity: its properties.
    Operation(String),
    /// The Setups page (M3.2 A): always resolves - it doubles as the
    /// creation form, like Stock and the empty-name Tool page.
    Setups,
    /// One setup's own page from its browser node (#343): the setup's
    /// settings, machine, post, fixtures or tool list. The empty name is
    /// the implicit context of a document without setups.
    SetupNode(String, SetupPage),
}

/// Which of a setup's browser nodes a [`UiTarget::SetupNode`] opens (#343).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupPage {
    Settings,
    Machine,
    Post,
    Fixtures,
    Tools,
}

impl UiTarget {
    /// Whether this target still has something to show: named entities
    /// must exist with the component they were targeted for (an undone
    /// operation stops holding the pane), slot indexes must be real, and
    /// the pages that double as creation forms - Stock, and the tool page
    /// with an empty name - survive having no entity yet.
    #[must_use]
    pub fn resolves_in(&self, world: &World) -> bool {
        match self {
            UiTarget::None => false,
            UiTarget::Stock => true,
            UiTarget::Wcs => true,
            UiTarget::Model(name) => model::model_entities(world)
                .into_iter()
                .any(|(n, _)| *name == n),
            UiTarget::ModelGroup(name) => model::find_by_name(world, name).is_some_and(|entity| camcraft_app::model_group::is_group(world, &entity)),
            UiTarget::Tool(name) => {
                name.is_empty()
                    || model::find_by_name(world, name).is_some_and(|e| model::is_tool(world, &e))
            }
            UiTarget::Operation(name) => {
                model::find_by_name(world, name).is_some_and(|e| model::is_operation(world, &e))
            }
            UiTarget::Setups => true,
            UiTarget::SetupNode(name, _) => {
                if name.is_empty() {
                    camcraft_app::setup::names(world).is_empty()
                } else {
                    camcraft_app::setup::exists(world, name)
                }
            }
        }
    }
}
