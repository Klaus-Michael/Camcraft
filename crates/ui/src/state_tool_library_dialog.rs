//! #3892 (U1 of #3663): the tool library window's view state. The window
//! is open while `State::tool_library` is `Some`. Like the tool shape
//! window, it is ephemeral view state: never a command, never saved,
//! never undoable. The edits it starts ("Add", Import, Apply) are commands.
//! The search text (#4335) stays in `State::tool_search`, so it holds
//! between two openings.
//! #3893 (U2): a tool open in the window has its OWN draft
//! ([`ToolEditorView`]). Properties keeps `State::tool_ui`, so the two can
//! show different tools and never write into each other's draft.
//! #3894 (U3): the editor's preview - the 3D model view (the default) or
//! the to-scale side view - and the 3D view's orbit are view state of the
//! window too ([`EditorFace`]).
//! #3895 (U4): the window's holder pick, gauge length and projection are
//! its own draft too ([`ToolEditorView::holder`]), and a change of the
//! stored tool's length re-seeds only that draft's projection (#808
//! item 2). The stored `HolderRef` changes only through Apply holder.
//! #3930 (U4b): the window's body import, placement and pieces are its
//! own draft too ([`ToolEditorView::body`]), so the Body section of the
//! window and the tool shape window never write into each other's draft.
//! #3896 (U5): the editor's Recipes tab ([`ToolEditorTab::Recipes`]).
//! #3897 (U6): the window's page ([`LibraryPage`]: the tool list or the
//! holder list), the tool category of the list ([`ToolCategory`]), the
//! holder list's view ([`HoldersView`]) and the preview's two display
//! toggles (dimension lines and holder, [`EditorFace`]). All of it is
//! view state: never a command, never saved.
//! #3898 (U7): the "My library" source ([`ToolSource::Library`]), the
//! component editor's draft and the open tool's stack draft
//! (`state_components`).
//! #7697: the editor's Delete asks first ([`ToolLibraryView::tool_delete_ask`]),
//! so the window owns every access to a document tool that the Browser's
//! per-tool rows had: open, edit and delete.
//! Provenance: our own view state, after the tool shape window's
//! `Option` pattern; no HSMWorks material involved.

use super::{ComponentDraft, ComponentsView, Orbit, StackDraft, State, ToolBodyUi, ToolProfileUi, ToolUi, UiTarget};
use camcraft_app::model;

/// Which tools the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolSource {
    /// The tools of the open document.
    Document,
    /// The built-in catalog; each row can be added to the document.
    #[default]
    Catalog,
    /// #3898: the component library - the built-in components and the
    /// user's own file - and the document's component table.
    Library,
}

/// The tabs of the tool editor in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolEditorTab {
    /// Type, geometry and the kind's own rows.
    #[default]
    Tool,
    /// #3896 (U5): the cutting data per workpiece material, with the
    /// surface speed and the feed per tooth of each row.
    Recipes,
    /// Material group, the catalog facts (#898) and the tool number.
    Details,
}

/// #3894: which view the editor's preview area shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewMode {
    /// The orbitable 3D model: the imported body, or the revolved profile.
    Model,
    /// The to-scale side view with dimension lines (#4336: the default).
    #[default]
    Side,
}

/// The editor's view state that stays when another tool opens: the tab,
/// the preview view, the 3D view's orbit and (#3897) the preview's
/// toggles. The toggles start on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorFace {
    pub tab: ToolEditorTab,
    pub preview: PreviewMode,
    pub orbit: Orbit,
    /// #3897: the side view draws its dimension lines.
    pub dims: bool,
    /// #3897: the preview draws the holder (the 3D model and the side view).
    pub holder: bool,
    /// #3908: the 3D model draws the helical flutes (display only).
    pub flutes: bool,
}

impl Default for EditorFace {
    fn default() -> Self {
        Self {
            tab: ToolEditorTab::default(),
            preview: PreviewMode::default(),
            orbit: Orbit::default(),
            dims: true,
            holder: true,
            flutes: true,
        }
    }
}

/// #3897 (U6): what the window shows - the tools or the holders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LibraryPage {
    #[default]
    Tools,
    Holders,
}

/// #3897: the tool categories on the left of the tool list, by the tool
/// kind (`tool_library_dialog::categories` maps each kind to one).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolCategory {
    FlatEndMills,
    BallNose,
    BullNose,
    ChamferMills,
    ThreadSlotForm,
    Drills,
    Taps,
    BoringBars,
    /// #3573: reamers and counterbores.
    ReamersCounterbores,
    Turning,
    Probes,
    BeamAndWire,
}

/// #3897: the holder list's view: the taper filter (`None`: all holders;
/// `Some("")`: the straight-shank chucks) and the holder open in the
/// read-only holder view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HoldersView {
    pub taper: Option<String>,
    pub filter: String,
    pub open: Option<String>,
    /// The holder view's drawing hides its dimension lines.
    pub hide_dims: bool,
}

/// #3893: the tool open in the window, with its own draft. `synced` is the
/// (name, `doc_version`) the draft was read at, the same key that
/// `State::sync_tool_ui` uses for Properties. Typing does not change
/// `doc_version`, so a draft is read again only after a command or when
/// another tool opens.
#[derive(Clone, Debug)]
pub struct ToolEditorView {
    pub draft: ToolUi,
    pub(super) synced: (String, u64),
    pub face: EditorFace,
    /// #3895: the window's holder draft (pick, gauge length, projection).
    pub holder: ToolProfileUi,
    /// #3930: the window's body draft (import, placement, pieces).
    pub body: ToolBodyUi,
    /// #7414: the Tool tab row to focus at the next draw (a door's ask).
    pub focus: Option<&'static str>,
}

impl std::fmt::Debug for ToolBodyUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolBodyUi")
            .field("tool", &self.tool)
            .field("source", &self.source)
            .field("facets", &self.facets.len())
            .field("axis", &self.axis)
            .field("offset", &self.offset)
            .finish_non_exhaustive()
    }
}

/// The open tool library window.
#[derive(Clone, Debug, Default)]
pub struct ToolLibraryView {
    pub source: ToolSource,
    /// #3897: the tool list or the holder list.
    pub page: LibraryPage,
    /// #3897: the category the tool list shows; `None` shows all.
    pub category: Option<ToolCategory>,
    /// #3897: the holder list and the open holder.
    pub holders: HoldersView,
    /// #3893: the tool open in the editor. `None` shows the full list;
    /// `Some` folds the list into a rail beside the editor.
    pub editor: Option<ToolEditorView>,
    /// #7697: the tool a Delete in the editor asks about, by name. The
    /// question names it, and only its confirm queues `DeleteTool`.
    pub tool_delete_ask: Option<String>,
    /// #8275: a leave of the editor that waits for its question (`leave_prompt`).
    pub leave_ask: Option<super::LeaveEditor>,
    /// #3898: the "My library" list's view.
    pub components: ComponentsView,
    /// #3898: the document component open in the component editor.
    pub component_edit: Option<ComponentDraft>,
    /// #3643: the mesh body draft of that component (judge, frames).
    pub component_mesh: Option<super::MeshDraft>,
    /// #3898: the component stack draft of the tool open in the editor.
    pub stack: Option<StackDraft>,
    /// #4337: the Recipes tab's derived lines.
    pub recipes: RecipesView,
    /// #4339: the "Convert to components" preview, while it is open.
    pub convert: Option<super::ConvertView>,
    /// #4370: the editor's typed new name (`state_tool_rename`).
    pub rename: Option<super::RenameDraft>,
    /// #6120: the "New indexable mill…" creation modal draft.
    pub indexable_mill: Option<super::IndexableMillDraft>,
    /// #6300: the reasons of this frame's drawn pages, for the Issues card.
    pub reasons: Vec<ToolReason>,
}

#[path = "state_tool_library_views.rs"]
mod views;
pub use views::{DerivedKey, RecipesView, ToolReason};

impl ToolLibraryView {
    /// The name of the tool open in the editor, if any.
    #[must_use]
    pub fn open_tool(&self) -> Option<&str> {
        self.editor.as_ref().map(|e| e.draft.name.as_str())
    }
}

impl State {
    /// Open the tool library window. An open window keeps its view; a new
    /// one starts on the document's tools, or on the catalog when the
    /// document has no tool yet. #3893: when Properties shows a tool, the
    /// new window opens that tool in its editor.
    pub(crate) fn open_tool_library(&mut self) {
        if self.tool_library.is_some() {
            return;
        }
        let source = if self.tool_names().is_empty() {
            ToolSource::Catalog
        } else {
            ToolSource::Document
        };
        self.tool_library = Some(ToolLibraryView { source, ..ToolLibraryView::default() });
        // #3898: a new window reads the user library file again.
        self.reload_component_library();
        if let UiTarget::Tool(name) = &self.ui_target
            && !name.is_empty()
            && model::find_by_name(&self.world, name).is_some_and(|e| model::is_tool(&self.world, &e))
        {
            let name = name.clone();
            self.open_tool_in_library(&name);
        }
    }

    pub(crate) fn close_tool_library(&mut self) {
        self.tool_library = None;
    }

    /// #3893: open `name` in the window's editor, with a fresh draft that
    /// the next draw reads from the document. The document selection and
    /// the Properties subject do not change.
    pub(crate) fn open_tool_in_library(&mut self, name: &str) {
        self.open_tool_library();
        let Some(view) = self.tool_library.as_mut() else {
            return;
        };
        let face = view.editor.as_ref().map(|e| e.face).unwrap_or_default();
        view.source = ToolSource::Document;
        view.page = LibraryPage::Tools;
        view.rename = None;
        // #7697, #8275: a question about another tool drops with its subject.
        (view.tool_delete_ask, view.leave_ask) = (None, None);
        view.editor = Some(ToolEditorView {
            draft: ToolUi { name: name.to_owned(), ..ToolUi::default() },
            // An empty name never matches, so the first draw reads the tool.
            synced: (String::new(), self.doc_version),
            face,
            holder: ToolProfileUi::default(),
            body: ToolBodyUi::default(),
            focus: None,
        });
    }

    /// #3897: show the holder list (or the tool list) of the window. The
    /// open tool and the open holder stay for the next visit.
    pub(crate) fn show_library_page(&mut self, page: LibraryPage) {
        self.open_tool_library();
        if let Some(view) = self.tool_library.as_mut() {
            view.page = page;
        }
    }

    /// #3897: open the built-in holder `name` in the read-only holder
    /// view (`None` goes back to the holder list).
    pub(crate) fn open_holder_in_library(&mut self, name: Option<&str>) {
        self.show_library_page(LibraryPage::Holders);
        if let Some(view) = self.tool_library.as_mut() {
            view.holders.open = name.map(str::to_owned);
        }
    }

    /// #3893: close the editor; the window shows the full list again.
    pub(crate) fn close_tool_in_library(&mut self) {
        if let Some(view) = self.tool_library.as_mut() {
            (view.editor, view.rename, view.tool_delete_ask, view.leave_ask) = (None, None, None, None);
        }
    }

    /// #4340: copy the stored tool `name` (with its holder and component
    /// stack) as one `DuplicateTool`, then open the copy in the editor. A
    /// refusal (no free tool number) is said by name; nothing changes.
    pub(crate) fn run_duplicate_tool(&mut self, name: &str) {
        match camcraft_app::commands::DuplicateTool::new(&self.world, name) {
            Ok(command) => {
                let (copy, number) = (command.name().to_owned(), command.number());
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("tool {copy} added (T{number}) - a copy of {name}");
                self.open_tool_in_library(&copy);
            }
            Err(err) => self.refuse(super::ErrorScope::Tool, format!("tool not duplicated: {err}")),
        }
    }

    /// #4340: the editor's draft has edits that are not applied: it was read
    /// from the document at this `doc_version` and differs from what the
    /// tool now reads as a draft. Duplicate copies the applied tool, so the
    /// footer disables it while this holds (no edit is dropped silently).
    /// A draft not yet read (or read before a command) is not dirty: the
    /// next draw reads it again. #4370: the typed name is apart
    /// (`library_draft_changed` adds it).
    #[must_use]
    pub(crate) fn library_fields_changed(&self) -> bool {
        let Some(e) = self.tool_library.as_ref().and_then(|v| v.editor.as_ref()) else {
            return false;
        };
        let name = &e.draft.name;
        if e.synced != (name.clone(), self.doc_version) {
            return false;
        }
        let Some(entity) = model::find_by_name(&self.world, name) else {
            return false;
        };
        let Some(tool) = model::tool_of(&self.world, &entity) else {
            return false;
        };
        let mut applied = ToolUi::from_tool(name, &tool, true);
        applied.number = model::tool_number_of(&self.world, &entity).unwrap_or(0);
        // ToolUi has no PartialEq (its rows hold app types); the Debug form
        // lists every field, and an f64 prints exactly.
        format!("{:?}", e.draft) != format!("{applied:?}")
    }

    /// #3893: run `f` with the window's draft in `tool_ui` (and its sync
    /// key in `tool_synced`; #3895: its holder draft in `tool_profile_ui`;
    /// #3930: its body draft in `tool_body_ui`),
    /// then put Properties' drafts back. The shared
    /// row and Apply helpers read `tool_ui`; this lets them serve the
    /// window without a copy, while the two drafts stay apart. `f` also
    /// gets the editor's view state (tab, preview, orbit). `None` when no
    /// tool is open in the window.
    pub(crate) fn with_library_draft<R>(
        &mut self,
        f: impl FnOnce(&mut State, &mut EditorFace) -> R,
    ) -> Option<R> {
        let mut editor = self.tool_library.as_mut().and_then(|v| v.editor.take())?;
        std::mem::swap(&mut self.tool_ui, &mut editor.draft);
        std::mem::swap(&mut self.tool_synced, &mut editor.synced);
        std::mem::swap(&mut self.tool_profile_ui, &mut editor.holder);
        std::mem::swap(&mut self.tool_body_ui, &mut editor.body);
        self.sync_tool_ui();
        let out = f(self, &mut editor.face);
        std::mem::swap(&mut self.tool_ui, &mut editor.draft);
        std::mem::swap(&mut self.tool_synced, &mut editor.synced);
        std::mem::swap(&mut self.tool_profile_ui, &mut editor.holder);
        std::mem::swap(&mut self.tool_body_ui, &mut editor.body);
        if let Some(view) = self.tool_library.as_mut()
            && view.editor.is_none()
        {
            view.editor = Some(editor);
        }
        Some(out)
    }
}

impl State {
    /// #3895 (#808 item 2): when the stored tool's stickout (flute plus
    /// shank length) changes under a holder pick, the projection draft
    /// takes the new stickout and is marked as re-seeded, so the user sees
    /// it before Apply holder. Only the draft changes: the stored
    /// `HolderRef` keeps its projection until Apply holder lands a new one.
    pub(crate) fn reseed_holder_projection(&mut self) {
        if self.tool_profile_ui.library.is_none() {
            return;
        }
        let Some(now) = self.editor_stored_tool().map(|t| t.flute_len + t.shank_len) else {
            return;
        };
        let d = &mut self.tool_profile_ui;
        match d.seeded {
            Some(was) if (was - now).abs() > 1e-9 => {
                d.projection = now;
                d.seeded = Some(now);
                d.reseeded = true;
            }
            Some(_) => {}
            None => d.seeded = Some(now),
        }
    }
}
