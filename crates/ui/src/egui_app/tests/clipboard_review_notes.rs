//! Clipboard review-note preservation; provenance: our own regression test.

use super::*;

#[test]
fn clipboard_keeps_review_notes_after_source_is_deleted() {
    let mut shell = ShellUi::seeded();
    let source = model::find_by_name(&shell.state.world, "Contour1").expect("source");
    let mut meta = model::operation_meta_of(&shell.state.world, &source);
    meta.needs_review = vec!["Legacy rest settings were dropped".into()];
    source.entity_view(&shell.state.world).set(meta.clone());
    shell.state.copy_operation("Contour1");
    shell.state.history.execute(&shell.state.world,
        camcraft_app::commands::DeleteOperation::new(&shell.state.world, "Contour1").expect("delete source"));
    shell.state.paste_operation();
    shell.state.drain_actions();
    let copy = model::find_by_name(&shell.state.world, "Contour1 Copy").expect("copy");
    assert_eq!(model::operation_meta_of(&shell.state.world, &copy).needs_review, meta.needs_review);
}

/// #8412: the part turns between Copy and Paste. The source operation
/// follows the turn, and the copy gets the same places, not the old ones.
#[test]
fn a_copy_follows_a_turn_of_the_part_before_the_paste() {
    use camcraft_app::commands::{AlignPartToSetup, CreateSetup, EditOperationParams};
    let mut shell = ShellUi::seeded();
    let setup = CreateSetup::new(&shell.state.world, None, None).expect("setup");
    shell.state.history.execute(&shell.state.world, setup);
    let read = |shell: &ShellUi, name: &str| {
        let e = model::find_by_name(&shell.state.world, name).expect("operation");
        model::operation_of(&shell.state.world, &e).expect("operation").params
    };
    let mut params = read(&shell, "Contour1");
    params.path_picks_mut().expect("a contour takes a start point").start =
        vec![camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(7.0, 3.0))];
    let edit = EditOperationParams::new(&shell.state.world, "Contour1", params).expect("start point");
    shell.state.history.execute(&shell.state.world, edit);
    shell.state.copy_operation("Contour1");
    let before = read(&shell, "Contour1");
    let setup = camcraft_app::setup::active(&shell.state.world).expect("a setup is active");
    let turn = AlignPartToSetup::angles(&shell.state.world, &setup, [0.0, 0.0, 90.0]).expect("turn");
    shell.state.history.execute(&shell.state.world, turn);
    let turned = read(&shell, "Contour1");
    assert_ne!(turned.path_picks(), before.path_picks(), "the source follows");
    shell.state.paste_operation();
    shell.state.drain_actions();
    assert_eq!(read(&shell, "Contour1 Copy").path_picks(), turned.path_picks(), "{}", *shell.state.status);
}

#[test]
fn copy_refuses_managed_setup_probe_and_keeps_clipboard_empty() {
    let mut shell = ShellUi::seeded();
    let probe = model::find_by_name(&shell.state.world, "Contour1").expect("operation");
    let mut meta = model::operation_meta_of(&shell.state.world, &probe);
    meta.setup_work_offset_probe = true;
    probe.entity_view(&shell.state.world).set(meta);

    shell.state.copy_operation("Contour1");
    assert!(shell.state.operation_clipboard.is_none(), "clipboard must stay empty");
    assert!(
        shell.state.status.contains("copy refused"),
        "expected copy refused status, got: {}",
        shell.state.status
    );
}
