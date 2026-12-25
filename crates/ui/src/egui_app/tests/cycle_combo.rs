//! #1445: the drill page's Cycle combo - every cycle has one label, the
//! label picks the cycle back, and the ream and the fine bore read in
//! plain English. The combo's own data, asserted structurally (no pixels).

use crate::operations::{cycle_from_index, cycle_index, cycle_names};
use camcraft_app::drilling::CycleChoice;

/// A fine bore as the combo picks it: no shift stated.
const FINE_UNSET: CycleChoice = CycleChoice::FineBore { shift_x_um: 0, shift_y_um: 0 };

const ALL: [CycleChoice; 13] = [
    CycleChoice::Auto,
    CycleChoice::Spot,
    CycleChoice::Drill,
    CycleChoice::Peck,
    CycleChoice::Tap,
    CycleChoice::Bore,
    CycleChoice::BackBore,
    CycleChoice::FloatingTap,
    CycleChoice::Ream,
    FINE_UNSET,
    CycleChoice::Deep,
    CycleChoice::SpotTo { mouth_um: 0 },
    CycleChoice::ChipBreakTap,
];

#[test]
fn every_cycle_has_one_label_and_picks_itself_back() {
    let names = cycle_names();
    assert_eq!(names.len(), ALL.len(), "one label per cycle: {names:?}");
    let mut seen = vec![false; names.len()];
    for c in ALL {
        let i = cycle_index(&c);
        assert!(i < names.len(), "{c:?} indexes past the list");
        assert!(!seen[i], "{c:?} shares label {:?}", names[i]);
        seen[i] = true;
        assert_eq!(cycle_from_index(i), c, "label {:?} picks {c:?} back", names[i]);
    }
}

#[test]
fn the_ream_reads_in_plain_english_and_an_unknown_index_is_auto() {
    assert_eq!(cycle_names()[cycle_index(&CycleChoice::Ream)], "Ream (feed in, feed out)");
    assert_eq!(cycle_from_index(cycle_names().len()), CycleChoice::Auto, "never a neighbouring cycle");
}

#[test]
fn the_fine_bore_reads_in_plain_english_and_its_pick_states_no_shift() {
    let stated = CycleChoice::FineBore { shift_x_um: 300, shift_y_um: -400 };
    let i = cycle_index(&stated);
    assert_eq!(cycle_names()[i], "Fine bore (oriented stop, shift)");
    assert_eq!(cycle_index(&FINE_UNSET), i, "the label is the cycle's, whatever its shift");
    // No default shift: the pick is zero, which the command refuses by name.
    assert_eq!(cycle_from_index(i), FINE_UNSET);
}

/// #2443: full-retract pecking is a cycle the user can pick; its label
/// says what it does.
#[test]
fn the_deep_peck_reads_in_plain_english() {
    let i = cycle_index(&CycleChoice::Deep);
    assert_eq!(cycle_names()[i], "Deep peck (full retract)");
    assert_eq!(cycle_from_index(i), CycleChoice::Deep);
}

/// #3482: the rigid tap that breaks the chip is a cycle the user can
/// pick; its label says what it does, and the older indices stay.
#[test]
fn the_chip_break_tap_reads_in_plain_english() {
    let i = cycle_index(&CycleChoice::ChipBreakTap);
    assert_eq!(cycle_names()[i], "Tap (rigid, chip break)");
    assert_eq!(cycle_from_index(i), CycleChoice::ChipBreakTap);
    assert_eq!(cycle_names()[cycle_index(&CycleChoice::Tap)], "Tap (rigid)", "the plain tap keeps its label");
    assert_eq!(cycle_index(&CycleChoice::Deep), 10, "an older index did not move");
}

/// #3482: the chip-break tap has no Auto peck, so the Peck depth hint does
/// not promise one; each other cycle keeps the Auto hint.
#[test]
fn the_chip_break_tap_peck_hint_asks_for_a_stated_peck() {
    use crate::egui_app::holes_page::peck_hint;
    let tap = peck_hint(&CycleChoice::ChipBreakTap);
    assert!(tap.contains("no Auto peck") && tap.contains("state"), "{tap}");
    for c in ALL.iter().filter(|c| **c != CycleChoice::ChipBreakTap) {
        assert!(peck_hint(c).starts_with("Auto lets the cycle size itself"), "{c:?}");
    }
}

/// #897: a spot to a diameter is a cycle the user can pick; its pick states no mouth.
#[test]
fn the_spot_to_reads_in_plain_english_and_its_pick_states_no_mouth() {
    let stated = CycleChoice::SpotTo { mouth_um: 6350 };
    let i = cycle_index(&stated);
    assert_eq!(cycle_names()[i], "Spot to diameter");
    assert_eq!(cycle_index(&CycleChoice::SpotTo { mouth_um: 0 }), i, "the label is the cycle's, whatever its mouth");
    assert_eq!(cycle_from_index(i), CycleChoice::SpotTo { mouth_um: 0 });
}
