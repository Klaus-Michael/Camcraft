//! Undoable and UI actions for persistent model groups.
//!
//! Provenance: CamCraft's own Browser command and model-group transform laws.

use camcraft_app::commands::ModelGroupTransformPlan;

use crate::state::State;

#[derive(Clone, Debug)]
pub enum ModelGroupAction {
    Create {
        label: Option<String>,
        members: Vec<String>,
    },
    Rename {
        key: String,
        label: String,
    },
    SetMembers {
        key: String,
        members: Vec<String>,
    },
    Delete(String),
    BeginRename(String),
    OpenChoice {
        model: String,
        row: usize,
    },
    OpenMembers {
        group: String,
        row: Option<usize>,
        anchor: Option<[f32; 2]>,
    },
    MoveBy {
        group: ModelGroupTransformPlan,
        axis: usize,
        distance: f64,
    },
    TurnBy {
        group: ModelGroupTransformPlan,
        axis: usize,
        angle_rad: f64,
    },
    ToggleVisibility(String),
}

impl State {
    pub(crate) fn run_model_group_action(&mut self, action: ModelGroupAction) {
        match action {
            ModelGroupAction::Create { label, members } => {
                self.dispatch_create_model_group(label, members);
            }
            ModelGroupAction::Rename { key, label } => {
                self.dispatch_rename_model_group(&key, label);
            }
            ModelGroupAction::SetMembers { key, members } => {
                self.dispatch_set_model_group_members(&key, members);
            }
            ModelGroupAction::Delete(key) => self.dispatch_delete_model_group(&key),
            ModelGroupAction::BeginRename(key) => self.begin_model_group_rename(&key),
            ModelGroupAction::OpenChoice { model, row } => {
                self.open_model_group_choice(&model, row);
            }
            ModelGroupAction::OpenMembers { group, row, anchor } => {
                self.open_model_group_members(&group, row, anchor);
            }
            ModelGroupAction::MoveBy { group, axis, distance } => {
                self.move_model_group_by(&group, axis, distance);
            }
            ModelGroupAction::TurnBy { group, axis, angle_rad } => {
                self.turn_model_group_by(&group, axis, angle_rad);
            }
            ModelGroupAction::ToggleVisibility(key) => {
                self.toggle_model_group_visibility(&key);
            }
        }
    }
}
