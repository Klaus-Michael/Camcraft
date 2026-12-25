//! #3482: a chip-break tap answers to the laws of a tap, on the disc and
//! the helpers of `tap_entry` (moved verbatim out of it: the 400-line law).
//!
//! Provenance: our own tap laws (`drilling::tap_peck`); no vendor material.

use super::*;

/// The chip-break tap (#3482): the tap of [`tap_params`] with a 3 mm peck.
fn chip_break_tap() -> OpParams {
    let mut p = tap_params(CycleChoice::ChipBreakTap);
    if let OpParams::Drill { peck, .. } = &mut p {
        *peck = 3.0;
    }
    p
}

/// #3482: a chip-break tap answers to the laws of a tap. An undrilled
/// hole refuses it; behind its tap drill it generates, it is judged at the
/// thread's core (not at its major diameter), its tap drill pairs with it,
/// and the cached cycle carries the peck.
#[test]
fn a_chip_break_tap_answers_to_the_tap_laws() {
    let src = || SrcRef::Entity("disc".into());
    let (world, mut history) = tap_world();
    history.execute(&world, CreateOperation::new(&world, "Tap1", TAP, src(), chip_break_tap()).expect("create"));
    let msg = generate(&world, &mut history);
    assert!(msg.contains("Tap1") && msg.contains("is not drilled yet"), "{msg}");

    let (world, mut history) = tap_world();
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
    history.execute(&world, CreateOperation::new(&world, "Tap1", TAP, src(), chip_break_tap()).expect("create"));
    regen_paired(&world, &mut history, "Drill1");
    assert_eq!(generate(&world, &mut history), "", "the drilled chip-break tap generates");
    assert_eq!(status(&world, "Tap1"), OpStatus::Ok);
    assert_eq!(posting::verification_gate(&world), Vec::<String>::new(), "the tap at its core and its paired drill");
    let cache = model::find_by_name(&world, "Tap1").and_then(|e| model::toolpath_of(&world, &e)).expect("cached path");
    assert_eq!(cache.path.cycles.len(), 1);
    assert_eq!(cache.path.cycles[0].kind, camcraft_app::cl::CycleKind::Tap);
    assert_eq!(cache.path.cycles[0].peck, 3.0);
}
