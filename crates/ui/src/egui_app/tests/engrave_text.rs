//! #7195: the Engrave page takes typed text. "New text…" in its Source
//! list opens the Stock page's text form under the Source row; "Engrave
//! this text" places the profile and makes it the Source in one undo
//! step, refuses as the Stock page does, and posts the same program as a
//! text made on the Stock page with the same values; "Update text" is one
//! undo step too, for every operation that engraves the profile.
//! Gate map (#7195): covers ui::state (state_text), ui::egui_app
//! (engrave_text, stock_text, op_page header).
//! Provenance: our own shell and app commands.

use camcraft_app::geometry::{Point3, transform_point};
use camcraft_app::operation::{HeightReference, OpType};
use camcraft_app::{posting, sketch};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::engrave_text::NEW_TEXT;
use super::*;

const PROFILE: &str = "Text L-7";
const TOOL: &str = "EM-0400-2FL";

pub(super) fn shell() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1100.0)).build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        dxf_profile::apply_box_stock(st);
        rack(st, &[TOOL]);
    }
    h.run_steps(2);
    h
}

/// Make an Engrave operation from the ribbon; its page opens.
pub(super) fn new_engrave(h: &mut Harness<'static, ShellUi>) -> String {
    let kind = OpType::Engrave;
    camcraft_app::ribbon::pinned_set(&h.state().state.world, &[kind.ordinal()]);
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, kind.info().label).click();
    h.run_steps(3);
    let name = h.state().state.op_ui.name.clone();
    assert!(!name.is_empty(), "{}", h.state().state.status);
    name
}

fn press(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

pub(super) fn choose_source(h: &mut Harness<'static, ShellUi>, from: &str, to: &str) {
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(from)).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, to).click();
    h.run_steps(3);
}

fn enter_text(h: &mut Harness<'static, ShellUi>, text: &str) {
    let field = |h: &Harness<'static, ShellUi>| h.get_by_role_and_label(Role::TextInput, "Text").value();
    h.get_by_role_and_label(Role::TextInput, "Text").click();
    h.run();
    // Select what is there, so the typed string replaces it.
    for _ in 0..field(h).unwrap_or_default().len() {
        h.key_press(egui::Key::Backspace);
        h.run();
    }
    h.get_by_role_and_label(Role::TextInput, "Text").type_text(text);
    h.run_steps(2);
}

/// The numbers of both forms, set on the open draft (the fields are the
/// Stock page's, pinned by `stock_text`).
fn set_numbers(h: &mut Harness<'static, ShellUi>) {
    let draft = h.state_mut().state.sketch_ui.text.as_mut().expect("text form open");
    draft.options.height = 6.0;
    draft.options.letter_spacing = 0.5;
    draft.options.x = -20.0;
    draft.options.y = -5.0;
    draft.options.angle_deg = 15.0;
    h.run_steps(2);
}

fn src_of(h: &Harness<'static, ShellUi>, op: &str) -> SrcRef {
    let world = &h.state().state.world;
    model::find_by_name(world, op).and_then(|e| model::operation_of(world, &e)).expect("operation").src
}

fn top(h: &Harness<'static, ShellUi>, label: &str) -> f64 {
    h.get_by_label(label).accesskit_node().bounding_box().expect("laid out").y0
}

#[test]
fn the_engrave_page_engraves_typed_text_in_one_undo_step() {
    let mut h = shell();
    let op = new_engrave(&mut h);
    assert!(h.query_by_role_and_label(Role::TextInput, "Text").is_none(), "the form opens on demand");
    choose_source(&mut h, "Stock", NEW_TEXT);
    assert_eq!(src_of(&h, &op), SrcRef::Stock, "opening the form changes no Source");
    // The form sits above the tabs (its rows: `layout_page_engrave_text`).
    let geometry = h.get_by_role_and_label(Role::Button, "Geometry").accesskit_node().bounding_box().expect("tab").y0;
    assert!(top(&h, "Engrave this text") < geometry, "the form sits above the tabs");
    assert!(h.get_by_label("Engrave this text").accesskit_node().is_disabled(), "no text yet");

    enter_text(&mut h, "L-7");
    // Pick on stock works from this page too.
    press(&mut h, "Pick on stock");
    let (x, y) = (-12.0, -10.0);
    let point = {
        let st = &mut h.state_mut().state;
        st.cam = crate::viewport::Camera::frame([0.0, 0.0, 20.0], 78.0).toward([0.0, 0.0, 1.0]);
        let face = sketch::face_frame(&st.world, None).expect("stock top frame");
        let pt = transform_point(Point3::new(x, y, 0.0), face.pos, face.rot);
        let ([x0, y0], [x1, y1]) = st.viewport_rect;
        let [width, height] = [x1 - x0, y1 - y0];
        let [u, v] = interact::project_uv(&st.cam.mvp(f64::from(width / height)), [pt.x, pt.y, pt.z]).expect("top point in view");
        egui::pos2(x0 + u * width, y0 + v * height)
    };
    h.run_steps(2);
    click_viewport(&mut h, point);
    {
        let st = &h.state().state;
        let draft = st.sketch_ui.text.as_ref().expect("the pick keeps the form");
        assert!(!draft.picking, "{}", st.status);
        assert!((draft.options.x - x).abs() < 1e-3 && (draft.options.y - y).abs() < 1e-3, "{:?}", draft.options);
        assert!(sketch::sketches(&st.world).is_empty(), "a pick only edits the draft");
    }
    let steps = h.state().state.history.done_len();
    press(&mut h, "Engrave this text");
    assert_eq!(h.state().state.history.done_len(), steps + 1, "{}", h.state().state.status);
    assert_eq!(src_of(&h, &op), SrcRef::Entity(PROFILE.into()));
    assert!(sketch::find(&h.state().state.world, PROFILE).is_some());
    assert!(h.query_by_label("Update text").is_some(), "the form now edits the Source's text");

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(sketch::find(&h.state().state.world, PROFILE).is_none(), "one undo removes the profile");
    assert_eq!(src_of(&h, &op), SrcRef::Stock, "and gives the Source back");
    assert!(h.query_by_label("Engrave this text").is_some(), "the form makes a new text again");
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run_steps(3);
    assert_eq!(src_of(&h, &op), SrcRef::Entity(PROFILE.into()));

    // Closed, the page names the typed Source and opens it for editing.
    press(&mut h, "Close text");
    assert!(h.query_by_role_and_label(Role::TextInput, "Text").is_none());
    press(&mut h, "Edit text");
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Text").value().as_deref(), Some("L-7"));
}

#[test]
fn the_engrave_page_refuses_by_name_and_keeps_the_text() {
    let mut h = shell();
    let op = new_engrave(&mut h);
    // An operation needs a stock to exist; take the stock away after.
    let stock = camcraft_app::schema::STOCK_NAME.to_owned();
    h.state_mut().state.pending.push_back(CommandKind::DeleteByName(stock));
    h.run_steps(3);
    choose_source(&mut h, "Stock", NEW_TEXT);
    assert!(h.query_by_label("Make a stock first to place text on its top face.").is_some(), "{}", h.state().state.status);
    assert!(h.get_by_label("Engrave this text").accesskit_node().is_disabled(), "no stock");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    enter_text(&mut h, "sn-0471");
    press(&mut h, "Engrave this text");
    let st = &h.state().state;
    assert!(st.status.contains("Text profile not placed"), "{}", st.status);
    assert!(st.status.contains("'s'"), "the glyph refusal names the character: {}", st.status);
    assert!(sketch::sketches(&st.world).is_empty());
    assert_eq!(src_of(&h, &op), SrcRef::Stock);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Text").value().as_deref(), Some("sn-0471"));
}

#[test]
fn update_text_is_one_undo_step_and_keeps_the_source() {
    let mut h = shell();
    let op = new_engrave(&mut h);
    choose_source(&mut h, "Stock", NEW_TEXT);
    enter_text(&mut h, "L-7");
    press(&mut h, "Engrave this text");
    let strokes = |h: &Harness<'static, ShellUi>| sketch::find(&h.state().state.world, PROFILE).expect("profile").1.data;
    let first = strokes(&h);
    assert!(h.get_by_label("Update text").accesskit_node().is_disabled(), "nothing changed yet");

    // A new string: the same profile name, new strokes, the Source kept.
    enter_text(&mut h, "L-8");
    let steps = h.state().state.history.done_len();
    press(&mut h, "Update text");
    assert_eq!(h.state().state.history.done_len(), steps + 1, "{}", h.state().state.status);
    assert_eq!(*strokes(&h), *stock_page_strokes("L-8"), "the strokes of the new string");
    assert_eq!(src_of(&h, &op), SrcRef::Entity(PROFILE.into()));

    // A refused string changes nothing and stays for correction.
    enter_text(&mut h, "l-9");
    press(&mut h, "Update text");
    assert!(h.state().state.status.contains("Text profile not updated"), "{}", h.state().state.status);
    assert_eq!(h.state().state.history.done_len(), steps + 1);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Text").value().as_deref(), Some("l-9"));

    // A placement edit alone is one MoveSketch: the strokes stay.
    enter_text(&mut h, "L-8");
    h.state_mut().state.sketch_ui.text.as_mut().expect("form").options.x = 7.0;
    h.run_steps(2);
    let kept = strokes(&h);
    press(&mut h, "Update text");
    assert_eq!(h.state().state.history.done_len(), steps + 2, "{}", h.state().state.status);
    assert!(std::sync::Arc::ptr_eq(&kept, &strokes(&h)), "a move keeps the strokes");

    // One undo each, and the form follows the profile back.
    for _ in 0..2 {
        h.state_mut().state.pending.push_back(CommandKind::Undo);
        h.run_steps(3);
    }
    assert!(std::sync::Arc::ptr_eq(&first, &strokes(&h)), "two undos give the first text back");
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Text").value().as_deref(), Some("L-7"));
    assert_eq!(src_of(&h, &op), SrcRef::Entity(PROFILE.into()));
}

/// The strokes the Stock page's Insert text gives `text` at the form's defaults.
fn stock_page_strokes(text: &str) -> std::sync::Arc<camcraft_app::sketch_data::SketchData> {
    let mut h = shell();
    let options = camcraft_app::commands::TextOptions {
        text: text.into(),
        height: 5.0,
        letter_spacing: 0.0,
        x: 0.0,
        y: 0.0,
        angle_deg: 0.0,
        name: None,
    };
    h.state_mut().state.pending.push_back(CommandKind::InsertTextProfile { setup: None, options });
    h.run_steps(2);
    let name = format!("Text {text}");
    sketch::find(&h.state().state.world, &name).unwrap_or_else(|| panic!("{}", h.state().state.status)).1.data
}

/// Generate the operation with fixed heights and post its setup.
fn post_engraving(h: &mut Harness<'static, ShellUi>, op: &str) -> String {
    h.state_mut().state.op_ui.params = OpParams::Engrave {
        clearance_z: Height::fixed(30.0),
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
    press(h, "Generate");
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, op).expect("engrave operation");
    assert!(model::toolpath_of(&st.world, &entity).is_some(), "{}", st.status);
    posting::post_setup_unwritten(&st.world).expect("post the typed text engraving").program
}

#[test]
fn text_from_the_engrave_page_posts_the_same_program_as_from_the_stock_page() {
    // The Stock page's way: Add text…, Insert text, then the Source.
    let mut a = shell();
    a.state_mut().state.ui_target = UiTarget::Stock;
    a.run_steps(2);
    press(&mut a, "Add text…");
    enter_text(&mut a, "L-7");
    set_numbers(&mut a);
    press(&mut a, "Insert text");
    let op_a = new_engrave(&mut a);
    choose_source(&mut a, "Stock", PROFILE);
    let program_a = post_engraving(&mut a, &op_a);

    // The Engrave page's way.
    let mut b = shell();
    let op_b = new_engrave(&mut b);
    choose_source(&mut b, "Stock", NEW_TEXT);
    enter_text(&mut b, "L-7");
    set_numbers(&mut b);
    press(&mut b, "Engrave this text");
    assert_eq!(src_of(&b, &op_b), SrcRef::Entity(PROFILE.into()), "{}", b.state().state.status);
    let program_b = post_engraving(&mut b, &op_b);

    assert_eq!(op_a, op_b);
    assert!(program_a.lines().any(|l| l.split_whitespace().any(|w| matches!(w, "G01" | "G1"))), "{program_a}");
    assert_eq!(program_a, program_b, "the same text posts the same bytes from either page");
}

#[test]
fn updating_a_shared_text_keeps_every_operation_on_it_and_undoes_exactly() {
    let mut h = shell();
    let a = new_engrave(&mut h);
    choose_source(&mut h, "Stock", NEW_TEXT);
    enter_text(&mut h, "L-7");
    press(&mut h, "Engrave this text");
    let strokes = |h: &Harness<'static, ShellUi>| sketch::find(&h.state().state.world, PROFILE).expect("profile").1.data;
    let first = strokes(&h);
    // A second operation takes the same profile as its Source.
    let b = new_engrave(&mut h);
    assert_ne!(a, b);
    choose_source(&mut h, "Stock", PROFILE);
    assert_eq!(src_of(&h, &b), SrcRef::Entity(PROFILE.into()));
    // Update from the first operation's page.
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation(a.clone()));
    h.run_steps(3);
    press(&mut h, "Edit text");
    enter_text(&mut h, "L-8");
    let steps = h.state().state.history.done_len();
    press(&mut h, "Update text");
    assert_eq!(h.state().state.history.done_len(), steps + 1, "{}", h.state().state.status);
    assert_eq!(src_of(&h, &a), SrcRef::Entity(PROFILE.into()));
    assert_eq!(src_of(&h, &b), SrcRef::Entity(PROFILE.into()), "the other operation keeps its Source");
    assert_eq!(*strokes(&h), *stock_page_strokes("L-8"));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(std::sync::Arc::ptr_eq(&first, &strokes(&h)), "one undo gives the first text back");
    assert_eq!(src_of(&h, &a), SrcRef::Entity(PROFILE.into()));
    assert_eq!(src_of(&h, &b), SrcRef::Entity(PROFILE.into()));
}
