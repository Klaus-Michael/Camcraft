//! The Stock form places single-line text that the existing Engrave workflow uses.
//! Provenance: our own shell and app commands.

use camcraft_app::geometry::{Point3, transform_point};
use camcraft_app::operation::{HeightReference, OpType};
use camcraft_app::{posting, sketch};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

const PROFILE: &str = "Text L-7";

fn shell_on_stock() -> Harness<'static, ShellUi> {
    let mut shell = ShellUi::blank();
    shell.state.ui_target = UiTarget::Stock;
    Harness::builder()
        .with_size(Vec2::new(1280.0, 1100.0))
        .build_ui_state(frame, shell)
}

fn press(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

fn enter_text(h: &mut Harness<'static, ShellUi>, text: &str) {
    h.get_by_role_and_label(Role::TextInput, "Text").click();
    h.run();
    h.get_by_role_and_label(Role::TextInput, "Text")
        .type_text(text);
    h.run_steps(2);
}

#[test]
fn stock_text_disables_without_stock_and_keeps_refused_text_for_correction() {
    let mut h = shell_on_stock();
    assert!(h.get_by_label("Add text…").accesskit_node().is_disabled());
    dxf_profile::apply_box_stock(&mut h.state_mut().state);
    h.run_steps(2);
    press(&mut h, "Add text…");
    assert!(h.get_by_label("Insert text").accesskit_node().is_disabled());
    enter_text(&mut h, "sn-0471");
    press(&mut h, "Insert text");
    let st = &h.state().state;
    assert!(
        st.status.contains("Text profile not placed"),
        "{}",
        st.status
    );
    assert!(
        st.status.contains("'s'"),
        "the glyph refusal names the character: {}",
        st.status
    );
    assert!(sketch::sketches(&st.world).is_empty());
    assert_eq!(
        h.get_by_role_and_label(Role::TextInput, "Text")
            .value()
            .as_deref(),
        Some("sn-0471")
    );
    press(&mut h, "Cancel");
    assert!(h.query_by_role_and_label(Role::TextInput, "Text").is_none());
    assert!(sketch::sketches(&h.state().state.world).is_empty());
}

#[test]
fn replacing_the_document_drops_the_text_draft_before_the_next_frame() {
    use crate::file_pick::{PickFor, PickedFile};

    let mut st = ShellUi::blank().state;
    st.run(CommandKind::CreateSetup {
        name: Some("Setup1".into()),
        datum_from: None,
    });
    dxf_profile::apply_box_stock(&mut st);
    st.ui_target = UiTarget::Stock;
    st.history.mark_clean();
    let bytes = camcraft_app::project::save_text(&st.world)
        .expect("save the setup")
        .into_bytes();
    let open = CommandKind::OpenPicked(PickedFile {
        purpose: PickFor::Project,
        owner: Some(st.document_id()),
        name: "replacement.camproj".into(),
        bytes: Ok(bytes),
    });
    for action in [open, CommandKind::NewDocument] {
        assert_eq!(
            camcraft_app::setup::active(&st.world).as_deref(),
            Some("Setup1")
        );
        st.start_text_profile();
        let draft = st.sketch_ui.text.as_mut().expect("text form open");
        draft.options.text = "SN-0471".into();
        draft.picking = true;
        st.run(action);
        assert!(
            st.sketch_ui.text.is_none(),
            "replacement kept a text draft: {}",
            st.status
        );
        assert!(!st.text_pick_collecting());
    }
    assert_eq!(st.status, "new document");
}

#[test]
fn stock_text_is_picked_in_stock_coordinates_and_engraves_through_the_operation_page() {
    let mut h = shell_on_stock();
    let tool = "EM-0400-2FL";
    {
        let st = &mut h.state_mut().state;
        let shape = camcraft_app::stock::StockShape::Box {
            dx: 100.0,
            dy: 120.0,
            dz: 6.0,
        };
        st.pending.push_back(CommandKind::SetStock {
            shape,
            pos: [30.0, 40.0, 0.0],
            yaw_deg: 90.0,
        });
        st.pending.push_back(CommandKind::SetUnits(Unit::Inches));
        rack(st, &[tool]);
        st.cam = crate::viewport::Camera::frame([30.0, 40.0, 6.0], 78.0).toward([0.0, 0.0, 1.0]);
    }
    h.run_steps(2);
    press(&mut h, "Add text…");
    enter_text(&mut h, "L-7");
    super::untouched_fields::type_digits(&mut h, "Cap height", 0, "0.2");
    super::untouched_fields::type_digits(&mut h, "Letter spacing", 0, "0.02");
    super::untouched_fields::type_digits(&mut h, "Angle (deg)", 0, "30");
    press(&mut h, "Pick on stock");
    let (x, y) = (-12.0, -10.0);
    let point = {
        let st = &h.state().state;
        let face = sketch::face_frame(&st.world, None).expect("stock top frame");
        let pt = transform_point(Point3::new(x, y, 0.0), face.pos, face.rot);
        let ([x0, y0], [x1, y1]) = st.viewport_rect;
        let [width, height] = [x1 - x0, y1 - y0];
        let [u, v] =
            interact::project_uv(&st.cam.mvp(f64::from(width / height)), [pt.x, pt.y, pt.z])
                .expect("top point in view");
        egui::pos2(x0 + u * width, y0 + v * height)
    };
    click_viewport(&mut h, point);
    assert!(
        !h.state().state.text_pick_collecting(),
        "{}",
        h.state().state.status
    );
    assert!(
        sketch::sketches(&h.state().state.world).is_empty(),
        "a pick only edits the draft"
    );
    press(&mut h, "Insert text");
    {
        let st = &h.state().state;
        let (entity, profile) =
            sketch::find(&st.world, PROFILE).unwrap_or_else(|| panic!("{}", st.status));
        let (lo, hi) = profile.data.bounds().expect("glyph bounds");
        assert!(
            (hi.y - lo.y - 5.08).abs() < 1e-6,
            "0.2 inches gives a 5.08 mm cap height"
        );
        let placement = model::transform_of(&st.world, &entity)
            .and_then(sketch::face_placement)
            .expect("face placement");
        assert!(
            (placement.0 - x).abs() < 1e-3 && (placement.1 - y).abs() < 1e-3,
            "{placement:?}"
        );
        assert!((placement.2 - 30.0).abs() < 1e-6, "{placement:?}");
    }
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert!(
        sketch::find(&h.state().state.world, PROFILE).is_none(),
        "one undo removes the profile"
    );
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run();

    let kind = OpType::Engrave;
    camcraft_app::ribbon::pinned_set(&h.state().state.world, &[kind.ordinal()]);
    panes::select_tab(
        &mut h.state_mut().state,
        crate::ribbon_tabs::WorkTab::Ops(kind.info().section),
    );
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, kind.info().label)
        .click();
    h.run_steps(3);
    let name = h.state().state.op_ui.name.clone();
    assert!(!name.is_empty(), "{}", h.state().state.status);
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some("Stock"))
        .click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, PROFILE).click();
    h.run_steps(3);
    {
        let st = &mut h.state_mut().state;
        let op = model::find_by_name(&st.world, &name)
            .and_then(|e| model::operation_of(&st.world, &e))
            .expect("operation");
        assert_eq!(
            op.src,
            SrcRef::Entity(PROFILE.into()),
            "the source picker writes the text profile"
        );
        assert_eq!(op.tool, tool);
        st.op_ui.params = OpParams::Engrave {
            clearance_z: Height::fixed(18.0),
            retract_z: None,
            top_z: Height::of(HeightReference::TopOfSelection, 0.0),
            bottom_z: Height::of(HeightReference::TopOfSelection, -0.5),
            stepdown: 0.5,
            feed: 180.0,
            plunge_feed: 45.0,
            climb: true,
            tilt: None,
            picks: Default::default(),
        };
    }
    press(&mut h, "Generate");
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, &name).expect("engrave operation");
    let tp = model::toolpath_of(&st.world, &entity).unwrap_or_else(|| panic!("{}", st.status));
    assert!(
        tp.path
            .moves
            .iter()
            .any(|m| m.kind == camcraft_app::cl::MoveKind::Feed && (m.to.z - 5.5).abs() < 1e-6)
    );
    let report = posting::verification_report(&st.world);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert!(report.not_judged.is_none(), "{:?}", report.not_judged);
    let posted = posting::post_setup_unwritten(&st.world).expect("post the typed text engraving");
    assert!(posted.program.lines().any(|line| {
        line.split_whitespace()
            .any(|word| matches!(word, "G01" | "G1"))
    }));
}
