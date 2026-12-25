//! #2884: the "Rest machining" group on the 2D Adaptive page (`Passes`
//! tab) - default off, the header switch seeds the previous-operations
//! source and an allowance of 0, draft edits commit through
//! `EditOperationParams` on Apply (undo and redo included), and the
//! `rest_op` refusals (Trochoidal, arc turns, corner relief, tilt) show
//! in the group and on Apply before they are refused.
//! Gate map: covers ui::egui_app::rest_adaptive_page,
//! ui::egui_app::mill2d_pocket_page (the Adaptive2D arm).
//! Provenance: our own page law over `camcraft_app::machining2d::RestParams`;
//! no vendor material involved.

use egui::Vec2;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use crate::egui_app::issues_card::rows::collect;
use crate::egui_app::test_harness::Harness;

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, SetUnits};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining2d::{
    AdaptiveMethod, AdaptiveTrochParams, CornerRelief, CornerReliefKind, RestParams, RestSource,
};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::rest_op::{
    REST_ADAPTIVE_ARC_TURNS, REST_ADAPTIVE_CORNER_RELIEF, REST_ADAPTIVE_TILTED, REST_ADAPTIVE_TROCHOIDAL,
};
use camcraft_app::operation::{Height, KindInfo, OpParams, OpType, SrcRef, Tilt};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::units::Unit;

use super::op_tabs::SECTIONS;
use crate::state::{CommandKind, ErrorScope, State, UiTarget};

const REST_FIELDS: [&str; 1] = ["Rest allowance"];

fn kind_index(ty: OpType) -> usize {
    KindInfo::ALL.iter().position(|k| k.ty == ty).expect("registered op kind")
}

fn sec_index(name: &str) -> usize {
    SECTIONS.iter().position(|s| *s == name).expect("registered section")
}

/// A 2D Adaptive with the given rest group (the literal of
/// `rest_adaptive_op.rs`, in page-fixture values).
fn adaptive(rest: Option<RestParams>) -> OpParams {
    OpParams::Adaptive2D {
        rest,
        blend_radius: None,
        blend_turns: false,
        links: camcraft_app::links::Links::PLANAR,
        stepover: 1.5,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(5.0),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        method: AdaptiveMethod::Spiral,
        troch: AdaptiveTrochParams::default(),
        corner_relief: Default::default(),
        pass_start: Default::default(),
        tilt: None,
        picks: Default::default(),
    }
}

/// Stock, a 40x40x10 part, an EM-0400-2FL (4 mm) tool and a 2D Adaptive
/// named "A1" opened on the `Passes` tab.
pub(crate) fn opened_adaptive(rest: Option<RestParams>) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    let em = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog entry");
    state.history.execute(&state.world, AddTool::new(&state.world, "EM-0400-2FL", em).expect("tool"));
    state.history.execute(
        &state.world,
        ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))),
    );
    state.history.execute(
        &state.world,
        CreateOperation::new(&state.world, "A1", "EM-0400-2FL", SrcRef::Stock, adaptive(rest))
            .expect("operation"),
    );
    state.pending.push_back(CommandKind::Select(Some("A1".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("A1".into());
    state.op_tab = sec_index("Passes");
    state.sync_ops_ui();
    state
}

pub(crate) fn page(state: State) -> Harness<'static, State> {
    Harness::builder()
        .with_size(Vec2::new(620.0, 1400.0))
        .build_ui_state(|ui, st: &mut State| super::pages::properties(ui, st, &super::theme::current()), state)
}

fn live_rest(state: &State) -> Option<RestParams> {
    match model::find_by_name(&state.world, "A1").and_then(|e| model::operation_of(&state.world, &e))?.params {
        OpParams::Adaptive2D { rest, .. } => rest,
        _ => panic!("A1 must stay a 2D Adaptive"),
    }
}

fn draft_rest(state: &State) -> Option<RestParams> {
    match state.op_ui.params {
        OpParams::Adaptive2D { rest, .. } => rest,
        _ => panic!("draft must stay a 2D Adaptive"),
    }
}

fn on_row<'a>(h: &'a Harness<'static, State>, label: &str, role: Role) -> egui_kittest::Node<'a> {
    let lab = h.get_by_label(label).rect();
    h.query_all_by(move |n| n.role() == role)
        .find(|n| {
            let c = n.rect().center().y;
            c >= lab.top() - 2.0 && c <= lab.bottom() + 2.0
        })
        .unwrap_or_else(|| panic!("expected {role:?} on row {label:?}"))
}

fn set_row_number(h: &mut Harness<'static, State>, label: &str, text: &str) {
    let spin_rect = on_row(h, label, Role::SpinButton).rect();
    on_row(h, label, Role::SpinButton).click();
    h.run();
    h.query_all_by(|n| n.role() == Role::SpinButton)
        .find(|n| (n.rect().top() - spin_rect.top()).abs() < 1.0)
        .expect("editing spin button")
        .type_text(text);
    h.run();
    // Commit without Tab-ring navigation pre-focusing the next field.
    h.get_by_role_and_label(Role::Label, label).click();
    h.run_steps(2);
}

fn click_apply(h: &mut Harness<'static, State>) {
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    h.run();
}

#[test]
fn rest_group_defaults_off_on_adaptive_passes_only_and_hides_fields_when_off() {
    let mut h = page(opened_adaptive(None));
    h.run();

    assert!(h.query_by_label("Rest machining").is_some(), "Adaptive Passes shows Rest machining group");
    let switch = on_row(&h, "Rest machining", Role::CheckBox);
    assert_eq!(switch.accesskit_node().role(), Role::CheckBox);
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::False), "off by default");

    for field in REST_FIELDS {
        assert!(h.query_by_label(field).is_none(), "{field} stays hidden while rest is off");
    }

    for tab in ["Geometry", "Heights", "Lead in / Lead out", "Feeds"] {
        h.state_mut().op_tab = sec_index(tab);
        h.run();
        assert!(h.query_by_label("Rest machining").is_none(), "Rest machining must not appear on {tab}");
    }

    h.state_mut().op_tab = sec_index("Passes");
    for ty in [OpType::Offset2D, OpType::Face] {
        let cur = h.state().op_ui.params.clone();
        h.state_mut().op_ui.params = crate::operations::retype(&cur, kind_index(ty));
        h.run();
        assert!(h.query_by_label("Rest machining").is_none(), "{ty} must not show the 2D Adaptive Rest machining group");
    }
}

#[test]
fn rest_group_toggles_edits_draft_commits_via_apply_and_undoes() {
    let mut h = page(opened_adaptive(None));
    h.run();

    on_row(&h, "Rest machining", Role::CheckBox).click();
    h.run();

    assert_eq!(
        draft_rest(h.state()),
        Some(RestParams {
            source: RestSource::PreviousOperations,
            previous_tool_diameter: 0.0,
            previous_corner_radius: 0.0,
            previous_stock_to_leave: 0.0,
            allowance: 0.0,
        }),
        "switch arms rest machining in draft: the previous operations, allowance 0"
    );
    assert_eq!(live_rest(h.state()), None, "switching in panel never writes the world");
    assert!(
        !h.state().pending.iter().any(|c| matches!(c, CommandKind::EditOperationParams { .. })),
        "toggling only edits the draft until Apply"
    );
    assert_eq!(
        on_row(&h, "Rest machining", Role::CheckBox).accesskit_node().toggled(),
        Some(Toggled::True),
        "header checkbox reflects active state"
    );

    assert_eq!(h.query_all_by_label("Rest machining").count(), 1, "Rest machining renders once on Passes");
    assert!(
        h.query_by_label_contains("earlier operations of this setup").is_some(),
        "the stock-source line says where the rest stock comes from"
    );
    for field in REST_FIELDS {
        assert_eq!(h.query_all_by_label(field).count(), 1, "{field} is visible once while rest is on");
        let spin = on_row(&h, field, Role::SpinButton);
        assert!(spin.accesskit_node().labelled_by().next().is_some(), "{field} spin button carries labelled_by");
    }

    for tab in ["Geometry", "Heights", "Lead in / Lead out", "Feeds"] {
        h.state_mut().op_tab = sec_index(tab);
        h.run();
        assert!(h.query_by_label("Rest machining").is_none(), "Rest machining must not appear on {tab} even when active");
        for field in REST_FIELDS {
            assert!(h.query_by_label(field).is_none(), "{field} must not appear on {tab} when rest is active");
        }
    }
    h.state_mut().op_tab = sec_index("Passes");
    h.run();

    set_row_number(&mut h, "Rest allowance", "0.1");

    let want = RestParams {
        source: RestSource::PreviousOperations,
        previous_tool_diameter: 0.0,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.0,
        allowance: 0.1,
    };
    assert_eq!(draft_rest(h.state()), Some(want), "draft carries typed values");
    assert_eq!(live_rest(h.state()), None, "live op waits for Apply");

    click_apply(&mut h);
    assert_eq!(live_rest(h.state()), Some(want), "Apply commits via EditOperationParams");

    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live_rest(st), None, "undo restores off state");
    assert!(st.history.redo(&st.world));
    assert_eq!(live_rest(st), Some(want), "redo restores rest params");
    st.sync_ops_ui();
    h.run();

    on_row(&h, "Rest machining", Role::CheckBox).click();
    h.run();
    assert_eq!(draft_rest(h.state()), None, "turning switch off clears draft rest to None");
    for field in REST_FIELDS {
        assert!(h.query_by_label(field).is_none(), "{field} hides when switched back off");
    }
    assert_eq!(live_rest(h.state()), Some(want), "turning off still waits for Apply");

    click_apply(&mut h);
    assert_eq!(live_rest(h.state()), None, "Apply commits None");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live_rest(st), Some(want), "undo after disabling restores previous rest params");
}

#[test]
fn rest_group_shows_the_refusals_in_the_group_and_on_apply() {
    // The legal case commits: Spiral, no arc turns, no corner relief, no tilt.
    let mut h = page(opened_adaptive(None));
    h.run();
    on_row(&h, "Rest machining", Role::CheckBox).click();
    h.run();
    assert_eq!(h.state().op_ui.params.named_refusal(), None, "Spiral + rest is not refused");
    assert!(h.query_by_label_contains("Apply will be refused").is_none(), "no Apply hint for Spiral + rest");
    click_apply(&mut h);
    let committed = live_rest(h.state()).expect("Spiral + rest commits on Apply");
    assert!(h.state().error_for(ErrorScope::Operation).is_none(), "no refusal for Spiral + rest");

    // The Trochoidal method (#1446): the group names it, Apply refuses it.
    if let OpParams::Adaptive2D { method, .. } = &mut h.state_mut().op_ui.params {
        *method = AdaptiveMethod::Trochoidal;
    }
    h.run();
    assert!(h.query_by_label(REST_ADAPTIVE_TROCHOIDAL).is_some(), "the group shows the Trochoidal refusal");
    // #6300: Apply shows the refusal state word; the reason is an Issues row.
    assert!(
        h.query_by_label(crate::feedback::APPLY_REFUSED).is_some(),
        "the Apply shows the refusal state word"
    );
    let rows = collect(h.state());
    assert!(
        rows.iter().any(|r| r.cause.contains(&format!("Apply will be refused: {REST_ADAPTIVE_TROCHOIDAL}"))),
        "the Issues row names the Trochoidal refusal: {rows:?}"
    );
    click_apply(&mut h);
    assert_eq!(live_rest(h.state()), Some(committed), "the refused Apply keeps the committed rest");
    let msg = h.state().error_for(ErrorScope::Operation).expect("Trochoidal refusal");
    assert!(msg.contains(REST_ADAPTIVE_TROCHOIDAL), "{msg}");

    // Arc turns at corners.
    if let OpParams::Adaptive2D { method, blend_turns, .. } = &mut h.state_mut().op_ui.params {
        *method = AdaptiveMethod::Spiral;
        *blend_turns = true;
    }
    h.run();
    assert!(h.query_by_label(REST_ADAPTIVE_ARC_TURNS).is_some(), "the group shows the arc-turns refusal");
    let rows = collect(h.state());
    assert!(
        rows.iter().any(|r| r.cause.contains(&format!("Apply will be refused: {REST_ADAPTIVE_ARC_TURNS}"))),
        "the Issues row names the arc-turns refusal: {rows:?}"
    );
    click_apply(&mut h);
    assert_eq!(live_rest(h.state()), Some(committed), "the refused Apply keeps the committed rest");
    let msg = h.state().error_for(ErrorScope::Operation).expect("arc-turns refusal");
    assert!(msg.contains(REST_ADAPTIVE_ARC_TURNS), "{msg}");

    // Corner relief.
    if let OpParams::Adaptive2D { blend_turns, corner_relief, .. } = &mut h.state_mut().op_ui.params {
        *blend_turns = false;
        *corner_relief = CornerRelief { kind: CornerReliefKind::Dogbone, ..Default::default() };
    }
    h.run();
    assert!(h.query_by_label(REST_ADAPTIVE_CORNER_RELIEF).is_some(), "the group shows the corner-relief refusal");

    // The tilt.
    if let OpParams::Adaptive2D { corner_relief, tilt, .. } = &mut h.state_mut().op_ui.params {
        *corner_relief = Default::default();
        *tilt = Some(Tilt { basis_version: 1, a_deg: 20.0, b_deg: 0.0, origin: [0.0, 0.0, 10.0] });
    }
    h.run();
    assert!(h.query_by_label(REST_ADAPTIVE_TILTED).is_some(), "the group shows the tilt refusal");
    let rows = collect(h.state());
    assert!(
        rows.iter().any(|r| r.cause.contains(&format!("Apply will be refused: {REST_ADAPTIVE_TILTED}"))),
        "the Issues row names the tilt refusal: {rows:?}"
    );
    click_apply(&mut h);
    assert_eq!(live_rest(h.state()), Some(committed), "the refused Apply keeps the committed rest");
    let msg = h.state().error_for(ErrorScope::Operation).expect("tilt refusal");
    assert!(msg.contains(REST_ADAPTIVE_TILTED), "{msg}");
}

#[test]
fn rest_group_respects_document_unit_lens() {
    let mut state = opened_adaptive(None);
    state.history.execute(&state.world, SetUnits::new(&state.world, Unit::Inches).expect("units"));
    let mut h = page(state);
    h.run();

    on_row(&h, "Rest machining", Role::CheckBox).click();
    h.run();
    set_row_number(&mut h, "Rest allowance", "0.1");
    click_apply(&mut h);

    let committed = live_rest(h.state()).expect("committed inch rest");
    assert!((committed.allowance - 2.54).abs() < 1e-6, "0.1 in -> 2.54 mm, got {}", committed.allowance);
}