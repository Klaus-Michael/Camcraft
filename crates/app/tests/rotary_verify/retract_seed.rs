//! The radial retract's seed and its gate below the radial clearance,
//! #3490 review F3 (moved out of `rotary_verify.rs` by the 400-line law;
//! a pure move).
//!
//! Provenance: our own fixtures (the rotary_verify suite's turned bar).

use super::*;

/// #3490 review F3: the relink hops at `min(retract, clearance)`, so a
/// retract seeded ABOVE clearance is silently clamped and never takes
/// effect. Both banded rotary kinds seed the retract BELOW clearance
/// (the #4005 rule); pin the seed, not just the generated path.
#[test]
fn the_radial_retract_seed_sits_below_the_radial_clearance_seed() {
    // Kind row indices: RotaryContour = 20, RotaryParallel = 21.
    for kind in [20usize, 21] {
        let seeded = operation::retype_params(&params(Kind::Contour, 25.0), kind);
        let (cl, re) = match seeded {
            OpParams::RotaryContour { clearance_r, retract_r, .. }
            | OpParams::RotaryParallel { clearance_r, retract_r, .. } => (
                clearance_r.expect("a seeded clearance radius"),
                retract_r.expect("a seeded retract radius"),
            ),
            _ => panic!("the seed is not a banded rotary kind"),
        };
        assert_eq!(cl.source, RadialSource::StockOd);
        assert_eq!(re.source, RadialSource::StockOd);
        assert!(re.offset < cl.offset, "the seeded hop must sit below clearance: {re:?} vs {cl:?}");
    }
}

/// #3490 review F3, gate half: an author who raises the retract above
/// clearance is named at the command, instead of losing the field to the
/// relink's silent `min(retract, clearance)` clamp.
#[test]
fn a_retract_above_clearance_is_refused_by_name() {
    let world = bar_with_contour([None, None, None, None]);
    let mut p = params(Kind::Contour, 25.0);
    if let OpParams::RotaryContour { clearance_r, retract_r, .. } = &mut p {
        *clearance_r = Some(RadialHeight::of(RadialSource::StockOd, 5.0));
        *retract_r = Some(RadialHeight::of(RadialSource::StockOd, 10.0));
    }
    let e = CreateOperation::new(&world, "OP2", "BN-0600", SrcRef::Entity("bar".into()), p)
        .map(|_| ())
        .expect_err("a retract above clearance must refuse the command");
    let msg = e.to_string();
    assert!(msg.contains("Retract radius") && msg.contains("clamped"), "{msg}");
}
