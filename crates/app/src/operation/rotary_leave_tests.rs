//! #7409: the radial stock to leave of the rotary ball kinds at the
//! document's own laws - the seed (0), the leave table the rest and
//! avoid laws read, law (f)'s grown part, the store door and the
//! staleness digest (0 adds no bytes; a value regenerates).
//! Provenance: our own tests.

use super::seed::seed_params;
use super::{OpParams, OpType};

fn with(kind: OpType, s: f64) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    match &mut p {
        OpParams::RotaryParallel { stock_to_leave, .. }
        | OpParams::RotaryFlow { stock_to_leave, .. }
        | OpParams::RotaryGuided { stock_to_leave, .. } => *stock_to_leave = s,
        _ => unreachable!("a rotary ball kind"),
    }
    p
}

const KINDS: [OpType; 3] = [OpType::RotaryParallel, OpType::RotaryFlow, OpType::RotaryGuided];

#[test]
fn the_rotary_ball_kinds_seed_no_allowance_and_read_the_one_they_state() {
    for k in KINDS {
        let seeded = seed_params(k.ordinal());
        assert_eq!(super::stock_to_leave_of(&seeded), 0.0, "{k:?}: seeds on the part");
        assert_eq!(super::rotary_law::ball_leave_of(&seeded), 0.0, "{k:?}");
        let p = with(k, 0.4);
        assert_eq!(super::stock_to_leave_of(&p), 0.4, "{k:?}: the rest and avoid laws read the leave");
        assert_eq!(super::rotary_law::ball_leave_of(&p), 0.4, "{k:?}: law (f) grows the part by it");
        assert!(p.is_sane(), "{k:?}: a positive leave is storable");
        assert!(!with(k, -0.4).is_sane(), "{k:?}: a negative leave is not");
        assert!(!with(k, f64::NAN).is_sane(), "{k:?}: nor a NaN");
    }
    // Rotary Offset's shelf stays its rough's own reading.
    let mut offset = seed_params(OpType::RotaryOffset.ordinal());
    if let OpParams::RotaryOffset { stock_to_leave, .. } = &mut offset {
        *stock_to_leave = 0.4;
    }
    assert_eq!(super::rotary_law::ball_leave_of(&offset), 0.0);
}

#[test]
fn an_allowance_regenerates_and_zero_adds_no_bytes() {
    use std::hash::Hasher;
    let world = crate::world::new_world();
    let digest = |p: &OpParams| {
        let mut h = std::hash::DefaultHasher::new();
        p.stamp_with(&world, None, None, &mut h);
        h.finish()
    };
    for k in KINDS {
        assert_ne!(digest(&with(k, 0.0)), digest(&with(k, 0.4)), "{k:?}: a leave edit regenerates");
        assert_ne!(digest(&with(k, 0.4)), digest(&with(k, 0.5)), "{k:?}");
    }
}

/// #8085 (`fixture::a_turn_tests`): the short-way fact a rotary job's
/// fixture warnings and link re-judge read, the setup's machine's.
impl super::GenJob {
    pub(crate) fn a_turn_short(&self) -> bool {
        self.rotary_axis.1
    }
}
