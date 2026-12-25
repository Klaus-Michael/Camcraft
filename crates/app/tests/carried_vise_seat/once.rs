//! The seat check costs a read of the stock: one state of a document is judged
//! once, whoever asks.
//! Provenance: our own fixtures.

use super::*;

use camcraft_app::commands::MoveFixture;
use camcraft_app::seat_check::judgements;

/// The faced job in a right vise with a cut in Setup2.
fn right_job() -> (World, History, String) {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = InsertVise::new(&world, &low_vise(12.0).with_opening(53.72), Some("Setup2"), VisePlacement::At(at(0.0, 26.86, 0.0))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 15.0));
    (world, h, name)
}

#[test]
fn one_post_judges_the_document_once() {
    let (world, mut h, vise) = right_job();
    let before = judgements();
    assert!(posting::post_setup_unwritten(&world).is_ok(), "a right job posts");
    assert_eq!(judgements() - before, 1, "one post, one judgement");
    let _ = (posting::verification_gate(&world), seat_check::findings(&world), posting::post_setup_unwritten(&world));
    assert_eq!(judgements() - before, 1, "and the gate, the list and a second post read the same");
    // Each change of the document is judged again, and the old answer is not used.
    h.execute(&world, MoveFixture::new(&world, &vise, at(0.0, 26.86, -2.0)).expect("move"));
    assert!(of(&world, Level::Hold).len() == 1 && judgements() - before == 2, "the vise moved");
    assert!(h.undo(&world) && of(&world, Level::Hold).is_empty(), "and back");
    activate(&world, &mut h, "Setup1");
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 66.0, dy: 53.72, dz: 29.0 }, Location::default()).expect("stock"));
    let asked = judgements();
    let _ = seat_check::findings(&world);
    assert_eq!(judgements() - asked, 1, "the stock changed");
}
