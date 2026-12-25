//! #4987 structural Move/Rotate interaction for a persistent model group.
//!
//! Provenance: CamCraft's own viewport and Browser interaction tests.
//! Gate map: covers ui::move_drag, ui::turn_drag,
//! ui::state_move_by, ui::egui_app::viewport_bar_controls.

use std::sync::Arc;

use camcraft_app::commands::{CreateModelGroup, ImportModel, MoveModel};
use camcraft_app::geometry::{Point3, Triangle, cube};
use camcraft_app::schema::Location;

use super::super::browser_tree::Leaf;
use super::*;
use crate::move_drag;
use crate::turn_drag;

fn loc(state: &State, name: &str) -> Location {
    let entity = model::find_by_name(&state.world, name).expect("model");
    model::transform_of(&state.world, &entity).unwrap_or_default()
}

fn group_harness(width: f32) -> (Harness<'static, ShellUi>, String) {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(width, 680.0))
        .build_ui_state(frame, ShellUi::seeded());
    harness.run();
    let state = &mut harness.state_mut().state;
    state.history.execute(
        &state.world,
        ImportModel::from_mesh(
            "Other",
            cube(Point3::new(0.0, 0.0, 0.0), Point3::new(30.0, 10.0, 8.0)),
        ),
    );
    state.history.execute(
        &state.world,
        MoveModel::new(
            &state.world,
            "Other",
            Location {
                pos: Point3::new(60.0, 10.0, 0.0),
                ..Location::default()
            },
        )
        .expect("place"),
    );
    let create = CreateModelGroup::new(
        &state.world,
        Some("Assembly"),
        &["Block".to_owned(), "Other".to_owned()],
    )
    .expect("group");
    let key = create.name().to_owned();
    state.history.execute(&state.world, create);
    state.doc_version += 1;
    crate::actions::target(state, UiTarget::ModelGroup(key.clone()));
    state
        .pending
        .push_back(CommandKind::Select(Some(key.clone())));
    state.drain_actions();
    harness.run();
    (harness, key)
}

fn start_move(harness: &mut Harness<'static, ShellUi>) -> egui::Pos2 {
    let state = &mut harness.state_mut().state;
    crate::actions::target(state, UiTarget::ModelGroup("ModelGroup1".into()));
    let handles = move_drag::arms_px(state);
    let (_, center, ball) = handles
        .into_iter()
        .find(|(axis, _, _)| *axis == 0)
        .expect("X group handle");
    let ball = egui::pos2(ball[0], ball[1]);
    let center = egui::pos2(center[0], center[1]);
    set_pos(harness, ball);
    button_at(
        harness,
        egui::PointerButton::Primary,
        ball,
        true,
    );
    let to = ball + (ball - center) * 0.35;
    set_pos(harness, to);
    assert!(harness.state().state.body_drag.is_some());
    to
}

fn press_key(harness: &mut Harness<'static, ShellUi>, key: Key) {
    harness.input_mut().events.push(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

#[test]
fn typed_group_move_and_turn_work_when_all_members_are_hidden() {
    let (mut harness, key) = group_harness(1280.0);
    press_nav(&mut harness, viewport_hud::Nav::Move);
    harness.run();
    harness.state_mut().state.toggle_model_group_visibility(&key);
    assert!(
        harness
            .state()
            .state
            .model_groups
            .hidden_model_group_members
            .contains("Block")
    );
    assert!(move_drag::arms_px(&harness.state().state).is_empty());
    assert!(turn_drag::rings_px(&harness.state().state).is_empty());
    assert!(harness.query_by_label("Move distance").is_some());
    assert!(harness.query_by_label("Rotate angle").is_none());
    let before_block = loc(&harness.state().state, "Block");
    let before_other = loc(&harness.state().state, "Other");
    harness.get_by_label("Axis Y").click();
    harness.run();
    harness.state_mut().state.handle_bar.move_draft = "7.5".into();
    harness.run();
    harness.get_by_label("Set").click();
    harness.run_steps(2);
    let moved_block = loc(&harness.state().state, "Block");
    assert!(
        (moved_block.pos.y - before_block.pos.y - 7.5).abs() < 1e-9,
        "before {before_block:?}, after {moved_block:?}, status {}, draft {}",
        harness.state().state.status,
        harness.state().state.handle_bar.move_draft
    );
    assert!(
        (loc(&harness.state().state, "Other").pos.y - before_other.pos.y - 7.5).abs() < 1e-9,
        "every hidden member receives the typed group move"
    );
    harness.state_mut().state.pending.push_back(CommandKind::Undo);
    harness.run_steps(2);
    assert_eq!(loc(&harness.state().state, "Block"), before_block);

    harness.get_by_label("Rotate value").click();
    harness.run();
    harness.get_by_label("Axis Z").click();
    harness.run();
    harness.state_mut().state.handle_bar.rotate_draft = "45".into();
    harness.run();
    harness.get_by_label("Set").click();
    harness.run_steps(2);
    assert!(loc(&harness.state().state, "Block").rot[2].abs() > 0.3);
    assert!(loc(&harness.state().state, "Other").rot[2].abs() > 0.3);
    harness.state_mut().state.pending.push_back(CommandKind::Undo);
    harness.run_steps(2);
    assert_eq!(loc(&harness.state().state, "Block"), before_block);
    assert_eq!(loc(&harness.state().state, "Other"), before_other);
}

#[test]
fn group_drag_cancels_on_escape_focus_pointer_loss_and_member_retarget() {
    let (mut harness, _) = group_harness(1000.0);
    press_nav(&mut harness, viewport_hud::Nav::Move);
    harness.run();
    let before = loc(&harness.state().state, "Block");
    harness.state_mut().state.history.mark_clean();

    let to = start_move(&mut harness);
    press_key(&mut harness, Key::Escape);
    button_at(
        &mut harness,
        egui::PointerButton::Primary,
        to,
        false,
    );
    harness.run_steps(2);
    assert!(harness.state().state.body_drag.is_none());
    assert!(!harness.state().state.history.is_dirty());

    let to = start_move(&mut harness);
    harness.input_mut().events.push(Event::WindowFocused(false));
    harness.run();
    harness.input_mut().events.push(Event::WindowFocused(true));
    button_at(
        &mut harness,
        egui::PointerButton::Primary,
        to,
        false,
    );
    harness.run_steps(2);
    assert!(harness.state().state.body_drag.is_none());

    let to = start_move(&mut harness);
    harness.input_mut().events.push(Event::PointerGone);
    harness.run();
    button_at(
        &mut harness,
        egui::PointerButton::Primary,
        to,
        false,
    );
    harness.run_steps(2);
    assert!(harness.state().state.body_drag.is_none());

    start_move(&mut harness);
    super::super::browser_pane::click(
        &mut harness.state_mut().state,
        Leaf::Model("Block".into()),
    );
    assert!(harness.state().state.body_drag.is_none());
    harness.state_mut().state.drain_actions();
    assert_eq!(
        harness.state().state.pane_target(),
        UiTarget::Model("Block".into())
    );
    assert!(crate::move_drag::one_part(&harness.state().state).is_some());
    assert!(!harness.state().state.history.is_dirty());
    assert_eq!(loc(&harness.state().state, "Block"), before);
}

#[test]
fn an_invalid_member_refuses_the_typed_group_action_by_name() {
    let (mut harness, key) = group_harness(1000.0);
    press_nav(&mut harness, viewport_hud::Nav::Move);
    harness.run();
    let right = model::find_by_name(&harness.state().state.world, "Other").expect("other");
    let bad = Triangle::new(
        Point3::new(f64::NAN, 0.0, 0.0),
        Point3::new(1.0, 0.0, 0.0),
        Point3::new(0.0, 1.0, 0.0),
    );
    model::set_facets(
        &harness.state().state.world,
        &right,
        Arc::from([bad]),
    );
    harness.state_mut().state.doc_version += 1;
    harness.run();
    harness.state_mut().state.history.mark_clean();
    harness.state_mut().state.handle_bar.move_draft = "4".into();
    super::super::viewport_bar::controls::apply_move_text(&mut harness.state_mut().state);
    harness.state_mut().state.drain_actions();
    assert!(!harness.state().state.history.is_dirty());
    assert!(
        harness.state().state.status.contains("Other"),
        "{}",
        harness.state().state.status
    );
    assert_eq!(harness.state().state.pane_target(), UiTarget::ModelGroup(key));
}
