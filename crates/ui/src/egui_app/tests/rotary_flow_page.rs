//! #2827, the property panel: the Rotary Flow band's Passes tab draws
//! the stated rotation axis group (#2772's editor), the stepover row,
//! the pose trio worded off the radial (`rotary_axis_editor`) and the
//! cusp height row - and the guide hint says the picked edge chains span
//! the band. Asserted structurally per crates/ui/AGENTS.md: labels,
//! roles, enabled state, painted text. No pixels; the release PNGs stay
//! unchanged.
//! Provenance: our own page law; no vendor material.

use super::*;
use crate::operations::quick_params;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::OpParams;
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::dialog_tests::page;

/// The dialog's `opened` shape with the ball the flow band cuts with
/// (BN-0600): stock, part, tool, one Rotary Flow "Op".
pub(super) fn opened_flow() -> State {
    opened_with_ball(camcraft_app::operation::OpType::RotaryFlow)
}

/// [`opened_flow`]'s shape for any kind: stock, part, BN-0600, one
/// `kind` "Op", its Passes tab open.
pub(super) fn opened_with_ball(kind: camcraft_app::operation::OpType) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    let ball = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "BN-0600")
        .map(|(_, t)| t)
        .expect("the catalog's ball-nose entry");
    state
        .history
        .execute(&state.world, AddTool::new(&state.world, "BN-0600", ball).expect("tool"));
    state.history.execute(
        &state.world,
        ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))),
    );
    state.history.execute(
        &state.world,
        CreateOperation::new(
            &state.world,
            "Op",
            "BN-0600",
            camcraft_app::operation::SrcRef::Stock,
            quick_params(kind as usize),
        )
        .expect("operation"),
    );
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = super::super::op_tabs::SEC_PASSES;
    state
}

/// Every painted text of the last frame, as `structural::painted` walks
/// it, on the properties-page harness.
pub(super) fn painted_texts(h: &Harness<'static, State>) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        walk(&s.shape, &mut out);
    }
    out
}

#[test]
fn the_flow_passes_tab_draws_the_axis_group_the_band_rows_and_the_guide_hint() {
    let mut h = page(opened_flow());
    h.run();
    // The stated rotation axis group, armed and off like the twins'.
    assert!(h.query_by_label("Stated rotation axis").is_some(), "the axis group is drawn");
    // The band rows are named and editable.
    for label in ["Stepover", "Link style", super::super::off_tip::ROW, "Cusp height"] {
        let row = h.get_by_role_and_label(egui::accesskit::Role::Label, label);
        assert!(!row.accesskit_node().is_disabled(), "{label} is enabled");
    }
    h.get_by_label("Stepover");
    let spin = h.query_all_by(|n| n.role() == Role::SpinButton).count();
    // Stepover is Auto by default (no spin), and the tip choice is Off
    // (#8249: no pose rows), so 2: the stock to leave and the cusp height.
    assert!(spin >= 2, "the number rows draw spin buttons: {spin}");
    // The guide hint rides the preceding row's hover, like every hint.
    h.ctx
        .style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(h.get_by_role_and_label(egui::accesskit::Role::Label, "Cusp height").rect().center());
    h.run_steps(2);
    let texts = painted_texts(&h);
    assert!(
        texts.iter().any(|t| t.contains("picked edge chains") && t.contains("Geometry tab")),
        "the guide hint is painted; painted: {texts:?}"
    );
}

#[test]
fn the_flow_axis_readback_fits_the_model_behind_the_draft_chains() {
    use camcraft_app::geometry::{cylinder, feature};
    use camcraft_app::operation::{FeatureSel, GeoSel};

    let mut state = opened_flow();
    state.history.execute(&state.world, ImportModel::from_mesh("bar", cylinder(12.0, 32.0, 64)));
    let bar = model::find_by_name(&state.world, "bar").expect("the turned model");
    let features = model::features_of(&state.world, &bar).expect("model features");
    state.op_ui.src_kind = 2;
    state.op_ui.geo = feature::chains(&features)
        .into_iter()
        .map(|chain| GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(chain.id) })
        .collect();
    assert!(!state.op_ui.geo.is_empty());
    let mut h = page(state);
    h.run();
    h.get_by_role_and_label(Role::Label, "Fitted from model");
    h.get_by_role_and_label(Role::Label, "Axis point (setup frame)");
    h.get_by_role_and_label(Role::Label, "Axis direction");
    h.state_mut().op_ui.geo.clear();
    h.run();
    h.get_by_role_and_label(Role::Label, "Unavailable");
    assert!(h.query_by_label("Axis direction").is_none());
}

/// #5270: the Align WCS (3-2-1) button is a datum affordance. The flow
/// band's picks are guide chains - no flat face, no straight edge - so
/// a Selection source renders no button at all on the Geometry tab,
/// instead of one that can never leave the dark. The chips stay: the
/// pick list, the × remove button and the hover light are for every
/// Selection source (review of PR #5274). The picks here are closed
/// chains, whose chip labels hold no `→` glyph (the stitched-ring note
/// marks only chains a stitch walk closed); the default egui faces have
/// no U+2192, so an open-chain chip would stop the harness with a
/// missing-glyph panic before the assertions.
#[test]
fn the_flow_geometry_tab_shows_no_align_wcs_button_for_its_chain_picks() {
    use camcraft_app::geometry::{cylinder, feature};
    use camcraft_app::operation::{FeatureSel, GeoSel};

    let mut state = opened_flow();
    state.history.execute(&state.world, ImportModel::from_mesh("bar", cylinder(12.0, 32.0, 64)));
    let bar = model::find_by_name(&state.world, "bar").expect("the turned model");
    let features = model::features_of(&state.world, &bar).expect("model features");
    state.op_ui.src_kind = 2;
    state.op_ui.geo = feature::chains(&features)
        .into_iter()
        .filter(|chain| chain.closed)
        .map(|chain| GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(chain.id) })
        .collect();
    assert!(
        !state.op_ui.geo.is_empty(),
        "the cylinder's rims give closed chains to pick"
    );
    let picks = state.op_ui.geo.len();
    state.op_tab = super::super::op_tabs::SEC_GEO;
    let mut h = page(state);
    h.run();
    // The chips are drawn: one × remove button per pick.
    let x_buttons =
        h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("×")).count();
    assert_eq!(x_buttons, picks, "one × remove button per pick chip");
    assert!(
        h.query_by_label("Align WCS (3-2-1)").is_none(),
        "a Rotary Flow's chain picks are no 3-2-1 datums - the button must not render"
    );
}

/// #6076: the flow's guide chips read as the grouped sides. The
/// cylinder's two rims sit apart, so the grouping gives them Side A
/// and Side B - the two guide slots, named in the grouping order -
/// asserted on the painted chip labels (behaviour, not layout).
#[test]
fn the_flow_guide_chips_read_as_the_grouped_sides() {
    use camcraft_app::geometry::{cylinder, feature};
    use camcraft_app::operation::{FeatureSel, GeoSel};

    let mut state = opened_flow();
    state.history.execute(&state.world, ImportModel::from_mesh("bar", cylinder(12.0, 32.0, 64)));
    let bar = model::find_by_name(&state.world, "bar").expect("the turned model");
    let features = model::features_of(&state.world, &bar).expect("model features");
    state.op_ui.src_kind = 2;
    state.op_ui.geo = feature::chains(&features)
        .into_iter()
        .filter(|chain| chain.closed)
        .map(|chain| GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(chain.id) })
        .collect();
    assert_eq!(state.op_ui.geo.len(), 2, "the cylinder's two rims are the two guide slots");
    state.op_tab = super::super::op_tabs::SEC_GEO;
    let mut h = page(state);
    h.run();
    let texts = painted_texts(&h);
    assert!(
        texts.iter().any(|t| t.starts_with("Side A ·")),
        "Side A's chip is painted: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.starts_with("Side B ·")),
        "Side B's chip is painted: {texts:?}"
    );
}

/// The draft's optional retract radius, the flow's own field.
fn draft_retract(h: &Harness<'static, State>) -> Option<camcraft_app::operation::Height> {
    match &h.state().op_ui.params {
        OpParams::RotaryFlow { retract_z, .. } => *retract_z,
        _ => panic!("the draft is not a Rotary Flow"),
    }
}

/// The document's retract radius behind the draft.
fn live_retract(state: &State) -> Option<camcraft_app::operation::Height> {
    let e = model::find_by_name(&state.world, "Op").expect("the operation exists");
    match &model::operation_of(&state.world, &e).expect("operation parameters").params {
        OpParams::RotaryFlow { retract_z, .. } => *retract_z,
        _ => panic!("the operation is not a Rotary Flow"),
    }
}

/// The draft's stated axis, the flow's own field.
fn draft_axis(h: &Harness<'static, State>) -> Option<[f64; 3]> {
    match &h.state().op_ui.params {
        OpParams::RotaryFlow { stated_axis, .. } => *stated_axis,
        _ => panic!("the draft is not a Rotary Flow"),
    }
}

fn live_axis(state: &State) -> Option<[f64; 3]> {
    let e = model::find_by_name(&state.world, "Op").expect("the operation exists");
    match &model::operation_of(&state.world, &e).expect("operation parameters").params {
        OpParams::RotaryFlow { stated_axis, .. } => *stated_axis,
        _ => panic!("the operation is not a Rotary Flow"),
    }
}

/// The group's unnamed header checkbox: the one on the title's row.
fn group_checkbox<'a>(h: &'a Harness<'static, State>, title: &str) -> egui_kittest::Node<'a> {
    let row = h.get_by_role_and_label(egui::accesskit::Role::Label, title).rect();
    h.query_all_by(move |n| n.role() == Role::CheckBox)
        .find(|n| {
            let c = n.rect().center().y;
            c >= row.top() - 2.0 && c <= row.bottom() + 2.0
        })
        .expect("the group's checkbox on the title's row")
}

#[test]
fn the_retract_hop_seeds_a_radius_below_the_clearance_radius() {
    let mut h = page(opened_flow());
    h.state_mut().op_tab = super::super::op_tabs::SEC_HEIGHTS;
    h.run();
    // Off: no radial row, the draft unstated.
    assert!(h.query_by_label("Retract radius").is_none(), "no radial row while off");
    assert_eq!(draft_retract(&h), None);
    // On: the row is named for the radius, the hint describes the
    // cylinder, and the seed sits at or below the clearance radius -
    // never above it (#4005 review item 3).
    h.get_by_label("Hop below clearance").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Hop below clearance").click();
    h.run_steps(2);
    // #5962: the row's title is the kit section's disclosure, painted in
    // capitals. The radius value is the first number field under it.
    let title = h.get_by_role_and_label(egui::accesskit::Role::DisclosureTriangle, "Retract radius").rect();
    let field = h
        .query_all_by_role(egui::accesskit::Role::SpinButton)
        .filter(|n| n.rect().top() >= title.bottom())
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("a number field under the Retract radius title");
    assert!(!field.accesskit_node().is_disabled(), "the radius is editable");
    // The toggle and the displayed text: the row reads as a radius on
    // the shared reference, its readout one step of radius below the
    // clearance's (= R 45.000) readout above.
    let (draft_c, draft_r) = match &h.state().op_ui.params {
        OpParams::RotaryFlow { clearance_z, retract_z, .. } => (*clearance_z, *retract_z),
        _ => panic!("the draft is not a Rotary Flow"),
    };
    let r = draft_r.expect("the toggle seeded the radius");
    assert_eq!(r.reference, draft_c.reference, "the seed shares the clearance's reference");
    assert!(r.offset <= draft_c.offset, "the seed is at or below clearance: {r:?} vs {draft_c:?}");
    let texts = painted_texts(&h);
    assert!(
        texts.iter().any(|t| t.contains("RETRACT RADIUS")),
        "the radial row is named for the radius; painted: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("(= R 44.000)")),
        "the seeded readout sits below the clearance's readout; painted: {texts:?}"
    );
    // Apply commits the hop; one undo restores the open band.
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    assert!(live_retract(h.state()).is_some(), "Apply commits the retract radius");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world), "Apply must add an undoable command");
    assert_eq!(live_retract(h.state()), None, "one undo restores the open band");
}

/// #5090 review F2: the Link style row is named on the Passes tab and
/// its combo writes back into the draft - deleting the row, or a
/// write-back that never lands, goes red here.
#[test]
fn the_link_style_row_draws_and_writes_spiral_back_into_the_draft() {
    let mut h = page(opened_flow());
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Link style");
    // The combo reads Lift, and choosing Spiral writes the style into
    // the draft (the Lift -> Spiral write-back the kernel's link law
    // reads).
    let combo = h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some("Lift"));
    combo.click();
    h.run_steps(2);
    h.get_by_label("Spiral").click();
    h.run_steps(2);
    match &h.state().op_ui.params {
        OpParams::RotaryFlow { link_style, .. } => assert_eq!(
            *link_style,
            camcraft_app::multiaxis::RotaryLinkStyle::Spiral,
            "choosing Spiral must write the style back into the draft"
        ),
        _ => panic!("the draft is not a Rotary Flow"),
    }
    // #5584: the lap+link ramp kept selectable writes back too.
    let combo =
        h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some("Spiral"));
    combo.click();
    h.run_steps(2);
    h.get_by_label("Spiral lap").click();
    h.run_steps(2);
    match &h.state().op_ui.params {
        OpParams::RotaryFlow { link_style, .. } => assert_eq!(
            *link_style,
            camcraft_app::multiaxis::RotaryLinkStyle::SpiralLap,
            "choosing Spiral lap must write the style back into the draft"
        ),
        _ => panic!("the draft is not a Rotary Flow"),
    }
}

/// #6037, #8249: the seed's shift is 0, so the choice reads Off and no
/// Lateral shift row draws; a stated shift reads Shift and draws it -
/// deleting the row goes red here.
#[test]
fn the_lateral_shift_row_draws_on_the_passes_tab_with_the_seed_zero() {
    let mut h = page(super::off_tip_page::flow_with(0.0, 0.0, 1.0));
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Lateral shift");
    let mut h = page(opened_flow());
    h.run();
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Lateral shift").is_none(), "Off: no row");
    match &h.state().op_ui.params {
        OpParams::RotaryFlow { lateral_shift, .. } => assert_eq!(*lateral_shift, 0.0, "the seed is unshifted"),
        _ => panic!("the draft is not a Rotary Flow"),
    }
}

#[test]
fn the_stated_axis_arms_edits_applies_and_undoes_on_the_flow() {
    let mut h = page(opened_flow());
    h.run();
    assert!(h.query_by_label("Stated rotation axis").is_some(), "the group is drawn");
    let toggle = group_checkbox(&h, "Stated rotation axis");
    assert_eq!(toggle.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False), "off by default");
    assert!(!toggle.accesskit_node().is_disabled(), "the axis can be stated");
    // Arm: the seed direction appears in the draft, not the document.
    toggle.click();
    h.run_steps(2);
    assert_eq!(draft_axis(&h), Some([1.0, 0.0, 0.0]), "arming seeds X");
    assert_eq!(live_axis(h.state()), None, "a staged arm must not write the document");
    // Apply commits one command; one undo restores the unstated op.
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    assert_eq!(live_axis(h.state()), Some([1.0, 0.0, 0.0]), "Apply commits the stated axis");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world), "Apply must add an undoable command");
    assert_eq!(live_axis(h.state()), None, "one undo restores the unstated op");
}
