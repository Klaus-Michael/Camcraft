//! The Cycle combo of the Drill page: its labels in `CycleChoice` index
//! order and the index law both ways, moved verbatim out of
//! `operations.rs` (#3482, 400-line law).
//!
//! Provenance: our own law; the cycle names follow the published
//! machining vocabulary (RS-274 / ISO 6983 canned cycles).

/// The Cycle combo's labels, in `CycleChoice` index order (M1.6). Auto
/// again sits beside the explicit choices - and it is the tool that
/// answers for it ([`camcraft_app::drilling::auto_kind`]: a tap cycle
/// for a tap, a boring cycle for a bore, depth-vs-diameter otherwise),
/// so the note next to the combo reads from the op's tool, not a guess.
pub fn cycle_names() -> &'static [&'static str] {
    &[
        "Auto", "Spot", "Drill", "Peck", "Tap (rigid)", "Bore", "Back bore", "Tap (floating holder)",
        "Ream (feed in, feed out)", "Fine bore (oriented stop, shift)", "Deep peck (full retract)", "Spot to diameter",
        "Tap (rigid, chip break)",
    ]
}

/// Combo index for a cycle choice - the inverse of what picking names.
pub(crate) fn cycle_index(c: &camcraft_app::drilling::CycleChoice) -> usize {
    use camcraft_app::drilling::CycleChoice as C;
    match c {
        C::Auto => 0,
        C::Spot => 1,
        C::Drill => 2,
        C::Peck => 3,
        C::Tap => 4,
        C::FloatingTap => 7,
        C::Bore => 5,
        C::BackBore => 6,
        C::Ream => 8,
        C::FineBore { .. } => 9,
        C::Deep => 10, C::SpotTo { .. } => 11,
        C::ChipBreakTap => 12,
    }
}

/// The cycle a combo index picks - the inverse of [`cycle_index`]. An
/// index outside the list reads as Auto, never as a neighbouring cycle.
pub(crate) fn cycle_from_index(i: usize) -> camcraft_app::drilling::CycleChoice {
    use camcraft_app::drilling::CycleChoice as C;
    match i {
        1 => C::Spot,
        2 => C::Drill,
        3 => C::Peck,
        4 => C::Tap,
        5 => C::Bore,
        6 => C::BackBore,
        7 => C::FloatingTap,
        8 => C::Ream,
        // #1445: a fine bore has no default shift. The pick states none
        // (zero); the page's two shift fields state it, and Apply refuses
        // the cycle by name while it is zero.
        9 => C::FineBore { shift_x_um: 0, shift_y_um: 0 },
        10 => C::Deep, // #2443: appended so older indices stay
        11 => C::SpotTo { mouth_um: 0 }, // #897: no default mouth; the page's field states it, zero is refused
        // #3482: a rigid tap that breaks the chip, appended so older indices stay.
        12 => C::ChipBreakTap,
        _ => C::Auto,
    }
}
