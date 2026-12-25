//! #7470 (Rotary Flow), #7472 (Rotary Parallel): the radial stepdown at
//! the document's own laws - the seed (unset), the store door, and the
//! staleness digest (a stepdown or a cap edit regenerates).
//! Provenance: our own tests.

use super::seed::seed_params;
use super::{OpParams, OpType};

const KINDS: [OpType; 2] = [OpType::RotaryFlow, OpType::RotaryParallel];

fn with(kind: OpType, stepdown: Option<f64>, max: Option<u32>) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    let (OpParams::RotaryFlow { stepdown: s, max_passes: m, .. } | OpParams::RotaryParallel { stepdown: s, max_passes: m, .. }) = &mut p else {
        unreachable!("a rotary kind with a stepdown")
    };
    (*s, *m) = (stepdown, max);
    p
}

fn ladder(p: &OpParams) -> (Option<f64>, Option<u32>) {
    match p {
        OpParams::RotaryFlow { stepdown, max_passes, .. } | OpParams::RotaryParallel { stepdown, max_passes, .. } => (*stepdown, *max_passes),
        other => unreachable!("a rotary kind with a stepdown, got {other:?}"),
    }
}

#[test]
fn rotary_flow_seeds_no_stepdown_and_its_door_takes_only_a_depth() {
    for kind in KINDS {
        assert_eq!(ladder(&seed_params(kind.ordinal())), (None, None), "{kind:?}");
        assert!(with(kind, Some(0.5), Some(1)).is_sane(), "{kind:?}");
        for bad in [with(kind, Some(0.0), None), with(kind, Some(-1.0), None), with(kind, Some(f64::NAN), None), with(kind, Some(1.0), Some(0)), with(kind, None, Some(3))] {
            assert!(!bad.is_sane(), "{bad:?}");
        }
    }
}

#[test]
fn a_stepdown_or_cap_edit_regenerates() {
    use std::hash::Hasher;
    let world = crate::world::new_world();
    let digest = |p: &OpParams| {
        let mut h = std::hash::DefaultHasher::new();
        p.stamp_with(&world, None, None, &mut h);
        h.finish()
    };
    for kind in KINDS {
        let all = [with(kind, None, None), with(kind, Some(1.0), None), with(kind, Some(1.5), None), with(kind, Some(1.0), Some(3)), with(kind, Some(1.0), Some(4))];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(digest(a), digest(b), "{a:?} / {b:?}");
            }
        }
    }
}

// Moved here from `tests.rs` with the twins' new fields (#7472, the
// 400-line law).
#[test]
fn rotary_twins_stamp_apart_and_with_their_stepover() {
    // M5.1 stage E, the registry's law at the digest: rows 12 and 13
    // differ from every earlier row by their tag byte, the twins
    // differ from each other (the contour mints no stepover bytes at
    // all), and the parallel's Some-or-derived spacing must never
    // digest as the number 0 - the raster kinds' split, ride again.
    use super::Height;
    use std::hash::Hasher;
    let world = crate::world::new_world();
    let contour = OpParams::RotaryContour {
        pass_lead: Default::default(),
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(-5.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        stated_axis: None,
        picks: Default::default(),
    };
    let parallel = |stepover: Option<f64>| OpParams::RotaryParallel {
        pass_lead: Default::default(),
        tolerance: 0.05,
        chord_tolerance: None,
        stepover,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(-5.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        stated_axis: None,
        picks: Default::default(),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    };
    let digest = |p: &OpParams| {
        let mut h = std::hash::DefaultHasher::new();
        p.stamp_with(&world, None, None, &mut h);
        h.finish()
    };
    assert_ne!(digest(&contour), digest(&parallel(None)), "the twins are different rows");
    assert_ne!(digest(&parallel(None)), digest(&parallel(Some(1.5))), "a derived spacing is not the number 0");
    assert_eq!(digest(&parallel(Some(1.5))), digest(&parallel(Some(1.5))));
}
