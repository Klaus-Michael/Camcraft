//! #4390, its "Done means": the holder form's Edit outline… lands the
//! edited points as one undo step in which the tools that use the holder
//! derive again, and undo gives both back (the window follows: the edited
//! holder opens in the component editor, the undone one in the form
//! again); an outline inside the bore the holder clamps is refused by the
//! value and changes nothing; Import model (STEP)… lands the model's
//! outline in one undo step; the two buttons wait for a clean draft.
//! #5960: the points are kit grid rows - a value typed into a cell lands
//! in the draft (no command), bad text is refused by the cell's name,
//! Apply outline takes a value still being typed (or refuses it by name),
//! a row goes by its bin (never the two points on the axis), and the
//! editor's actions stay reachable at 1280 x 720.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use std::path::PathBuf;

use camcraft_app::spun::SpunPoint;
use camcraft_app::tool_assembly as ta;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::super::tool_library_components::{A, B, done, lib_dir, shell, shows, undo};
use super::super::tool_library_editor::{H, click_window_button, library_window};
use super::{ID, body, draft, holder_shop, open_holders, set_filter};
use crate::egui_app::tool_library_dialog::{component_edit, holder_form};
use crate::state::ErrorScope;
use holder_form::outline;

/// The open holder form of `Shrink 20` (it clamps Ø20).
fn form(test: &str) -> H {
    let dir = lib_dir(test);
    let mut h = shell(&dir);
    holder_shop(&mut h);
    open_holders(&mut h);
    set_filter(&mut h, "shrink 20");
    click_window_button(&mut h, "Shrink 20");
    assert!(shows(&h, holder_form::GAUGE), "the holder opens in the form");
    h
}

/// The holder's outline points.
fn points(h: &H) -> Vec<SpunPoint> {
    let row = ta::component(&h.state().state.world, ID).unwrap_or_else(|| panic!("the holder"));
    row.geometry.body().map(|b| b.profile().points().to_vec()).unwrap_or_default()
}

fn button_enabled(h: &H, label: &str) -> bool {
    !library_window(h).get_by_role_and_label(Role::Button, label).accesskit_node().is_disabled()
}

fn edit(h: &mut H, f: impl FnOnce(&mut Vec<SpunPoint>)) {
    let ctx = h.ctx.clone();
    outline::edit_draft(&ctx, ID, f);
    h.run_steps(2);
}

#[test]
fn an_outline_edit_lands_in_one_step_with_its_tools_and_undoes() {
    let mut h = form("4390-edit");
    assert!(button_enabled(&h, holder_form::EDIT_OUTLINE) && button_enabled(&h, holder_form::IMPORT_STEP), "both buttons are live");
    let (p0, a0, b0, n0) = (points(&h), body(&h, A), body(&h, B), done(&h));
    click_window_button(&mut h, holder_form::EDIT_OUTLINE);
    for l in [outline::radius(1).as_str(), outline::height(2).as_str(), outline::APPLY, outline::CANCEL, outline::ADD] {
        assert!(shows(&h, l), "the editor has {l}");
    }
    assert_eq!(done(&h), n0, "opening the editor is no command");
    edit(&mut h, |p| p[1].r += 3.0);
    let mut want = p0.clone();
    want[1].r += 3.0;
    click_window_button(&mut h, outline::APPLY);
    let err = h.state().state.error_for(ErrorScope::Tool).map(str::to_owned);
    assert_eq!(done(&h), n0 + 1, "one undo step (error {err:?})");
    assert_eq!(points(&h), want, "the edited outline lands");
    assert!(body(&h, A) != a0 && body(&h, B) != b0, "both tools derive again in the same step");
    h.run_steps(2);
    assert!(shows(&h, component_edit::APPLY), "the edited holder opens in the component editor");
    assert!(shows(&h, holder_form::EDIT_OUTLINE), "and it can edit the outline again");
    undo(&mut h);
    h.run_steps(2);
    assert_eq!(points(&h), p0, "undo gives the outline back");
    assert!(body(&h, A) == a0 && body(&h, B) == b0, "undo gives both tools back");
    assert!(shows(&h, holder_form::GAUGE), "the holder opens in the form again");
}

#[test]
fn an_outline_inside_the_bore_is_refused_by_name_and_changes_nothing() {
    let mut h = form("4390-refuse");
    let (p0, a0, n0) = (points(&h), body(&h, A), done(&h));
    click_window_button(&mut h, holder_form::EDIT_OUTLINE);
    edit(&mut h, |p| p[1].r = 5.0);
    let live = "inside the Ø20 mm bore it clamps";
    assert!(super::super::structural::painted(&h).into_iter().any(|(t, _)| t.contains(live)), "the editor says why");
    click_window_button(&mut h, outline::APPLY);
    let msg = h.state().state.error_for(ErrorScope::Tool).map(str::to_owned).unwrap_or_default();
    assert!(msg.contains("outline not changed") && msg.contains("5.000 mm") && msg.contains(live), "{msg}");
    assert_eq!(done(&h), n0, "a refused outline is no undo step");
    assert_eq!(points(&h), p0, "the holder stays");
    assert_eq!(body(&h, A), a0, "the tool stays");
    assert!(shows(&h, outline::APPLY), "the editor stays open");
    let checks = outline::checks();
    h.run_steps(3);
    assert_eq!(outline::checks(), checks, "a still frame checks nothing");
    click_window_button(&mut h, outline::CANCEL);
    assert!(shows(&h, holder_form::GAUGE) && !shows(&h, outline::APPLY), "Cancel goes back to the fields");
}

/// Our STEP box (20 x 20 mm, 40 mm tall, its envelope r 14.14 mm) with its
/// MCS on the top face and its port `CSW` at the bottom face.
fn step_file(tag: &str) -> PathBuf {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/tool_csys_box_iso13399.step");
    let s = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("fixture: {e}")).replace("\r\n", "\n");
    let s = s
        .replacen("#211 = CARTESIAN_POINT('', (0.0, 0.0, -40.0));", "#211 = CARTESIAN_POINT('', (0.0, 0.0, 0.0));", 1)
        .replacen("AXIS2_PLACEMENT_3D('CSW1_2',", "AXIS2_PLACEMENT_3D('CSW',", 1)
        .replacen("#231 = CARTESIAN_POINT('', (10.0, 0.0, -20.0));", "#231 = CARTESIAN_POINT('', (0.0, 0.0, -40.0));", 1);
    let p = std::env::temp_dir().join(format!("camcraft-4390-{}-{tag}.step", std::process::id()));
    std::fs::write(&p, s).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
    p
}

#[test]
fn a_step_model_lands_on_the_holder_in_one_step_and_undoes() {
    let mut h = form("4390-step");
    let (p0, a0, b0, n0) = (points(&h), body(&h, A), body(&h, B), done(&h));
    let path = step_file("box");
    let row = ta::component(&h.state().state.world, ID).unwrap_or_else(|| panic!("the holder"));
    h.state_mut().state.holder_step_from(&row, &path);
    h.run_steps(3);
    let err = h.state().state.error_for(ErrorScope::Tool).map(str::to_owned);
    assert_eq!(done(&h), n0 + 1, "one undo step (error {err:?})");
    let row = ta::component(&h.state().state.world, ID).unwrap_or_else(|| panic!("the holder"));
    assert!(row.mesh.as_ref().is_some_and(|m| m.source.ends_with("box.step")), "{:?}", row.mesh);
    assert_ne!(points(&h), p0, "the model's outline lands");
    assert!(body(&h, A) != a0 && body(&h, B) != b0, "both tools derive again in the same step");
    undo(&mut h);
    assert_eq!(points(&h), p0, "undo gives the outline back");
    assert!(body(&h, A) == a0 && body(&h, B) == b0, "undo gives both tools back");
    // A file that is no STEP file is refused by name, and nothing changes.
    let stl = path.with_extension("stl");
    let row = ta::component(&h.state().state.world, ID).unwrap_or_else(|| panic!("the holder"));
    h.state_mut().state.holder_step_from(&row, &stl);
    h.run_steps(2);
    let msg = h.state().state.error_for(ErrorScope::Tool).map(str::to_owned).unwrap_or_default();
    assert!(msg.contains("is not a STEP file"), "{msg}");
    assert_eq!(done(&h), n0);
}

#[test]
fn the_outline_buttons_wait_for_a_clean_draft() {
    let mut h = form("4390-dirty");
    let history = done(&h);
    library_window(&h).get_by_role_and_label(Role::Button, holder_form::EDIT_OUTLINE).scroll_to_me();
    h.run_steps(4);
    draft(&mut h, |d| d.name = "Shrink 20 long".into());
    assert!(!button_enabled(&h, holder_form::EDIT_OUTLINE) && !button_enabled(&h, holder_form::IMPORT_STEP), "a field draft and an outline edit never mix");

    h.ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let edit = library_window(&h).get_by_role_and_label(Role::Button, holder_form::EDIT_OUTLINE);
    h.hover_at(edit.rect().center());
    h.run_steps(4);
    assert!(super::super::structural::painted(&h).iter().any(|(words, _)| words == holder_form::OUTLINE_DIRTY));

    draft(&mut h, |d| d.name = "Shrink 20".into());
    assert!(button_enabled(&h, holder_form::EDIT_OUTLINE), "restoring the field makes Edit outline available again");
    library_window(&h).get_by_role_and_label(Role::Button, holder_form::EDIT_OUTLINE).focus();
    h.run_steps(2);
    h.key_press(egui::Key::Space);
    h.run_steps(3);
    assert!(outline::draft_points(&h.ctx, ID).is_some(), "Space opens the outline editor");
    assert_eq!(done(&h), history, "opening an editor is no command");
}

/// The open editor's draft points.
fn draft_points(h: &H) -> Vec<SpunPoint> {
    outline::draft_points(&h.ctx, ID).unwrap_or_else(|| panic!("the outline editor is open"))
}

/// Open point `k`'s cell in column `col` (1 height, 2 radius) as a
/// double-click does and type `text` into it (no Enter).
fn start_typing(h: &mut H, k: usize, col: usize, text: &str) {
    let ctx = h.ctx.clone();
    outline::grid::open_cell(&ctx, ID, k, col, String::new());
    h.run_steps(2);
    let name = if col == 1 { outline::height(k) } else { outline::radius(k) };
    library_window(h).get_by_role_and_label(Role::TextInput, &name).type_text(text);
    h.run_steps(1);
}

/// [`start_typing`], then Enter.
fn type_into(h: &mut H, k: usize, col: usize, text: &str) {
    start_typing(h, k, col, text);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
}

#[test]
fn a_value_typed_into_a_point_cell_lands_in_the_draft_and_bad_text_is_refused_by_name() {
    let mut h = form("5960-type");
    click_window_button(&mut h, holder_form::EDIT_OUTLINE);
    let n0 = done(&h);
    let mut want = draft_points(&h);
    type_into(&mut h, 2, 2, "17.5");
    want[1].r = 17.5;
    assert_eq!(draft_points(&h), want, "the typed radius lands in the draft");
    assert_eq!(done(&h), n0, "a typed value is no command; Apply outline is");
    type_into(&mut h, 2, 1, "abc");
    let why = "Point 2 height: \"abc\" is not a length in mm";
    assert!(super::super::structural::painted(&h).into_iter().any(|(t, _)| t.contains(why)), "the refusal names the cell");
    assert_eq!(draft_points(&h), want, "a refused value changes nothing");
    type_into(&mut h, 2, 2, "1200");
    let off = "Point 2 radius must be from 0 to 1000 mm";
    assert!(super::super::structural::painted(&h).into_iter().any(|(t, _)| t.contains(off)), "a value off the range is refused by name");
    assert_eq!(draft_points(&h), want, "and changes nothing");
    assert_eq!(done(&h), n0);
}

#[test]
fn a_point_row_goes_by_its_bin_and_the_axis_points_have_none() {
    let mut h = form("5960-bin");
    click_window_button(&mut h, holder_form::EDIT_OUTLINE);
    click_window_button(&mut h, outline::ADD);
    h.run_steps(2);
    let before = draft_points(&h);
    let n = before.len();
    assert!(n > 3, "Add point gives four points or more ({n})");
    assert!(!shows(&h, &outline::grid::remove_label(1)) && !shows(&h, &outline::grid::remove_label(n)), "the points on the axis stay");
    click_window_button(&mut h, &outline::grid::remove_label(2));
    h.run_steps(2);
    let mut want = before;
    want.remove(1);
    assert_eq!(draft_points(&h), want, "the second point goes from the draft");
}

#[test]
fn apply_takes_a_value_still_being_typed_or_refuses_it_by_name() {
    let mut h = form("5960-pending");
    click_window_button(&mut h, holder_form::EDIT_OUTLINE);
    let (p0, n0) = (points(&h), done(&h));
    start_typing(&mut h, 2, 2, "abc");
    click_window_button(&mut h, outline::APPLY);
    let msg = h.state().state.error_for(ErrorScope::Tool).map(str::to_owned).unwrap_or_default();
    assert!(msg.contains("outline not changed") && msg.contains("Point 2 radius"), "{msg}");
    assert_eq!((done(&h), points(&h)), (n0, p0.clone()), "a refused value lands nothing");
    start_typing(&mut h, 2, 2, "21");
    click_window_button(&mut h, outline::APPLY);
    let err = h.state().state.error_for(ErrorScope::Tool).map(str::to_owned);
    let mut want = p0;
    want[1].r = 21.0;
    assert_eq!(done(&h), n0 + 1, "one undo step (error {err:?})");
    assert_eq!(points(&h), want, "the value being typed lands with Apply outline");
}

#[test]
fn add_point_or_a_bin_press_drops_a_stale_refusal() {
    let mut h = form("5960-stale");
    click_window_button(&mut h, holder_form::EDIT_OUTLINE);
    type_into(&mut h, 2, 2, "abc");
    assert!(outline::grid::refused(&h.ctx, ID).is_some(), "the refusal stands");
    click_window_button(&mut h, outline::ADD);
    assert_eq!(outline::grid::refused(&h.ctx, ID), None, "Add point drops it");
    type_into(&mut h, 2, 2, "abc");
    assert!(outline::grid::refused(&h.ctx, ID).is_some());
    click_window_button(&mut h, &outline::grid::remove_label(3));
    assert_eq!(outline::grid::refused(&h.ctx, ID), None, "a bin press drops it");
    click_window_button(&mut h, outline::APPLY);
    let msg = h.state().state.error_for(ErrorScope::Tool).map(str::to_owned).unwrap_or_default();
    assert!(!msg.contains("is not a length"), "Apply is not blocked by the old reason: {msg}");
}

#[test]
fn the_outline_editor_actions_are_reachable_at_the_minimum_window() {
    let mut h = form("5960-fit");
    click_window_button(&mut h, holder_form::EDIT_OUTLINE);
    super::super::fit_rule::reachable_at_min_window(&mut h, "holder outline editor", super::super::fit_rule::Room::Screen, &[outline::APPLY, outline::CANCEL, outline::ADD]);
}
