//! The Multi-axis Rough stamp against its ladder and cone (moved out of
//! `operation/tests.rs` by the 400-line law; a pure move).
//!
//! Provenance: our own tests over our own operation kinds.

use super::*;

#[test]
fn multiaxis_rough_stamp_moves_with_its_ladder_and_cone() {
    // M5.1 stage E3, row 15: the stamped ladder shares Pocket3D's
    // bridge bytes, so the tag must split them even at identical
    // numbers - and the cone the poses live inside is kernel input
    // here (the stamp reads it), not window dressing: each angle
    // moves the stamp on its own.
    let world = crate::world::new_world();
    let rough = |lead: f64, lag: f64, tilt: f64| OpParams::MultiAxisRough {
        links: crate::links::Links::ROUGH3D,
        tolerance: 0.05,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(-5.0),
        stepdown: 3.0,
        feed: 800.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::Auto,
        entry: crate::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        lead_deg: lead,
        lag_deg: lag,
        max_tilt_deg: tilt,
        shank_avoid: false,
        picks: Default::default(),
    };
    let digest = |p: &OpParams| {
        let mut h = std::hash::DefaultHasher::new();
        p.stamp_with(&world, None, None, &mut h);
        h.finish()
    };
    assert_ne!(digest(&rough(0.0, 0.0, 90.0)), digest(&rough(10.0, 0.0, 90.0)), "lead poses every flank");
    assert_ne!(digest(&rough(0.0, 0.0, 90.0)), digest(&rough(0.0, 7.0, 90.0)), "lag is the stamp's too");
    assert_ne!(digest(&rough(0.0, 0.0, 90.0)), digest(&rough(0.0, 0.0, 45.0)), "the cone caps the lean");
    let pocket = OpParams::Pocket3D {
        pass_start: Default::default(),
        links: crate::links::Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(-5.0),
        stepdown: 3.0,
        feed: 800.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::Auto,
        entry: crate::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        rest_rough: false,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: crate::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    assert_ne!(
        digest(&rough(0.0, 0.0, 90.0)),
        digest(&pocket),
        "the same ladder with poses is a different kind - the tag splits them"
    );
    let mut shelled = pocket.clone();
    if let OpParams::Pocket3D { shell, .. } = &mut shelled {
        *shell = true;
    }
    assert_ne!(
        digest(&pocket),
        digest(&shelled),
        "the shell is another XY plan - the stamp must hear it"
    );
    assert_eq!(digest(&rough(0.0, 0.0, 90.0)), digest(&rough(0.0, 0.0, 90.0)));
}
