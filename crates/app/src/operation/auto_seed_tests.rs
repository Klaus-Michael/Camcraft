//! The Auto seed law's own tests (#6888), one for each family it serves.
//!
//! Every assertion pins the number that lands in a field, not the shape of
//! the code that computes it: a seed is a cut, and a moved number here is
//! a changed program.

use super::*;
use crate::operation::OpType;

#[test]
fn mill_stepover_seeds_the_scallop_law_on_the_reference_r3_ball() {
    // #6888: sqrt(24 x tol) - the scallop law 2*sqrt(r x tol) on a 3 mm
    // radius reference ball - as the pages held it before the move.
    let seed = auto_seed(OpType::Finish3D, AutoField::Stepover, SeedInputs::new().tolerance(0.02));
    let want = 0.692_820_323_027_550_9;
    assert!(
        (seed.number().unwrap_or(f64::NAN) - want).abs() < 1e-12,
        "3D Finish stepover: {:?}",
        seed.number()
    );
    // The same row on the 5-axis and swarf kinds: one law, one number.
    for kind in [
        OpType::Parallel5D,
        OpType::Flow5D,
        OpType::Swarf,
        OpType::AdvancedSwarf,
        OpType::RotaryParallel,
        OpType::RotaryFlow,
        OpType::RotaryGuided,
    ] {
        assert_eq!(
            auto_seed(kind, AutoField::Stepover, SeedInputs::new().tolerance(0.02))
                .number()
                .unwrap_or(f64::NAN),
            want,
            "{kind:?} stepover"
        );
    }
}

#[test]
fn mill_minimum_step_seeds_a_tenth_of_the_reference_ball_s_stepdown() {
    // #6888: 0.1 x 2*sqrt(r x tol) on the reference R3 ball - 0.0489 mm at
    // a 0.02 mm cusp, which is what the page seeded.
    let seed = auto_seed(OpType::Finish3D, AutoField::MinStep, SeedInputs::new().tolerance(0.02));
    let want = 0.048_989_794_855_663_56;
    assert!(
        (seed.number().unwrap_or(f64::NAN) - want).abs() < 1e-12,
        "minimum step: {:?}",
        seed.number()
    );
}

#[test]
fn steep_stepover_seeds_the_ladder_stepdown_not_the_raster_spacing() {
    // #6888: 2*sqrt(r x tol) at a 0.02 mm cusp - 0.4899 mm, the flank's own
    // level spacing - where the raster's stepover seeds 0.6928 mm.
    let steep = auto_seed(OpType::Finish3D, AutoField::SteepStepover, SeedInputs::new().tolerance(0.02));
    let want = 0.489_897_948_556_635_6;
    assert!(
        (steep.number().unwrap_or(f64::NAN) - want).abs() < 1e-12,
        "steep stepover: {:?}",
        steep.number()
    );
}

#[test]
fn chord_tolerance_seeds_a_quarter_of_the_cusp_height() {
    // #6888: the law every program posted before the field existed.
    let seed = auto_seed(OpType::Finish3D, AutoField::ChordTolerance, SeedInputs::new().tolerance(0.02));
    assert_eq!(seed.number().ok(), Some(0.005), "chord tolerance");
    for kind in [
        OpType::Parallel5D,
        OpType::Contour5D,
        OpType::Flow5D,
        OpType::Swarf,
        OpType::AdvancedSwarf,
        OpType::RotaryContour,
        OpType::RotaryParallel,
    ] {
        assert_eq!(
            auto_seed(kind, AutoField::ChordTolerance, SeedInputs::new().tolerance(0.04))
                .number()
                .ok(),
            Some(0.01),
            "{kind:?} chord tolerance"
        );
    }
}

#[test]
fn the_3d_finish_stated_seeds_hold_their_numbers() {
    // #6888: 0.5 mm stepdown, a 24 mm Pencil reference ball, and 5 mm of
    // opening fill - the three stated seeds of the finish page.
    let inputs = SeedInputs::new();
    assert_eq!(
        auto_seed(OpType::Finish3D, AutoField::Stepdown, inputs).number().ok(),
        Some(0.5)
    );
    assert_eq!(
        auto_seed(OpType::Finish3D, AutoField::ReferenceBall, inputs).number().ok(),
        Some(24.0)
    );
    assert_eq!(
        auto_seed(OpType::Finish3D, AutoField::FillOpenings, inputs).number().ok(),
        Some(5.0)
    );
    // main's holder tilt row seeded 30 degrees; on the law it keeps them.
    assert_eq!(
        auto_seed(OpType::Finish3D, AutoField::HolderTilt, inputs).number().ok(),
        Some(30.0)
    );
}

#[test]
fn the_rotary_radial_stepdown_keeps_the_row_value_main_held() {
    // #6888 + #7470 + #7471 + #7472: the Rotary Flow, Rotary Guided and
    // Rotary Parallel radial stepdown rows drew 1.0 mm on `main` before reading this law. Putting
    // the row on the law moved the seed's house, not its value: 1.0 mm, and
    // not the 3D Finish waterline drop's 0.5 mm, which is a different level
    // drop on a different kind.
    let inputs = SeedInputs::new();
    assert_eq!(
        auto_seed(OpType::RotaryFlow, AutoField::RotaryRadialStepdown, inputs).number().ok(),
        Some(1.0)
    );
    assert_eq!(
        auto_seed(OpType::RotaryGuided, AutoField::RotaryRadialStepdown, inputs).number().ok(),
        Some(1.0)
    );
    assert_eq!(
        auto_seed(OpType::RotaryParallel, AutoField::RotaryRadialStepdown, inputs).number().ok(),
        Some(1.0)
    );
    assert_eq!(
        auto_seed(OpType::Finish3D, AutoField::RotaryRadialStepdown, inputs).refusal(),
        Some(&AutoSeedError::NotAField { kind: OpType::Finish3D, field: AutoField::RotaryRadialStepdown })
    );
}

#[test]
fn kerf_seeds_the_stated_number_of_each_sheet_process() {
    // #6888 moves seeds and changes none: plasma 1.5, laser 0.2, waterjet
    // 0.8 mm, as the pages seeded them. A changed kerf seed would change a
    // part dimension. No tool input reaches the law, so a missing or wrong
    // head cannot refuse it.
    let inputs = SeedInputs::new();
    let pin = |kind| auto_seed(kind, AutoField::Kerf, inputs).number().ok();
    assert_eq!(pin(OpType::PlasmaProfile), Some(1.5));
    assert_eq!(pin(OpType::LaserProfile), Some(0.2));
    assert_eq!(pin(OpType::WaterjetProfile), Some(0.8));
}

#[test]
fn the_plasma_table_seeds_the_stated_controller_numbers() {
    // #6888: 2500 mm/min, 3.8 mm pierce, 1.5 mm cut, 0.5 s delay - the
    // numbers a user starts from when the controller's table is not used.
    let inputs = SeedInputs::new();
    let pin = |field| auto_seed(OpType::PlasmaProfile, field, inputs).number().ok();
    assert_eq!(pin(AutoField::CutFeed), Some(2500.0));
    assert_eq!(pin(AutoField::PierceHeight), Some(3.8));
    assert_eq!(pin(AutoField::CutHeight), Some(1.5));
    assert_eq!(pin(AutoField::PierceDelay), Some(0.5));
}

#[test]
fn retract_feed_seeds_2540_mm_per_min_for_the_2d_pocket() {
    // #6888: the vertical lift a rapid leaves at, 2540 mm/min.
    let seed = auto_seed(OpType::Pocket, AutoField::RetractFeed, SeedInputs::new());
    assert_eq!(seed.number().ok(), Some(2540.0));
}

#[test]
fn the_pre_positioning_feed_keeps_the_row_value_main_held() {
    // #6888 + #4095: the Drill page's deep-hole row drew 200 mm/min on
    // `main` before it read this law; a kind with no such row refuses.
    let inputs = SeedInputs::new();
    assert_eq!(auto_seed(OpType::Drill, AutoField::PrepositionFeed, inputs).number().ok(), Some(200.0));
    assert_eq!(
        auto_seed(OpType::Bore, AutoField::PrepositionFeed, inputs).refusal(),
        Some(&AutoSeedError::NotAField { kind: OpType::Bore, field: AutoField::PrepositionFeed })
    );
}

#[test]
fn sinker_wear_seeds_0_05_mm_lost_over_5_mm_and_a_layer_at_1_mm() {
    // #6888: the measured wear pair and the layer step, on both sinker
    // kinds (the side burn draws the same rows).
    for kind in [OpType::SinkerBurn, OpType::SinkerSideBurn] {
        let inputs = SeedInputs::new();
        assert_eq!(
            auto_seed(kind, AutoField::SinkerWear, inputs).number().ok(),
            Some(0.05),
            "{kind:?} wear"
        );
        assert_eq!(
            auto_seed(kind, AutoField::SinkerWearOver, inputs).number().ok(),
            Some(5.0),
            "{kind:?} wear over"
        );
        assert_eq!(
            auto_seed(kind, AutoField::SinkerLayer, inputs).number().ok(),
            Some(1.0),
            "{kind:?} layer"
        );
    }
}

#[test]
fn trochoid_slot_loop_width_seeds_half_the_slot_width() {
    // #6888: half the slot, floored at 0.1 mm, as the page seeded it.
    let seed = auto_seed(OpType::TrochoidalSlot, AutoField::SlotLoopWidth, SeedInputs::new().width(6.0));
    assert_eq!(seed.number().ok(), Some(3.0));
    let narrow = auto_seed(OpType::TrochoidalSlot, AutoField::SlotLoopWidth, SeedInputs::new().width(0.1));
    assert_eq!(narrow.number().ok(), Some(0.1), "the 0.1 mm floor");
}

#[test]
fn break_through_seeds_the_one_millimetre_clearance() {
    // #6888: the drilling law's own THROUGH_CLEAR, on each through-hole
    // kind.
    for kind in [OpType::Drill, OpType::Bore, OpType::Thread] {
        let seed = auto_seed(kind, AutoField::BreakThrough, SeedInputs::new());
        assert_eq!(seed.number().ok(), Some(crate::drilling::THROUGH_CLEAR), "{kind:?}");
    }
}

#[test]
fn lead_lengths_seed_the_operation_s_own_lead() {
    // #6888: an override's stated length starts at the operation's own.
    for kind in [OpType::PlasmaProfile, OpType::LaserProfile, OpType::WaterjetProfile] {
        let seed = auto_seed(kind, AutoField::LeadIn, SeedInputs::new().lead(5.0));
        assert_eq!(seed.number().ok(), Some(5.0), "{kind:?} lead in");
        let out = auto_seed(kind, AutoField::LeadOut, SeedInputs::new().lead(3.0));
        assert_eq!(out.number().ok(), Some(3.0), "{kind:?} lead out");
    }
}

#[test]
fn a_lead_of_zero_seeds_a_zero_override() {
    // #6888 review: a lead of 0 is legal on the operation and on an
    // override (`sheet/lead_plan.rs`), so the override's stated length
    // starts at 0 and the toggle stays live.
    for kind in [OpType::PlasmaProfile, OpType::LaserProfile, OpType::WaterjetProfile] {
        for field in [AutoField::LeadIn, AutoField::LeadOut] {
            let seed = auto_seed(kind, field, SeedInputs::new().lead(0.0));
            assert_eq!(seed.number().ok(), Some(0.0), "{kind:?} {field:?}");
        }
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            let seed = auto_seed(kind, AutoField::LeadIn, SeedInputs::new().lead(bad));
            assert!(seed.number().is_err(), "{kind:?} lead {bad} authored {:?}", seed.number());
        }
    }
}

#[test]
fn loop_width_seeds_two_millimetres_and_return_feed_the_cutting_feed() {
    // #6888: the 2D Adaptive's two trochoidal seeds.
    let inputs = SeedInputs::new().feed(900.0);
    assert_eq!(
        auto_seed(OpType::Adaptive2D, AutoField::LoopWidth, inputs).number().ok(),
        Some(2.0)
    );
    assert_eq!(
        auto_seed(OpType::Adaptive2D, AutoField::ReturnFeed, inputs).number().ok(),
        Some(900.0)
    );
}

#[test]
fn a_field_the_kind_does_not_carry_answers_a_typed_refusal() {
    // #6888: a plasma torch has no cusp height, so no scallop seed. The
    // answer is the refusal, never a stand-in number.
    let seed = auto_seed(OpType::PlasmaProfile, AutoField::Stepover, SeedInputs::new().tolerance(0.02));
    assert_eq!(
        seed.refusal(),
        Some(&AutoSeedError::NotAField {
            kind: OpType::PlasmaProfile,
            field: AutoField::Stepover
        })
    );
    assert!(seed.number().is_err());
    let text = seed.refusal().map(ToString::to_string).unwrap_or_default();
    assert!(text.contains("PlasmaProfile") && text.contains("Stepover"), "{text}");
}

#[test]
fn a_seed_whose_input_the_operation_lacks_answers_a_typed_refusal() {
    // #6888: no cusp height stated means no scallop seed, not a default
    // spacing.
    let seed = auto_seed(OpType::Finish3D, AutoField::Stepover, SeedInputs::new());
    assert_eq!(
        seed.refusal(),
        Some(&AutoSeedError::NoInput {
            field: AutoField::Stepover,
            input: "cusp height"
        })
    );
    // A zero or non-finite cusp height authors nothing either.
    for bad in [0.0, -0.02, f64::NAN, f64::INFINITY] {
        let seed = auto_seed(OpType::Finish3D, AutoField::ChordTolerance, SeedInputs::new().tolerance(bad));
        assert!(seed.number().is_err(), "tolerance {bad} authored {:?}", seed.number());
    }
}

#[test]
fn the_boundary_feed_seeds_the_operations_own_feed() {
    // #5591 x #6888: the 3D Finish boundary pass's feed row states the
    // operation's own feed, the same quantity `ReturnFeed` seeds from. The
    // page passed a bare `f64` here, so this field had no law to ask.
    let seed = auto_seed(OpType::Finish3D, AutoField::BoundaryFeed, SeedInputs::new().feed(1250.0));
    assert_eq!(seed.number().ok(), Some(1250.0));
    assert_eq!(seed.kind(), OpType::Finish3D);
    assert_eq!(seed.field(), AutoField::BoundaryFeed);

    // No feed stated: the refusal names the input, never a stand-in.
    let bare = auto_seed(OpType::Finish3D, AutoField::BoundaryFeed, SeedInputs::new());
    assert_eq!(
        bare.refusal(),
        Some(&AutoSeedError::NoInput { field: AutoField::BoundaryFeed, input: "cutting feed" })
    );

    // A feed that cannot author a cut refuses too.
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let seed = auto_seed(OpType::Finish3D, AutoField::BoundaryFeed, SeedInputs::new().feed(bad));
        assert!(seed.number().is_err(), "a feed of {bad} authored {:?}", seed.number());
    }

    // A kind whose page draws no such row refuses by name.
    let elsewhere = auto_seed(OpType::Adaptive2D, AutoField::BoundaryFeed, SeedInputs::new().feed(900.0));
    assert_eq!(
        elsewhere.refusal(),
        Some(&AutoSeedError::NotAField { kind: OpType::Adaptive2D, field: AutoField::BoundaryFeed })
    );
    let text = elsewhere.refusal().map(ToString::to_string).unwrap_or_default();
    assert!(text.contains("Adaptive2D") && text.contains("Boundary feed"), "{text}");
}

#[test]
fn every_auto_field_reaches_a_number_on_every_kind_that_draws_it() {
    // #6888: the completeness pin. Each field names at least one kind, and
    // every kind it names resolves the law with ripe inputs - so a new row
    // that forgets its law, or a kind that loses its field, fails here.
    let all = [
        AutoField::Stepover,
        AutoField::SteepStepover,
        AutoField::MinStep,
        AutoField::Stepdown,
        AutoField::RotaryRadialStepdown,
        AutoField::ChordTolerance,
        AutoField::ReferenceBall,
        AutoField::FillOpenings,
        AutoField::HolderTilt,
        AutoField::LoopWidth,
        AutoField::SlotLoopWidth,
        AutoField::ReturnFeed,
        AutoField::BoundaryFeed,
        AutoField::BreakThrough,
        AutoField::Kerf,
        AutoField::CutFeed,
        AutoField::PierceHeight,
        AutoField::CutHeight,
        AutoField::PierceDelay,
        AutoField::RetractFeed,
        AutoField::PrepositionFeed,
        AutoField::SinkerLayer,
        AutoField::SinkerWear,
        AutoField::SinkerWearOver,
        AutoField::LeadIn,
        AutoField::LeadOut,
    ];
    let ripe = SeedInputs::new().tolerance(0.02).feed(900.0).width(6.0).lead(5.0);
    for field in all {
        assert!(!field.kinds().is_empty(), "{field:?} names no kind");
        for &kind in field.kinds() {
            let seed = auto_seed(kind, field, ripe);
            match seed.number() {
                Ok(n) => assert!(n.is_finite() && n > 0.0, "{kind:?} {field:?} seeded {n}"),
                Err(why) => panic!("{kind:?} {field:?} has no seed: {why}"),
            }
        }
    }
}
