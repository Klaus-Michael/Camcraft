//! Persistent model-group Browser, command and visibility tests (#4596).
//!
//! Provenance: CamCraft's own UI tests over the app's group commands.

use crate::state::{
    CommandKind, LayoutRequest, ModelGroupAction, ModelGroupPicker, Panel, State,
    TreeMenuTarget, UiTarget,
};
use camcraft_app::commands::{CreateModelGroup, ImportModel, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::{model, model_group};

use std::collections::HashMap;

use solidcraft_ui_kit::browser::BrowserState;

use super::super::browser_kit::{self, Act};
use super::super::browser_tree::{Leaf, browser_rows};
use super::super::tree_rows;
use super::*;

fn import(state: &mut State, name: &str) {
    let a = Point3::new(0.0, 0.0, 0.0);
    let b = Point3::new(1.0, 0.0, 0.0);
    let c = Point3::new(0.0, 1.0, 1.0);
    let mesh = Mesh::from_facets(vec![Triangle::new(a, b, c)]);
    state
        .history
        .execute(&state.world, ImportModel::from_mesh(name, mesh));
}

fn group(state: &mut State, label: &str, members: &[&str]) -> String {
    let members: Vec<String> = members.iter().map(|name| (*name).to_owned()).collect();
    let command = CreateModelGroup::new(&state.world, Some(label), &members).expect("group");
    let key = command.name().to_owned();
    state.history.execute(&state.world, command);
    key
}

fn model_rows(state: &State) -> Vec<(String, usize, Leaf)> {
    let (rows, leaves) = browser_rows(state);
    let start = leaves
        .iter()
        .position(|leaf| *leaf == Leaf::Parent(super::super::browser_tree::BrowserSection::Models))
        .expect("Models section");
    // #7697: nothing follows the Models section any more (the tools' own
    // section left the Browser), so it runs to the last row.
    let end = rows.len();
    rows[start + 1..end]
        .iter()
        .zip(&leaves[start + 1..end])
        .map(|(row, leaf)| (row.label.clone(), row.depth, leaf.clone()))
        .collect()
}

/// One model group row drawn by the kit Browser (#5952); the acts a click on
/// the accessible node `label` produced.
fn tree_click(label: &str) -> Vec<Act> {
    let rows = vec![tree_rows::Row {
        label: "Assembly".into(),
        suffix: String::new(),
        kind: tree_rows::Kind::ModelGroup(false),
        icon: None,
        state: None, live: None, mark: None,
        selected: false,
        hidden: false,
        depth: 1,
    }];
    let leaves = vec![Leaf::ModelGroup("Assembly".into())];
    let mut harness = Harness::builder()
        .with_size(Vec2::new(320.0, 160.0))
        .build_ui_state(
            move |ui, (browser, acts): &mut (BrowserState, Vec<Act>)| {
                let (_, next) = browser_kit::show(ui, browser, &rows, &leaves, &HashMap::new(), None);
                acts.extend(next);
            },
            (BrowserState::default(), Vec::new()),
        );
    harness.run_steps(3);
    harness.get_by_label(label).click();
    harness.run_steps(3);
    std::mem::take(&mut harness.state_mut().1)
}

#[test]
fn model_rows_put_groups_then_stored_members_then_ungrouped_models() {
    let mut state = State::new();
    for name in ["A", "B", "C", "Fixture"] {
        import(&mut state, name);
    }
    let first = group(&mut state, "First", &["B", "A"]);
    let second = group(&mut state, "Second", &["A"]);
    state.history.execute(
        &state.world,
        TagFixture::new(&state.world, "Fixture", None).expect("fixture"),
    );
    state.set_model_group_expanded(&first, true);
    state.set_model_group_expanded(&second, true);
    assert_eq!(
        model_rows(&state),
        vec![
            ("First".into(), 1, Leaf::ModelGroup(first)),
            ("B".into(), 2, Leaf::Model("B".into())),
            ("Second".into(), 1, Leaf::ModelGroup(second)),
            ("A".into(), 2, Leaf::Model("A".into())),
            ("C".into(), 1, Leaf::Model("C".into())),
            ("Fixture".into(), 1, Leaf::Model("Fixture".into())),
        ],
    );
    let (rows, leaves) = browser_rows(&state);
    let fixture = leaves
        .iter()
        .position(|leaf| leaf == &Leaf::Model("Fixture".into()))
        .expect("fixture row");
    assert_eq!(rows[fixture].kind, tree_rows::Kind::Fixture);
}

#[test]
fn group_row_click_targets_only_group_and_disclosure_has_its_own_hit() {
    let mut state = State::new();
    import(&mut state, "A");
    let key = group(&mut state, "Assembly", &["A"]);
    state
        .pending
        .push_back(CommandKind::Select(Some("A".into())));
    state.drain_actions();
    super::super::browser_pane::click(&mut state, Leaf::ModelGroup(key.clone()));
    assert_eq!(state.pane_target(), UiTarget::ModelGroup(key.clone()));
    assert!(
        matches!(state.pending.back(), Some(CommandKind::Select(Some(selected))) if selected == &key),
        "a group click selects only the group entity"
    );
    state.drain_actions();
    assert_eq!(state.selected_names(), vec![key]);

    let disclosure = tree_click("Expand model group Assembly");
    assert_eq!(disclosure, vec![Act::Fold(0, true)], "the arrow folds and does not click the row");
    let row = tree_click("Browser: Assembly");
    assert_eq!(row, vec![Act::Click(0)], "the row clicks and does not fold");
}

#[test]
fn create_then_rename_are_two_history_steps() {
    let mut state = State::new();
    import(&mut state, "A");
    state
        .pending
        .push_back(CommandKind::Select(Some("A".into())));
    state.pending.push_back(CommandKind::ModelGroup(ModelGroupAction::Create {
        label: None,
        members: vec!["A".into()],
    }));
    state.drain_actions();
    assert_eq!(state.ui_target, UiTarget::ModelGroup("ModelGroup1".into()),);
    assert_eq!(
        state.model_groups.rename_model_group,
        Some(("ModelGroup1".into(), "ModelGroup1".into())),
    );
    assert!(state.model_group_expanded("ModelGroup1"));
    assert!(state.model_groups.select_all_model_group_name);
    assert_eq!(
        state.selected_names(),
        vec!["ModelGroup1".to_owned()],
        "the generated group is the selected entity during rename"
    );

    state.pending.push_back(CommandKind::ModelGroup(ModelGroupAction::Rename {
        key: "ModelGroup1".into(),
        label: "Assembly".into(),
    }));
    state.drain_actions();
    assert_eq!(
        model_group::group_label(&state.world, "ModelGroup1").as_deref(),
        Some("Assembly"),
    );
    assert!(state.history.undo(&state.world));
    assert_eq!(
        model_group::group_label(&state.world, "ModelGroup1").as_deref(),
        Some("ModelGroup1"),
    );
    assert!(state.history.undo(&state.world));
    assert!(model_group::groups(&state.world).is_empty());
}

#[test]
fn model_group_eyes_preserve_individual_eyes_and_handles_use_effective_state() {
    let mut state = State::new();
    import(&mut state, "A");
    import(&mut state, "B");
    let key = group(&mut state, "Assembly", &["A", "B"]);
    state.hidden_models.push("B".into());
    state
        .pending
        .push_back(CommandKind::Select(Some("A".into())));
    state.drain_actions();

    super::super::browser_pane::eye(&mut state, &Leaf::ModelGroup(key.clone()));
    assert!(state.model_hidden_in_view("A"));
    assert!(state.model_hidden_in_view("B"));
    assert!(crate::move_drag::one_part(&state).is_none());
    assert!(super::super::world::collect(&state).parts.is_empty());
    super::super::browser_pane::eye(&mut state, &Leaf::ModelGroup(key.clone()));
    assert!(!state.model_hidden_in_view("A"));
    assert!(state.model_hidden_in_view("B"));
    assert!(state.hidden_models.iter().any(|name| name == "B"));
    assert!(crate::move_drag::one_part(&state).is_some());
    assert_eq!(super::super::world::collect(&state).parts.len(), 1);

    crate::actions::target(&mut state, UiTarget::ModelGroup(key));
    assert!(crate::move_drag::one_part(&state).is_none());
}

#[test]
fn menus_open_ordered_choosers_and_group_delete_keeps_models() {
    let mut state = State::new();
    for name in ["A", "B", "C"] {
        import(&mut state, name);
    }
    let key = group(&mut state, "Assembly", &["A", "B"]);
    let rows = super::super::fixture_menu::menu_rows(
        &state,
        &TreeMenuTarget::Model {
            name: "A".into(),
            row: 2,
        },
    );
    assert_eq!(
        rows.iter()
            .map(|(label, _)| label.as_str())
            .collect::<Vec<_>>(),
        [
            "Model",
            "Duplicate model",
            "Fixture",
            "Use as fixture",
            "Delete",
            "Group",
            "Move to group…",
            "Remove from group"
        ],
    );
    assert!(matches!(
        &rows[7].1,
        Some(CommandKind::ModelGroup(ModelGroupAction::SetMembers {
            key: row_key,
            members,
        }))
            if row_key == &key && members == &vec!["B".to_owned()]
    ));
    let rows = super::super::fixture_menu::menu_rows(
        &state,
        &TreeMenuTarget::ModelGroup {
            name: key.clone(),
            row: 1,
        },
    );
    assert_eq!(
        rows.iter()
            .map(|(label, _)| label.as_str())
            .collect::<Vec<_>>(),
        [
            "Model group",
            "Rename",
            "Add models…",
            "Hide group",
            "Delete group (keep models)"
        ],
    );
    assert!(matches!(
        &rows[2].1,
        Some(CommandKind::ModelGroup(ModelGroupAction::OpenMembers {
            group,
            row: Some(1),
            anchor: None,
        }))
            if group == &key
    ));
    state.pending.push_back(
        rows.into_iter()
            .nth(2)
            .and_then(|(_, command)| command)
            .expect("open members"),
    );
    state.drain_actions();
    assert!(matches!(
        &state.model_groups.model_group_picker,
        Some(ModelGroupPicker::Members { members, .. })
            if members == &vec!["A".to_owned(), "B".to_owned()]
    ));
    assert_eq!(
        super::super::model_group_menu::append_member(&state.world, &key, "C"),
        Some(vec!["A".into(), "B".into(), "C".into()]),
    );

    state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::Delete(key.clone())));
    state.drain_actions();
    assert!(model_group::group_label(&state.world, &key).is_none());
    assert!(model::find_by_name(&state.world, "A").is_some());
    assert!(model::find_by_name(&state.world, "B").is_some());
    assert!(state.history.undo(&state.world));
    assert_eq!(
        model_group::group_members(&state.world, &key),
        Some(vec!["A".into(), "B".into()])
    );
}

#[test]
fn paste_operation_names_skip_group_and_operation_labels() {
    let mut shell = ShellUi::seeded();
    shell.state.copy_operation("Contour1");
    shell
        .state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::Create {
            label: Some("Contour1 Copy".into()),
            members: vec!["Block".into()],
        }));
    shell.state.pending.push_back(CommandKind::RenameOperation {
        name: "Contour1".into(),
        label: "Contour1 Copy 2".into(),
    });
    shell.state.drain_actions();

    shell.state.paste_operation();
    shell.state.drain_actions();
    assert!(model::find_by_name(&shell.state.world, "Contour1 Copy 3").is_some());
}

#[test]
fn duplicate_model_reopens_a_closed_properties_panel() {
    let mut harness = shell_harness();
    harness
        .state_mut()
        .dock
        .apply(LayoutRequest::Toggle(Panel::Properties));
    harness.run_steps(2);
    assert!(
        !harness.state().dock.is_open(&Tab::Properties),
        "Properties starts closed"
    );

    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::DuplicateModel("Block".to_string()));
    harness.run_steps(3);

    assert!(
        harness.state().dock.is_open(&Tab::Properties),
        "duplicating a model opens Properties"
    );
    assert!(matches!(
        harness.state().state.pane_target(),
        UiTarget::Model(name) if name == "Block (2)"
    ));
}

#[test]
fn a_grouped_model_is_not_silently_converted_to_a_fixture() {
    let mut state = State::new();
    import(&mut state, "A");
    group(&mut state, "Assembly", &["A"]);
    state.run(CommandKind::TagFixture {
        name: "A".into(),
        setup: None,
    });
    let entity = model::find_by_name(&state.world, "A").expect("model");
    assert!(!model::is_fixture(&state.world, &entity));
    assert!(state.status.contains("remove A from model group"));
    assert_eq!(
        model_group::group_members(&state.world, "ModelGroup1"),
        Some(vec!["A".into()])
    );
}

/// The quick-add naming law (M9.1): a press names its operation after the
/// kind's own label, and the number runs past taken entity names and
/// reserved group labels, not the count. The names may carry spaces
/// ("2D Pocket1"): the label is quoted verbatim, exactly what the
/// ribbon cell and the retype menu row say.
#[test]
fn quick_add_names_past_taken_names_and_group_labels() {
    let mut harness = shell_harness();
    {
        let sh = harness.state_mut();
        for name in ["2D Pocket1", "2D Pocket3"] {
            sh.state.pending.push_back(CommandKind::CreateOperation {
                name: name.into(),
                tool: "EM-0600-4FL".into(),
                src: SrcRef::Stock,
                params: crate::operations::quick_params(2),
            });
        }
        sh.state.pending.push_back(CommandKind::ModelGroup(crate::state::ModelGroupAction::Create { label: Some("2D Pocket2".into()), members: vec!["Block".into()] }));
    }
    harness.run_steps(2);
    crate::actions::add_operation(&mut harness.state_mut().state, 2);
    harness.run_steps(2);
    let st = &harness.state().state;
    assert!(
        model::find_by_name(&st.world, "2D Pocket4").is_some(),
        "quick-add must advance past the reserved group label (status: {})",
        st.status
    );
    assert!(
        matches!(&st.ui_target, UiTarget::Operation(n) if n == "2D Pocket4"),
        "the press click-throughs to the op it just named: {:?}",
        st.ui_target
    );
}
