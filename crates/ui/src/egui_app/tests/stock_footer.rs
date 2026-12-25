//! #8276: the Stock page's fixed footer - Apply beside Close, apart from
//! the per-field controls - flags edits that are not applied yet, warns
//! before dropping unapplied edits on Close, and resets unapplied drafts
//! when the page closes so reopening always shows the document's stock.
//! Structural: painted text, AccessKit labels and coarse placement; no pixels.
//! Provenance: our own page law, mirroring `wcs_footer` (#870) and #8276;
//! no vendor material consulted.

use super::*;
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

fn stock_page_on_a_block() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 900.0))
        .build_ui_state(frame, ShellUi::seeded());
    crate::actions::target(&mut h.state_mut().state, UiTarget::Stock);
    h.run_steps(3);
    h
}

fn has_text(h: &Harness<'static, ShellUi>, want: &str) -> bool {
    super::structural::painted(h).iter().any(|(t, _)| t == want)
}

fn box_dx(st: &State) -> f64 {
    let active = camcraft_app::setup::active(&st.world);
    let name = camcraft_app::setup::stock_entity_name(&st.world, active.as_deref());
    let entity = model::find_by_name(&st.world, &name).expect("stock entity");
    match model::stock_def_of(&st.world, &entity) {
        Some(StockShape::Box { dx, .. }) => dx,
        other => panic!("expected box stock, got {other:?}"),
    }
}

fn type_length_x(h: &mut Harness<'static, ShellUi>, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, "Length (X)").click();
    h.run();
    h.get_by_role_and_label(Role::SpinButton, "Length (X)").type_text(text);
    h.run();
    h.key_press(Key::Enter);
    h.run_steps(2);
}

#[test]
fn apply_sits_in_the_footer_beside_close_and_nowhere_else() {
    let _g = snapshot_guard();
    let mut h = stock_page_on_a_block();
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let apply = pane.get_by_label("Apply").rect();
    let close = pane.get_by_label("Close").rect();
    assert!(apply.max.x <= close.min.x, "Apply comes first, then Close: {apply:?} / {close:?}");
    assert!((apply.center().y - close.center().y).abs() <= 2.0, "Apply and Close share the footer row: {apply:?} / {close:?}");
    let body_group = h.get_by_label("Fit to models").rect();
    assert!(apply.min.y > body_group.max.y, "the footer is below the upper body groups: {apply:?} / {body_group:?}");
    assert!(pane.query_all_by_label("Apply").count() == 1, "exactly one Apply in Properties");
    assert!(!has_text(&h, super::super::stock_page::footer::NOT_APPLIED), "nothing pending on a fresh page");
    super::fit_rule::reachable_at_min_window(&mut h, "Stock footer", super::fit_rule::Room::Leaf(Tab::Properties), &["Apply", "Close"]);
}

#[test]
fn a_typed_stock_size_is_flagged_until_apply_applies_it() {
    let _g = snapshot_guard();
    let mut h = stock_page_on_a_block();
    assert!((box_dx(&h.state().state) - 64.0).abs() < 1e-9, "seeded box stock is 64 mm");
    assert!(
        h.get_by_role_and_label(Role::Pane, "Properties")
            .get_by_label("Apply")
            .accesskit_node()
            .is_disabled(),
        "nothing pending: Apply is greyed when stock exists"
    );
    type_length_x(&mut h, "120");
    assert!(has_text(&h, super::super::stock_page::footer::NOT_APPLIED), "a typed, unapplied size is flagged");
    assert!(
        !h.get_by_role_and_label(Role::Pane, "Properties")
            .get_by_label("Apply")
            .accesskit_node()
            .is_disabled(),
        "edit pending: Apply is enabled"
    );
    h.get_by_role_and_label(Role::Pane, "Properties").get_by_label("Apply").click();
    h.run_steps(3);
    assert!(!has_text(&h, super::super::stock_page::footer::NOT_APPLIED), "applied: no flag");
    assert!((box_dx(&h.state().state) - 120.0).abs() < 1e-9, "Apply stored the typed X length");
    assert!(
        h.get_by_role_and_label(Role::Pane, "Properties")
            .get_by_label("Apply")
            .accesskit_node()
            .is_disabled(),
        "applied: Apply is greyed again"
    );
}

/// #8276 Done means 1: type a size, press Enter, click Close: the
/// document has the size, or the page keeps the edit in sight and says
/// that it is not applied.
#[test]
fn closing_with_an_unapplied_size_keeps_the_edit_and_flag_in_sight() {
    let _g = snapshot_guard();
    let mut h = stock_page_on_a_block();
    type_length_x(&mut h, "120");
    assert!((box_dx(&h.state().state) - 64.0).abs() < 1e-9, "unapplied edit did not mutate the document");
    h.get_by_role_and_label(Role::Pane, "Properties").get_by_label("Close").click();
    h.run_steps(3);
    let st = &h.state().state;
    let doc_updated = (box_dx(st) - 120.0).abs() < 1e-9;
    let kept_with_flag = st.pane_target() == UiTarget::Stock
        && (st.stock_ui.dx - 120.0).abs() < 1e-9
        && has_text(&h, super::super::stock_page::footer::NOT_APPLIED);
    assert!(
        doc_updated || kept_with_flag,
        "after Close, either the document has 120 ({}) or the page stays open with 120 ({}) and '{}'",
        box_dx(st),
        st.stock_ui.dx,
        super::super::stock_page::footer::NOT_APPLIED
    );
}

/// #8276 Done means 2: after Close and open, each field shows the value
/// of the document.
#[test]
fn after_close_and_open_each_field_shows_the_document_value() {
    let _g = snapshot_guard();
    let mut h = stock_page_on_a_block();
    type_length_x(&mut h, "120");
    assert!((h.state().state.stock_ui.dx - 120.0).abs() < 1e-9);
    // Close without applying (discard when asked, or direct close).
    h.get_by_role_and_label(Role::Pane, "Properties").get_by_label("Close").click();
    h.run_steps(2);
    if h.state().state.pane_target() == UiTarget::Stock
        && let Some(discard) = h.get_by_role_and_label(Role::Pane, "Properties").query_by_label("Discard")
    {
        discard.click();
        h.run_steps(2);
    }
    assert_eq!(h.state().state.pane_target(), UiTarget::None, "page closed");
    crate::actions::target(&mut h.state_mut().state, UiTarget::Stock);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(
        (st.stock_ui.dx - box_dx(st)).abs() < 1e-9,
        "reopened Stock page shows the document's dx ({}) instead of stale draft ({})",
        box_dx(st),
        st.stock_ui.dx
    );
    assert!(!has_text(&h, super::super::stock_page::footer::NOT_APPLIED), "no pending flag after reopening");
}

/// Review of PR #8328: leaving by another page is not a silent drop. The
/// edit and its flag are there when the Stock page comes back.
#[test]
fn leaving_by_another_page_keeps_the_edit_and_the_flag() {
    let _g = snapshot_guard();
    let mut h = stock_page_on_a_block();
    type_length_x(&mut h, "120");
    crate::actions::target(&mut h.state_mut().state, UiTarget::Wcs);
    h.run_steps(3);
    assert_eq!(h.state().state.pane_target(), UiTarget::Wcs);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Stock);
    h.run_steps(3);
    let st = &h.state().state;
    assert!((st.stock_ui.dx - 120.0).abs() < 1e-9, "the typed 120 is still there: {}", st.stock_ui.dx);
    assert!((box_dx(st) - 64.0).abs() < 1e-9, "the document keeps 64: {}", box_dx(st));
    assert!(has_text(&h, super::super::stock_page::footer::NOT_APPLIED), "the kept edit is flagged");
}

/// Review of PR #8328: with no stock in the setup, an edit of something
/// else keeps the typed size and the fit margin; Close and Discard drop
/// the size only.
#[test]
fn without_a_stock_typing_survives_other_edits_and_discard_keeps_the_margin() {
    let _g = snapshot_guard();
    let mut h = stock_page_on_a_block();
    let name = {
        let st = &h.state().state;
        camcraft_app::setup::stock_entity_name(&st.world, camcraft_app::setup::active(&st.world).as_deref())
    };
    h.state_mut().state.stock_ui.fit_margin = 7.0;
    h.state_mut().state.pending.push_back(CommandKind::DeleteByName(name.clone()));
    h.run_steps(3);
    let st = &h.state().state;
    assert!(model::find_by_name(&st.world, &name).is_none(), "the stock is deleted");
    assert!((st.stock_ui.dx - 60.0).abs() < 1e-9, "the deleted stock's size is gone: {}", st.stock_ui.dx);
    assert!((st.stock_ui.fit_margin - 7.0).abs() < 1e-9, "the margin is no part of the stock");
    assert!(!has_text(&h, super::super::stock_page::footer::NOT_APPLIED), "nothing typed yet");

    type_length_x(&mut h, "77");
    let before = h.state().state.doc_version;
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.doc_version > before, "the document changed");
    assert!((st.stock_ui.dx - 77.0).abs() < 1e-9, "the typed 77 survives: {}", st.stock_ui.dx);
    assert!(has_text(&h, super::super::stock_page::footer::NOT_APPLIED), "and it is flagged");

    h.get_by_role_and_label(Role::Pane, "Properties").get_by_label("Close").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Pane, "Properties").get_by_label("Discard").click();
    h.run_steps(2);
    let st = &h.state().state;
    assert_eq!(st.pane_target(), UiTarget::None, "page closed");
    assert!((st.stock_ui.dx - 60.0).abs() < 1e-9, "Discard drops the typed size: {}", st.stock_ui.dx);
    assert!((st.stock_ui.fit_margin - 7.0).abs() < 1e-9, "Discard keeps the margin");
}

#[test]
fn the_not_applied_flag_stays_inside_a_narrow_pane() {
    let _g = snapshot_guard();
    let mut h = stock_page_on_a_block();
    type_length_x(&mut h, "120");
    h.state_mut().dock.set_width(&crate::egui_app::shell::Tab::Properties, 200.0);
    h.run_steps(3);
    let pane = h.state().dock.rect_of(&crate::egui_app::shell::Tab::Properties).expect("properties laid out");
    fn walk(s: &egui::Shape, out: &mut Option<egui::Rect>) {
        match s {
            egui::Shape::Text(t) if t.galley.text() == super::super::stock_page::footer::NOT_APPLIED => {
                *out = Some(egui::Rect::from_min_size(t.pos, t.galley.size()));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut flag = None;
    for s in &h.output().shapes {
        walk(&s.shape, &mut flag);
    }
    let flag = flag.expect("an edit is pending: the flag is painted");
    assert!(flag.max.x <= pane.max.x, "the flag {flag:?} fits the pane {pane:?}");
}

/// #8276 evidence for the PR body: the Stock page with a typed edit
/// (`pending`) and after clicking Close (`close-ask`), dark and light,
/// written when `CAMCRAFT_8276_SHOTS_OUT` names a directory.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_8276_SHOTS_OUT"]
fn render_stock_footer_evidence_8276() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_8276_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_8276_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        let mut h = Harness::builder().with_size(Vec2::new(1280.0, 900.0)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        crate::actions::target(&mut h.state_mut().state, UiTarget::Stock);
        h.run_steps(3);
        type_length_x(&mut h, "120");
        h.run_steps(3);
        h.render().expect("render").save(out.join(format!("{tag}_{theme}_pending.png"))).expect("save image");
        h.get_by_role_and_label(Role::Pane, "Properties").get_by_label("Close").click();
        h.run_steps(3);
        h.render().expect("render").save(out.join(format!("{tag}_{theme}_close_ask.png"))).expect("save image");
    }
}
