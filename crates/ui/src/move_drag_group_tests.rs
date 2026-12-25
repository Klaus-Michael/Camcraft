//! #4987 group target, preview, cache and stale-release Move tests.
//!
//! Provenance: CamCraft's own group transform and frame-cost tests.
//! Gate map: covers ui::move_drag, ui::transform_target,
//! ui::state_move_by.

use camcraft_app::commands::{
    CreateModelGroup, ImportModel, MoveModel, SetModelGroupMembers,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;

use crate::interact::project_uv;
use crate::move_drag::{self, arms_px, handles};
use crate::state::{CommandKind, ModelGroupAction, State, UiTarget};

fn run(state: &mut State, command: CommandKind) {
    state.pending.push_back(command);
    state.drain_actions();
}

fn px(state: &State, point: [f64; 3]) -> [f32; 2] {
    let mvp = state.cam.mvp(800.0 / 600.0);
    let uv = project_uv(&mvp, point).expect("in front of the camera");
    [uv[0] * 800.0, uv[1] * 600.0]
}

fn computes(state: &State) -> u64 {
    state
        .move_center
        .lock()
        .map(|cache| cache.computes)
        .unwrap_or(u64::MAX)
}

fn group() -> State {
    let mut state = State::new();
    let mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0));
    state
        .history
        .execute(&state.world, ImportModel::from_mesh("Left", mesh.clone()));
    state
        .history
        .execute(&state.world, ImportModel::from_mesh("Right", mesh));
    state.history.execute(
        &state.world,
        MoveModel::new(
            &state.world,
            "Right",
            camcraft_app::schema::Location {
                pos: Point3::new(20.0, 0.0, 0.0),
                ..camcraft_app::schema::Location::default()
            },
        )
        .expect("place right"),
    );
    let create = CreateModelGroup::new(
        &state.world,
        Some("Assembly"),
        &["Left".to_owned(), "Right".to_owned()],
    )
    .expect("group");
    let key = create.name().to_owned();
    state.history.execute(&state.world, create);
    crate::actions::target(&mut state, UiTarget::ModelGroup(key.clone()));
    run(&mut state, CommandKind::Select(Some(key)));
    state.viewport_rect = ([0.0, 0.0], [800.0, 600.0]);
    run(&mut state, CommandKind::FrameAll);
    state.move_handles = true;
    state.rotate_handles = true;
    state
}

#[test]
fn a_group_handle_uses_all_members_and_previews_every_visible_member() {
    let mut state = group();
    state.hidden_models.push("Right".into());
    let h = handles(&state).expect("one visible member is enough to grab the group");
    assert!(
        (h.center[0] - 15.0).abs() < 1e-9 && (h.center[1] - 5.0).abs() < 1e-9,
        "hidden Right still sets the combined bounds centre: {:?}",
        h.center
    );
    let before = crate::egui_app::world::collect(&state);
    let ball = arms_px(&state)
        .into_iter()
        .find(|arm| arm.0 == 0)
        .map(|arm| arm.2)
        .expect("X ball");
    assert!(move_drag::press(&mut state, ball));
    let to = px(
        &state,
        [h.center[0] + h.len + 6.0, h.center[1], h.center[2]],
    );
    move_drag::motion(&mut state, to);
    let preview = move_drag::preview_offset(&state, "Left").expect("visible preview");
    assert_eq!(
        move_drag::preview_offset(&state, "Right"),
        Some(preview),
        "the hidden member participates in the shared preview state"
    );
    let during = crate::egui_app::world::collect(&state);
    assert_eq!(during.parts.len(), 1, "hidden group members stay hidden");
    assert_ne!(before.parts[0].verts, during.parts[0].verts);
    state.history.mark_clean();
    move_drag::release(&mut state);
    assert!(matches!(
        state.pending.front(),
        Some(CommandKind::ModelGroup(ModelGroupAction::MoveBy { group, .. }))
            if group.members() == ["Left".to_owned(), "Right".to_owned()]
    ));
    state.drain_actions();
    assert!(state.history.is_dirty(), "one release is one history action");
    assert!(state.history.undo(&state.world));
    assert!(!state.history.is_dirty());
}

#[test]
fn a_group_centre_cache_keys_every_member_and_refuses_stale_release() {
    let mut state = group();
    assert!(handles(&state).is_some());
    let once = computes(&state);
    for _ in 0..5 {
        assert!(handles(&state).is_some());
        assert_eq!(arms_px(&state).len(), 3);
    }
    assert_eq!(computes(&state), once, "a still group frame walks no facets");
    let h = handles(&state).expect("group handles");
    let ball = arms_px(&state)
        .into_iter()
        .find(|arm| arm.0 == 1)
        .map(|arm| arm.2)
        .expect("Y ball");
    assert!(move_drag::press(&mut state, ball));
    let to = px(
        &state,
        [h.center[0], h.center[1] + h.len + 6.0, h.center[2]],
    );
    move_drag::motion(&mut state, to);
    state.history.execute(
        &state.world,
        SetModelGroupMembers::new(&state.world, "ModelGroup1", &["Left".to_owned()])
            .expect("membership"),
    );
    state.history.mark_clean();
    move_drag::release(&mut state);
    state.drain_actions();
    assert!(!state.history.is_dirty(), "the stale release enters no history");
    assert!(state.status.contains("changed membership"), "{}", state.status);
    let left = model::find_by_name(&state.world, "Left").expect("left");
    let left = model::transform_of(&state.world, &left).unwrap_or_default();
    assert!(left.pos.y.abs() < 1e-12, "the refused drag did not move Left");

    state.history.execute(
        &state.world,
        MoveModel::new(
            &state.world,
            "Left",
            camcraft_app::schema::Location {
                pos: Point3::new(0.0, 3.0, 0.0),
                ..camcraft_app::schema::Location::default()
            },
        )
        .expect("move member"),
    );
    state.ui_target = UiTarget::ModelGroup("ModelGroup1".into());
    assert!(handles(&state).is_some());
    assert_eq!(computes(&state), once + 1, "a changed member pose invalidates the key");
}

#[test]
fn an_all_hidden_group_has_no_grabbable_handles() {
    let mut state = group();
    state.toggle_model_group_visibility("ModelGroup1");
    assert!(handles(&state).is_none());
    assert!(matches!(
        crate::transform_target::resolve(&state),
        Ok(Some(crate::transform_target::TransformTarget::Group { .. }))
    ));
}

/// #8304 for a group: the view shows another setup than the active one, so no
/// handle is there and a typed distance or angle queues nothing.
#[test]
fn a_group_does_not_move_while_the_view_shows_another_setup() {
    use crate::egui_app::viewport_bar::controls::{apply_move_text, apply_turn_text};
    let mut state = group();
    state.handle_bar.move_draft = "5".into();
    state.handle_bar.rotate_draft = "30".into();
    state.play_elsewhere = true;
    assert!(handles(&state).is_none(), "no arms");
    assert!(crate::turn_drag::rings(&state).is_none(), "no rings");
    apply_move_text(&mut state);
    assert!(state.status.contains("part not moved: select one shown part"), "{}", *state.status);
    apply_turn_text(&mut state);
    assert!(state.status.contains("part not turned: select one shown part"), "{}", *state.status);
    assert!(state.pending.is_empty(), "nothing is queued");
    state.play_elsewhere = false;
    assert!(handles(&state).is_some());
    apply_move_text(&mut state);
    assert_eq!(state.pending.len(), 1, "the active setup is shown again");
}
