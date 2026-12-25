//! Display-only memoization for the New tool guide, over CamCraft's library and draft records.

use std::rc::Rc;

use camcraft_app::commands::HolderPick;
use camcraft_app::holder_library::{Clamp, HolderRef};
use camcraft_app::machine::Kind as MachineKind;
use camcraft_app::model::ToolAttachment;
use camcraft_app::tool_picker_inputs::{self, ToolPickerRevisions};
use camcraft_app::units::Unit;
use camcraft_app::{holder_library, model, tools};
use flecs_ecs::prelude::Entity;

use super::{SOURCE_MISSING, SourceSnapshot, Start, State, ToolUi};
use crate::egui_app::tool_preview::CutterPreview;
use crate::egui_app::{clamp_result, clamp_text};
use crate::machine_modes::{MACHINE_MODES, tool_kind_offered_for};

type DocumentTools = Vec<(String, Entity, tools::Tool)>;
type SelectedSource = Option<(Entity, bool)>;

#[derive(Default)]
pub(crate) struct GuideDisplay {
    revisions: ToolPickerRevisions,
    document: Observed<DocumentTools>,
    mounted: Observed<Vec<MachineKind>>,
    sources: Option<(SourceKey, Rc<SourceChoices>)>,
    kinds: Option<(u64, Rc<KindChoices>)>,
    holders: Option<(bool, HolderChoices)>,
    clamp: Option<HolderClamp>,
    cutter: Option<(ToolUi, CutterPreview)>,
    // set_source clears the entries that compare against the selected snapshot.
    selected: Option<(u64, SelectedSource)>,
    refusal: Option<(RefusalKey, Option<&'static str>)>,
    #[cfg(test)]
    pub(crate) builds: DisplayBuilds,
}

/// A write signal can include unrelated fields (e.g. a tool number).
/// Only a change of the values the guide reads advances its cache key.
#[derive(Default)]
struct Observed<T> {
    read_at: Option<u64>,
    revision: u64,
    value: T,
}

impl<T: PartialEq> Observed<T> {
    fn refresh(&mut self, signal: u64, read: impl FnOnce() -> T) {
        if self.read_at == Some(signal) {
            return;
        }
        self.read_at = Some(signal);
        let value = read();
        if value != self.value {
            self.value = value;
            self.revision += 1;
        }
    }
}

#[derive(PartialEq, Eq)]
struct SourceKey {
    start: Start,
    document: Option<u64>,
    mounted: u64,
}

#[derive(PartialEq, Eq)]
struct RefusalKey {
    definition_matches: Option<bool>,
    attachment: Option<ToolAttachment>,
    mounted: u64,
    material: Option<tools::WorkMaterial>,
}

pub(crate) struct SourceChoices {
    pub(crate) names: Vec<String>,
    pub(crate) tools: Vec<(String, tools::Tool)>,
}

pub(crate) struct KindChoices {
    pub(crate) indices: Vec<usize>,
    pub(crate) labels: Vec<&'static str>,
}

pub(crate) struct HolderChoices {
    pub(crate) picks: Vec<HolderPick>,
    pub(crate) names: Vec<String>,
}

struct HolderClamp {
    entry: String,
    shank_bits: u64,
    result: Result<Clamp, String>,
    text: Option<(Unit, String)>,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DisplayBuilds {
    pub(crate) document_reads: usize,
    pub(crate) mount_reads: usize,
    pub(crate) sources: usize,
    pub(crate) kinds: usize,
    pub(crate) holders: usize,
    pub(crate) clamp: usize,
    pub(crate) cutter: usize,
    pub(crate) refusal: usize,
}

impl GuideDisplay {
    pub(super) fn new(state: &State) -> Self {
        Self {
            revisions: ToolPickerRevisions::of(&state.world),
            ..Self::default()
        }
    }

    fn refresh_document(&mut self, state: &State) {
        self.document.refresh(self.revisions.tools(), || {
            let _span = crate::frame_cost::span("ui/guided_tool/document_inputs");
            #[cfg(test)]
            {
                self.builds.document_reads += 1;
            }
            tool_picker_inputs::document_tools(&state.world)
        });
    }

    fn refresh_mounts(&mut self, state: &State) {
        self.mounted.refresh(self.revisions.machines(), || {
            let _span = crate::frame_cost::span("ui/guided_tool/mount_inputs");
            #[cfg(test)]
            {
                self.builds.mount_reads += 1;
            }
            tool_picker_inputs::mounted_kinds(&state.world)
        });
    }

    pub(crate) fn sources(
        &mut self,
        state: &State,
        start: Start,
        label: &str,
    ) -> Rc<SourceChoices> {
        self.refresh_mounts(state);
        let document = (start == Start::Document).then(|| {
            self.refresh_document(state);
            self.document.revision
        });
        let key = SourceKey {
            start,
            document,
            mounted: self.mounted.revision,
        };
        if self.sources.as_ref().is_some_and(|(old, _)| *old != key) {
            self.sources = None;
        }
        let (_, choices) = self.sources.get_or_insert_with(|| {
            let _span = crate::frame_cost::span("ui/guided_tool/source_choices");
            #[cfg(test)]
            {
                self.builds.sources += 1;
            }
            let tools: Vec<(String, tools::Tool)> = match start {
                Start::Empty => Vec::new(),
                Start::Catalog => tools::catalog()
                    .into_iter()
                    .map(|(name, t)| (name.to_owned(), t))
                    .collect(),
                Start::Document => self
                    .document
                    .value
                    .iter()
                    .map(|(name, _, tool)| (name.clone(), tool.clone()))
                    .collect(),
            };
            let tools: Vec<_> = tools
                .into_iter()
                .filter(|(_, tool)| {
                    tool_kind_offered_for(tool.kind, &MACHINE_MODES, &self.mounted.value)
                })
                .collect();
            let mut names = vec![format!("Choose a {}", label.to_lowercase())];
            names.extend(tools.iter().map(|(name, _)| name.clone()));
            (key, Rc::new(SourceChoices { names, tools }))
        });
        choices.clone()
    }

    pub(crate) fn kinds(
        &mut self,
        state: &State,
        build: impl FnOnce(&[MachineKind]) -> KindChoices,
    ) -> Rc<KindChoices> {
        self.refresh_mounts(state);
        let key = self.mounted.revision;
        if self.kinds.as_ref().is_some_and(|(old, _)| *old != key) {
            self.kinds = None;
        }
        let (_, choices) = self.kinds.get_or_insert_with(|| {
            let _span = crate::frame_cost::span("ui/guided_tool/kind_choices");
            #[cfg(test)]
            {
                self.builds.kinds += 1;
            }
            (key, Rc::new(build(&self.mounted.value)))
        });
        choices.clone()
    }

    pub(crate) fn holders(&mut self, spun: bool) -> &HolderChoices {
        if self.holders.as_ref().is_some_and(|(old, _)| *old != spun) {
            self.holders = None;
        }
        let (_, choices) = self.holders.get_or_insert_with(|| {
            let _span = crate::frame_cost::span("ui/guided_tool/holder_choices");
            #[cfg(test)]
            {
                self.builds.holders += 1;
            }
            let mut picks = vec![HolderPick::MachineDefault, HolderPick::Bare];
            let mut names = vec!["Machine default".into(), "No library holder".into()];
            if spun {
                for row in holder_library::picker_rows() {
                    let name = row.name();
                    picks.push(HolderPick::Named(name.clone()));
                    names.push(name);
                }
            }
            (spun, HolderChoices { picks, names })
        });
        choices
    }

    pub(super) fn holder_clamp(&mut self, holder: &HolderRef, shank: f64, units: Unit) -> &str {
        // HolderRef resolves against compiled-in tables. The canonical name
        // identifies the entry's contents for the life of this guide.
        let shank_bits = shank.to_bits();
        if self
            .clamp
            .as_ref()
            .is_some_and(|old| old.entry != holder.entry || old.shank_bits != shank_bits)
        {
            self.clamp = None;
        }
        let check = self.clamp.get_or_insert_with(|| {
            let _span = crate::frame_cost::span("ui/guided_tool/holder_clamp");
            #[cfg(test)]
            {
                self.builds.clamp += 1;
            }
            let resolved = holder.resolve();
            HolderClamp {
                entry: holder.entry.clone(),
                shank_bits,
                result: clamp_result(
                    &holder.entry,
                    resolved.as_ref().map_err(ToString::to_string),
                    shank,
                ),
                text: None,
            }
        });
        match &check.result {
            Ok(clamp) => {
                if check.text.as_ref().is_some_and(|(old, _)| *old != units) {
                    check.text = None;
                }
                &check
                    .text
                    .get_or_insert_with(|| (units, clamp_text(*clamp, shank, units)))
                    .1
            }
            Err(error) => error,
        }
    }

    pub(crate) fn cutter(&mut self, draft: &ToolUi) -> &CutterPreview {
        if self.cutter.as_ref().is_some_and(|(old, _)| old != draft) {
            self.cutter = None;
        }
        let (_, preview) = self.cutter.get_or_insert_with(|| {
            let _span = crate::frame_cost::span("ui/guided_tool/cutter_preview");
            #[cfg(test)]
            {
                self.builds.cutter += 1;
            }
            (draft.clone(), CutterPreview::new(draft.to_tool()))
        });
        preview
    }

    pub(super) fn clear_source_refusal(&mut self) {
        self.selected = None;
        self.refusal = None;
    }

    pub(super) fn source_refusal(
        &mut self,
        state: &State,
        source: &SourceSnapshot,
    ) -> Option<&'static str> {
        self.refresh_document(state);
        self.refresh_mounts(state);
        let revision = self.document.revision;
        if self
            .selected
            .as_ref()
            .is_some_and(|(old, _)| *old != revision)
        {
            self.selected = None;
        }
        let (_, selected) = self.selected.get_or_insert_with(|| {
            let rows = &self.document.value;
            let selected = rows
                .binary_search_by(|(name, _, _)| name.cmp(&source.name))
                .ok()
                .map(|index| {
                    let (_, entity, definition) = &rows[index];
                    (*entity, *definition == source.tool)
                });
            (revision, selected)
        });
        let key = RefusalKey {
            definition_matches: selected.map(|(_, matches)| matches),
            attachment: selected
                .and_then(|(entity, _)| model::tool_attachment_of(&state.world, &entity)),
            mounted: self.mounted.revision,
            material: camcraft_app::stock_material::in_force(&state.world, camcraft_app::setup::active(&state.world).as_deref()),
        };
        if self
            .refusal
            .as_ref()
            .is_some_and(|(old, _)| *old != key)
        {
            self.refusal = None;
        }
        self.refusal
            .get_or_insert_with(|| {
                let _span = crate::frame_cost::span("ui/guided_tool/source_refusal");
                #[cfg(test)]
                {
                    self.builds.refusal += 1;
                }
                let refusal = match key.definition_matches {
                    Some(matches) => source.refusal_for(
                        key.attachment,
                        || matches,
                        || tool_kind_offered_for(source.tool.kind, &MACHINE_MODES, &self.mounted.value),
                        key.material,
                    ),
                    None => Some(SOURCE_MISSING),
                };
                (key, refusal)
            })
            .1
    }
}
