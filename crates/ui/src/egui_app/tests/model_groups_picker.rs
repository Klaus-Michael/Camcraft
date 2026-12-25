//! Persistent model-group picker and live-edit regressions (#4596).
//!
//! Provenance: CamCraft's own UI tests over the app's group commands.

use camcraft_app::testkit;
use camcraft_app::commands::{
    CreateModelGroup, DeleteModelGroup, RenameModelGroup, SetModelGroupMembers,
};
use camcraft_app::model_group;
use crate::state::{CommandKind, ModelGroupAction, ModelGroupPicker, State};

use super::super::shell::Tab;
use super::super::browser_tree::BrowserSection;
use super::*;

#[path = "model_groups_picker_keys.rs"]
mod keys;

fn part(state: &mut State, name: &str) {
    let _ = testkit::model(&state.world, name);
}

fn group(state: &mut State, label: &str, members: &[&str]) -> String {
    let members: Vec<String> = members.iter().map(|name| (*name).to_owned()).collect();
    let command =
        CreateModelGroup::new(&state.world, Some(label), &members).expect("create group");
    let key = command.name().to_owned();
    state.history.execute(&state.world, command);
    key
}

#[test]
fn member_checklist_appends_in_picker_order_and_applies_one_command() {
    let mut harness = shell_harness();
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::Create {
            label: Some("Assembly".into()),
            members: Vec::new(),
        }));
    harness.run_steps(3);
    harness.get_by_label("Add models…").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::accesskit::Role::CheckBox, "Block")
        .click();
    harness.run();
    assert!(
        matches!(
            &harness.state().state.model_groups.model_group_picker,
            Some(ModelGroupPicker::Members { members, .. }) if members == &vec!["Block".to_owned()]
        ),
        "checking Block updates the active member draft"
    );
    harness.get_by_label("Apply members").click();
    harness.run_steps(2);
    assert_eq!(
        model_group::group_members(&harness.state().state.world, "ModelGroup1"),
        Some(vec!["Block".into()]),
    );
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::Undo);
    harness.run_steps(2);
    assert_eq!(
        model_group::group_members(&harness.state().state.world, "ModelGroup1"),
        Some(Vec::new()),
    );
}

#[test]
fn generated_group_rename_commits_on_enter_and_escape_clears_only_draft() {
    let mut harness = shell_harness();
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::Create {
            label: None,
            members: vec!["Block".into()],
        }));
    harness.run_steps(5);
    harness
        .get_all_by_role(egui::accesskit::Role::TextInput)
        .next()
        .expect("group name field")
        .type_text("Assembly");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    assert_eq!(
        model_group::group_label(&harness.state().state.world, "ModelGroup1").as_deref(),
        Some("Assembly"),
    );

    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::BeginRename(
            "ModelGroup1".into(),
        )));
    harness.run_steps(2);
    harness
        .get_all_by_role(egui::accesskit::Role::TextInput)
        .next()
        .expect("rename field")
        .type_text("Discard");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(harness.state().state.model_groups.rename_model_group.is_none());
    assert_eq!(
        model_group::group_label(&harness.state().state.world, "ModelGroup1").as_deref(),
        Some("Assembly"),
    );
}

#[test]
fn external_group_changes_drop_stale_drafts_and_recreated_view_state() {
    let mut state = State::new();
    part(&mut state, "A");
    part(&mut state, "B");
    let key = group(&mut state, "Assembly", &["A"]);
    state.begin_model_group_rename(&key);
    state.history.execute(
        &state.world,
        RenameModelGroup::new(&state.world, &key, "Agent name").expect("external rename"),
    );
    state.note_external_model_group_change();
    assert!(state.model_groups.rename_model_group.is_none());

    state.open_model_group_members(&key, None, Some([10.0, 20.0]));
    state.history.execute(
        &state.world,
        SetModelGroupMembers::new(&state.world, &key, &["A".into(), "B".into()])
            .expect("external members"),
    );
    state.note_external_model_group_change();
    assert!(state.model_groups.model_group_picker.is_none());

    state.set_model_group_expanded(&key, true);
    state.model_groups.hidden_model_groups.push(key.clone());
    state.history.execute(
        &state.world,
        DeleteModelGroup::new(&state.world, &key).expect("external delete"),
    );
    state.note_external_model_group_change();
    assert!(!state.model_group_expanded(&key));
    assert!(state.model_groups.hidden_model_groups.is_empty());
    assert!(state.history.undo(&state.world));
    state.note_external_model_group_change();
    assert!(!state.model_group_expanded(&key));
    assert!(state.model_groups.hidden_model_groups.is_empty());
}

#[test]
fn rename_reveals_a_collapsed_models_section_and_closed_browser() {
    let mut harness = shell_harness();
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::Create {
            label: Some("Assembly".into()),
            members: vec!["Block".into()],
        }));
    harness.run_steps(4);
    harness.state_mut().state.model_groups.rename_model_group = None;
    harness.state_mut().state.set_browser_open(false);
    harness
        .state_mut()
        .dock
        .apply(crate::state::LayoutRequest::Toggle(
            crate::state::Panel::Browser,
        ));
    harness.run_steps(2);
    assert!(!harness.state().dock.is_open(&Tab::Browser));

    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::BeginRename(
            "ModelGroup1".into(),
        )));
    harness.run_steps(4);
    assert!(harness.state().state.section_open(BrowserSection::Models));
    assert!(harness.state().dock.is_open(&Tab::Browser));
    assert!(harness.state().state.model_groups.rename_model_group.is_some());
    assert!(
        harness
            .query_by_role_and_label(
                egui::accesskit::Role::TextInput,
                "Model group name",
            )
            .is_some()
    );
}

/// A shell with one empty group "Assembly" (key `ModelGroup1`) and the
/// seeded model "Block".
fn grouped_shell() -> Harness<'static, ShellUi> {
    let mut harness = shell_harness();
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::Create {
            label: Some("Assembly".into()),
            members: Vec::new(),
        }));
    harness.run_steps(3);
    harness
}

fn picker_open(harness: &Harness<'static, ShellUi>) -> bool {
    harness.state().state.model_groups.model_group_picker.is_some()
}

/// #6302: the group chooser is a kit menu. A group row adds the model with
/// one `SetMembers` command and closes the chooser (the old panel did too).
#[test]
fn choose_group_row_adds_the_model_and_closes_the_chooser() {
    let mut harness = grouped_shell();
    harness.state_mut().state.open_model_group_choice("Block", 0);
    harness.run_steps(3);
    assert!(picker_open(&harness));
    harness.get_by_label("Assembly (0)").click();
    harness.run_steps(3);
    assert_eq!(
        model_group::group_members(&harness.state().state.world, "ModelGroup1"),
        Some(vec!["Block".into()]),
    );
    assert!(!picker_open(&harness));
}

/// A click on the group that already holds the model changes nothing and
/// leaves the chooser open (the old `!is_current` guard).
#[test]
fn choose_group_row_of_the_current_group_is_a_no_op() {
    let mut harness = grouped_shell();
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::SetMembers {
            key: "ModelGroup1".into(),
            members: vec!["Block".into()],
        }));
    harness.run_steps(3);
    let undo_before = harness.state().state.history.can_undo();
    harness.state_mut().state.open_model_group_choice("Block", 0);
    harness.run_steps(3);
    harness.get_by_label("Assembly (1)").click();
    harness.run_steps(3);
    assert!(picker_open(&harness), "the chooser stays open");
    assert_eq!(
        model_group::group_members(&harness.state().state.world, "ModelGroup1"),
        Some(vec!["Block".into()]),
    );
    assert_eq!(harness.state().state.history.can_undo(), undo_before);
}

/// Cancel closes the member checklist and writes nothing, also after a
/// box was ticked.
#[test]
fn member_checklist_cancel_writes_nothing() {
    let mut harness = grouped_shell();
    harness.get_by_label("Add models…").click();
    harness.run_steps(3);
    harness.get_by_label("Block").click();
    harness.run_steps(2);
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(!picker_open(&harness));
    assert_eq!(
        model_group::group_members(&harness.state().state.world, "ModelGroup1"),
        Some(Vec::new()),
    );
}
