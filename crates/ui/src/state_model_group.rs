//! View state and command dispatch for persistent model groups (#4596).
//!
//! Provenance: CamCraft's own Browser grouping and undoable command law.
use std::collections::HashSet;
use camcraft_app::{commands, model_group};
use crate::actions;
use crate::egui_app::browser_tree::BrowserSection;
use crate::state::{CommandKind, ErrorScope, LayoutRequest, Panel, State, TreeMenuTarget, UiTarget};
#[path = "state_model_group_action.rs"]
mod action;
pub use action::ModelGroupAction;
#[path = "state_browser_folds.rs"]
mod browser_folds;
use browser_folds::model_group_fold_key;
#[derive(Clone, Debug, Default)]
pub struct ModelGroupViewState {
    pub hidden_model_groups: Vec<String>,
    pub(crate) hidden_model_group_members: HashSet<String>,
    pub(crate) synced_doc: Option<u64>,
    pub rename_model_group: Option<(String, String)>,
    pub select_all_model_group_name: bool,
    pub model_group_picker: Option<ModelGroupPicker>,
}

/// Draft for one of the Browser's model-group choosers.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelGroupPicker {
    /// Pick a target group for one ordinary model.
    ChooseGroup { model: String, row: usize },
    /// Edit the complete ordered member list of one group.
    Members {
        group: String,
        row: Option<usize>,
        anchor: Option<[f32; 2]>,
        members: Vec<String>,
    },
}

impl State {
    #[must_use]
    pub(crate) fn model_group_expanded(&self, key: &str) -> bool {
        self.browser_folds.is_open(&model_group_fold_key(key), false)
    }

    /// Hide state for one model, including its group's eye. The individual
    /// eye list is never changed when the group eye changes.
    #[must_use]
    pub(crate) fn model_hidden_in_view(&self, name: &str) -> bool {
        self.hidden_models.iter().any(|hidden| hidden == name)
            || self.model_groups.hidden_model_group_members.contains(name)
    }

    pub(crate) fn begin_model_group_rename(&mut self, key: &str) {
        let Some(label) = model_group::group_label(&self.world, key) else {
            self.model_groups.model_group_picker = None;
            return;
        };
        self.set_section_open(BrowserSection::Models, true);
        self.layout_request = Some(LayoutRequest::Show(Panel::Browser));
        self.model_groups.rename_model_group = Some((key.to_owned(), label));
        self.model_groups.select_all_model_group_name = true;
        self.model_groups.model_group_picker = None;
        self.pending
            .push_back(crate::state::CommandKind::Select(Some(key.to_owned())));
    }

    pub(crate) fn open_model_group_choice(&mut self, model: &str, row: usize) {
        if !model_group::groupable_model(&self.world, model) {
            return;
        }
        self.model_groups.rename_model_group = None;
        self.model_groups.select_all_model_group_name = false;
        self.model_groups.model_group_picker = Some(ModelGroupPicker::ChooseGroup {
            model: model.to_owned(),
            row,
        });
    }

    pub(crate) fn open_model_group_members(
        &mut self,
        group: &str,
        row: Option<usize>,
        anchor: Option<[f32; 2]>,
    ) {
        let Some(members) = model_group::group_members(&self.world, group) else {
            self.model_groups.model_group_picker = None;
            return;
        };
        self.model_groups.rename_model_group = None;
        self.model_groups.select_all_model_group_name = false;
        self.model_groups.model_group_picker = Some(ModelGroupPicker::Members {
            group: group.to_owned(),
            row,
            anchor,
            members,
        });
    }

    pub(crate) fn toggle_model_group_visibility(&mut self, key: &str) {
        if camcraft_app::model::find_by_name(&self.world, key)
            .is_some_and(|entity| model_group::is_group(&self.world, &entity))
        {
            Self::toggle_visibility(&mut self.model_groups.hidden_model_groups, key);
            self.rebuild_hidden_model_members();
        }
    }

    fn rebuild_hidden_model_members(&mut self) {
        if self.model_groups.hidden_model_groups.is_empty() {
            self.model_groups.hidden_model_group_members.clear();
            return;
        }
        let hidden: HashSet<String> = self
            .model_groups
            .hidden_model_groups
            .iter()
            .cloned()
            .collect();
        self.model_groups.hidden_model_group_members = model_group::groups(&self.world)
            .into_iter()
            .filter(|(key, _)| hidden.contains(key.as_str()))
            .flat_map(|(_, definition)| definition.members)
            .collect();
    }

    /// Reconcile group-keyed view state with the current document. Keep a
    /// key's state only while that group still exists; a recreated key gets
    /// no view state from the group that used it before.
    pub(crate) fn reconcile_model_group_view(&mut self) {
        let groups = model_group::groups(&self.world);
        let keys: HashSet<String> = groups.iter().map(|(key, _)| key.clone()).collect();
        self.forget_group_folds(|key| !keys.contains(key));
        self.model_groups
            .hidden_model_groups
            .retain(|key| keys.contains(key.as_str()));

        if self
            .model_groups
            .rename_model_group
            .as_ref()
            .is_some_and(|(key, _)| !keys.contains(key.as_str()))
        {
            self.model_groups.rename_model_group = None;
            self.model_groups.select_all_model_group_name = false;
        }
        if self.model_groups.rename_model_group.is_none() {
            self.model_groups.select_all_model_group_name = false;
        }
        let picker_exists = self
            .model_groups
            .model_group_picker
            .as_ref()
            .is_none_or(|picker| match picker {
                ModelGroupPicker::ChooseGroup { model, .. } => {
                    model_group::groupable_model(&self.world, model)
                }
                ModelGroupPicker::Members { group, .. } => keys.contains(group.as_str()),
            });
        if !picker_exists {
            self.model_groups.model_group_picker = None;
        }
        if matches!(
            &self.ui_target,
            UiTarget::ModelGroup(key) if !keys.contains(key.as_str())
        ) {
            self.ui_target = UiTarget::None;
        }
        if matches!(
            &self.tree_menu,
            Some(TreeMenuTarget::ModelGroup { name, .. }) if !keys.contains(name.as_str())
        ) {
            self.tree_menu = None;
        }

        let hidden: HashSet<String> = self
            .model_groups
            .hidden_model_groups
            .iter()
            .cloned()
            .collect();
        self.model_groups.hidden_model_group_members = groups
            .into_iter()
            .filter(|(key, _)| hidden.contains(key.as_str()))
            .flat_map(|(_, definition)| definition.members)
            .collect();
        self.model_groups.synced_doc = Some(self.doc_version);
    }

    pub(crate) fn sync_model_group_view(&mut self) {
        if self.model_groups.synced_doc != Some(self.doc_version) {
            self.reconcile_model_group_view();
        }
    }

    pub(crate) fn run_action_with_model_groups(&mut self, action: CommandKind) {
        let before_entries = self.history.done_entry_ids();
        let before_doc = self.doc_version;
        self.run_action(action);
        let history_changed = self.history.done_entry_ids() != before_entries;
        if self.history.in_group() && history_changed { self.history.cancel_group(); }
        if history_changed || self.doc_version != before_doc { self.reconcile_model_group_view(); }
    }

    pub(crate) fn note_external_model_group_change(&mut self) {
        self.close_model_group_editors();
        self.reconcile_model_group_view();
    }

    fn forget_model_group_view_key(&mut self, key: &str) {
        let fold = model_group_fold_key(key);
        self.browser_folds.collapsed.remove(&fold);
        self.browser_folds.expanded.remove(&fold);
        self.model_groups
            .hidden_model_groups
            .retain(|name| name != key);
        if self
            .model_groups
            .rename_model_group
            .as_ref()
            .is_some_and(|(name, _)| name == key)
        {
            self.model_groups.rename_model_group = None;
            self.model_groups.select_all_model_group_name = false;
        }
        if matches!(
            &self.model_groups.model_group_picker,
            Some(ModelGroupPicker::Members { group, .. }) if group == key
        ) {
            self.model_groups.model_group_picker = None;
        }
        if matches!(&self.ui_target, UiTarget::ModelGroup(name) if name == key) {
            self.ui_target = UiTarget::None;
        }
        if matches!(
            &self.tree_menu,
            Some(TreeMenuTarget::ModelGroup { name, .. }) if name == key
        ) {
            self.tree_menu = None;
        }
        self.rebuild_hidden_model_members();
    }

    pub(crate) fn dispatch_create_model_group(
        &mut self,
        label: Option<String>,
        members: Vec<String>,
    ) {
        match commands::CreateModelGroup::new(&self.world, label.as_deref(), &members) {
            Ok(command) => {
                let key = command.name().to_owned();
                self.forget_model_group_view_key(&key);
                self.history.execute(&self.world, command);
                self.doc_version = self.doc_version.wrapping_add(1);
                self.set_model_group_expanded(&key, true);
                actions::target(self, UiTarget::ModelGroup(key.clone()));
                self.begin_model_group_rename(&key);
                self.model_groups.select_all_model_group_name = true;
                let label = model_group::group_label(&self.world, &key).unwrap_or(key.clone());
                *self.status = format!("created model group {label}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("model group not created: {err}")),
        }
    }

    pub(crate) fn dispatch_rename_model_group(&mut self, key: &str, label: String) {
        match commands::RenameModelGroup::new(&self.world, key, &label) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version = self.doc_version.wrapping_add(1);
                self.model_groups.rename_model_group = None;
                self.model_groups.select_all_model_group_name = false;
                *self.status = format!("renamed model group to {label}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("model group not renamed: {err}")),
        }
    }

    pub(crate) fn dispatch_set_model_group_members(&mut self, key: &str, members: Vec<String>) {
        match commands::SetModelGroupMembers::new(&self.world, key, &members) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version = self.doc_version.wrapping_add(1);
                self.model_groups.model_group_picker = None;
                let label =
                    model_group::group_label(&self.world, key).unwrap_or_else(|| key.to_owned());
                *self.status = format!("updated model group {label}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("model group not changed: {err}")),
        }
    }

    pub(crate) fn dispatch_delete_model_group(&mut self, key: &str) {
        match commands::DeleteModelGroup::new(&self.world, key) {
            Ok(command) => {
                let label =
                    model_group::group_label(&self.world, key).unwrap_or_else(|| key.to_owned());
                self.history.execute(&self.world, command);
                self.doc_version = self.doc_version.wrapping_add(1);
                self.forget_model_group_view_key(key);
                *self.status = format!("deleted model group {label} - kept its models");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("model group not deleted: {err}")),
        }
    }

    pub(crate) fn reset_model_group_view(&mut self) {
        self.model_groups = ModelGroupViewState::default();
        self.forget_group_folds(|_| true);
        if matches!(&self.ui_target, UiTarget::ModelGroup(_)) {
            self.ui_target = UiTarget::None;
        }
        if matches!(&self.tree_menu, Some(TreeMenuTarget::ModelGroup { .. })) {
            self.tree_menu = None;
        }
    }

    pub(crate) fn close_model_group_editors(&mut self) {
        self.model_groups.rename_model_group = None;
        self.model_groups.select_all_model_group_name = false;
        self.model_groups.model_group_picker = None;
    }

    pub(crate) fn refuse_grouped_fixture(&mut self, name: &str) -> bool {
        let Some((key, definition)) = model_group::group_of_model(&self.world, name) else {
            return false;
        };
        self.refuse(
            ErrorScope::Setup,
            format!(
                "fixture not marked: remove {name} from model group {} ({key}) first",
                definition.label
            ),
        );
        true
    }
}
