//! #4506: which drafts of the tool library editor hold edits that are not
//! applied: the holder, the body and the component stack (the form and the
//! typed name are `library_draft_changed`). Duplicate copies the applied
//! tool, so the footer disables it, and names each draft, while one holds.
//! #8275: the footer's Apply lands each of them too, with the command of
//! its own Apply button (`unapplied_draft_steps`), and leaving the editor
//! asks first while one holds (`LeaveEditor`).
//! Provenance: our own view state compared with the document; no HSMWorks
//! material involved.

use camcraft_app::holder_library;
use camcraft_app::model;
use camcraft_app::schema::AssemblyLink;
use camcraft_app::tool_assembly as ta;
use camcraft_app::tool_body;

use super::{CommandKind, ComponentAction, State};

const EPS: f64 = 1e-9;

/// The drafts by the names of their Apply buttons (`unapplied_drafts`).
const HOLDER: &str = "the holder (Apply holder or Apply profile)";
const BODY: &str = "the body (Apply body)";
const STACK: &str = "the component stack (Apply stack)";

impl super::ToolProfileUi {
    /// #8275: the draft last mirrored the body `landed` (by identity).
    #[must_use]
    pub fn mirrors(&self, landed: Option<&std::sync::Arc<[camcraft_app::geometry::Triangle]>>) -> bool {
        match (landed, self.seen.as_ref()) {
            (None, None) => true,
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl State {
    /// The editor of the library window and the name of the tool in it, when
    /// the document has that tool. The editor's own holder and body drafts
    /// are read here, not `tool_profile_ui` and `tool_body_ui` (the shape
    /// window's).
    fn library_editor(&self) -> Option<(&super::tool_library_dialog::ToolEditorView, String)> {
        let e = self.tool_library.as_ref()?.editor.as_ref()?;
        let name = e.draft.name.clone();
        model::find_by_name(&self.world, &name).map(|_| (e, name))
    }

    /// The holder draft (a library pick, its gauge and projection, or the
    /// custom outline) differs from the holder the tool has.
    #[must_use]
    pub(crate) fn holder_draft_changed(&self) -> bool {
        self.holder_step().is_some()
    }

    /// #8275: the command that lands the holder draft when it differs from
    /// the holder the tool has: Apply profile's `SetToolProfile` when the
    /// outline (or the Parametric | Custom choice) differs, else Apply
    /// holder's `SetToolHolder` when the library pick, its gauge or its
    /// projection differs.
    #[must_use]
    fn holder_step(&self) -> Option<CommandKind> {
        let (e, name) = self.library_editor()?;
        let d = &e.holder;
        if d.tool != name {
            return None;
        }
        let landed = model::find_by_name(&self.world, &name).and_then(|x| tool_body::body_of(&self.world, &x));
        let spun = landed.as_ref().and_then(|b| b.spun.as_ref());
        if d.custom != spun.is_some() || (d.custom && spun.is_some_and(|s| s.points() != d.points.as_slice())) {
            return Some(CommandKind::SetToolProfile { name, points: d.custom.then(|| d.points.clone()) });
        }
        // A pick read before a body or stack landed is read again first
        // (`holder_pick_landed`), so it is not one.
        let pick = d.library.as_deref().filter(|_| d.mirrors(landed.as_ref().map(|b| &b.facets)))?;
        let step = CommandKind::SetToolHolder { name: name.clone(), entry: pick.to_owned(), gauge: Some(d.gauge), projection: Some(d.projection) };
        let Some(r) = landed.as_ref().and_then(|b| b.library.as_ref()) else {
            return Some(step);
        };
        let same_entry = self.holder_pick_landed(&name, pick, landed.as_ref());
        (!same_entry || (d.gauge - r.gauge_len).abs() > EPS || (d.projection - r.projection).abs() > EPS).then_some(step)
    }

    /// #8275: the library holder `pick` (as the picker names it) is the
    /// one tool `name` sits in by reference in its body `landed`. A pick
    /// survives the re-mirror of the holder draft only then: after its own
    /// Apply. An imported body, a stack or an undo that lands another body
    /// takes it, so the footer cannot land it over that body later.
    #[must_use]
    pub(crate) fn holder_pick_landed(&self, name: &str, pick: &str, landed: Option<&camcraft_app::schema::ToolBody>) -> bool {
        let Some(r) = landed.and_then(|b| b.library.as_ref()) else {
            return false;
        };
        let tool = model::find_by_name(&self.world, name).and_then(|e| model::tool_of(&self.world, &e));
        let shank = tool.map_or(0.0, |t| t.shank_d);
        pick == r.entry || holder_library::resolve(pick, shank).is_ok_and(|e| e.name() == r.entry)
    }

    /// The body draft (an imported mesh, or a placement edit of the landed
    /// body) differs from the body the tool has. #8275: a draft that did
    /// not mirror the landed body (one Apply landed since, or an undo) is
    /// mirrored again before its next read, so it is not one: a lathe body
    /// lands placed in the turning frame, new facets the draft never saw.
    #[must_use]
    pub(crate) fn body_draft_changed(&self) -> bool {
        let Some((e, name)) = self.library_editor() else {
            return false;
        };
        let d = &e.body;
        let landed = model::find_by_name(&self.world, &name).and_then(|x| tool_body::body_of(&self.world, &x));
        if d.tool != name || !d.mirrors(landed.as_ref().map(|b| &b.facets)) {
            return false;
        }
        match landed.as_ref() {
            None => !d.facets.is_empty(),
            Some(b) => {
                !std::sync::Arc::ptr_eq(&b.facets, &d.facets)
                    || d.axis != [0.0, 0.0, 1.0]
                    || d.offset.abs() > EPS
                    || d.pieces != camcraft_app::tool_body_assembly::pieces_of(b)
            }
        }
    }

    /// The component stack draft differs from the stack the tool has. A
    /// draft read at an older `doc_version` is read again, so it is not one.
    #[must_use]
    pub(crate) fn stack_draft_changed(&self) -> bool {
        self.changed_stack().is_some()
    }

    /// The tool's name and the links of a stack draft that differs from
    /// the tool's stack (`stack_draft_changed`).
    fn changed_stack(&self) -> Option<(String, &[AssemblyLink])> {
        let (_, name) = self.library_editor()?;
        let d = self.tool_library.as_ref().and_then(|v| v.stack.as_ref())?;
        if d.tool != name || d.synced != self.doc_version {
            return None;
        }
        let stored = model::find_by_name(&self.world, &name)
            .and_then(|e| ta::assembly_of(&self.world, &e))
            .map(|a| a.0)
            .unwrap_or_default();
        (d.links != stored).then_some((name, d.links.as_slice()))
    }

    /// #8275: the steps that the footer's Apply adds for the holder, body
    /// and stack drafts that hold unapplied edits, in the order of their
    /// groups on the Tool tab: the very commands of Apply holder (or Apply
    /// profile), Apply body and Apply stack. Read while the editor holds
    /// its drafts, before `with_library_draft` swaps them out. A stack
    /// draft emptied of every link lands as Detach (`SetStack` to none),
    /// so the tool then has the stack the draft shows. Each of the three
    /// writes the tool's one holder body, so the footer lands only one of
    /// them (`holder_body_drafts`).
    #[must_use]
    pub(crate) fn unapplied_draft_steps(&self) -> Vec<CommandKind> {
        let mut steps: Vec<CommandKind> = self.holder_step().into_iter().collect();
        if self.body_draft_changed()
            && let Some((e, name)) = self.library_editor()
        {
            steps.extend(super::tool_body_ui::body_step(&e.body, &name));
        }
        if let Some((tool, links)) = self.changed_stack() {
            let links = (!links.is_empty()).then(|| links.to_vec());
            steps.push(CommandKind::Component(ComponentAction::SetStack { tool, links }));
        }
        steps
    }

    /// #8275: the drafts with unapplied edits that each write the tool's
    /// holder body - the holder (a library pick or a drawn outline), an
    /// imported body, a component stack (its holder body follows the
    /// stack). One replaces another, so two of them do not land together.
    /// A stack emptied of every link is not one of them (Detach).
    #[must_use]
    pub(crate) fn holder_body_drafts(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.holder_draft_changed() {
            out.push(HOLDER);
        }
        if self.body_draft_changed() {
            out.push(BODY);
        }
        // An emptied stack lands as Detach, which writes no body.
        if self.changed_stack().is_some_and(|(_, links)| !links.is_empty()) {
            out.push(STACK);
        }
        out
    }

    /// Each draft of the open editor with unapplied edits, by the name of
    /// its Apply button, in the order of the tabs. The footer reads the
    /// holder, body and stack drafts as of the previous frame (the page
    /// draw mirrors them after the footer); the lag is one frame at most.
    #[must_use]
    pub(crate) fn unapplied_drafts(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.library_draft_changed() {
            out.push("the tool form");
        }
        out.extend(self.holder_step().map(|_| HOLDER));
        out.extend(self.body_draft_changed().then_some(BODY));
        out.extend(self.stack_draft_changed().then_some(STACK));
        out
    }
}

/// #8275: where the tool editor goes when it is left: back to the list,
/// the whole window closes, or another tool opens in it (a door from
/// outside the window: Properties' Edit in library, a holder's user). While
/// a draft holds unapplied edits the leave waits for the answer of a
/// question (`ToolLibraryView::leave_ask`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeaveEditor {
    List,
    Window,
    Tool(String),
}
