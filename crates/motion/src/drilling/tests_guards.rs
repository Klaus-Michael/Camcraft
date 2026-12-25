//! #4799 (#4758): drilling kernel non-finite height and `cross_drill`
//! rapid-clear guards. Pinning tests for audit findings F1 and F5.
//!
//! Provenance: our own direct kernel test fixtures; no vendor material.

use super::tests::drill_tool;
use super::*;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::tools::Tool;
use std::sync::mpsc;
use std::time::Duration;

fn axial_params<'a>(tool: &'a Tool, holes: &'a [Hole], cycle: CycleChoice) -> CycleParams<'a> {
    CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
        clearance_z: 10.0,
        r_z: 5.0,
        hop_z: None,
        bottom_z: None,
        cycle,
        peck: 2.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        tool,
        holes, deep: None,
    }
}

fn cross_params<'a>(tool: &'a Tool, holes: &'a [CrossHole], stock_r: f64, r_d: f64) -> CrossParams<'a> {
    CrossParams {
        clearance_d: 2.0,
        r_d,
        hop_d: None,
        bottom_d: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 500.0,
        plunge_feed: 100.0,
        stock_r,
        stock_z_max: None,
        tool,
        holes,
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
    }
}

/// F1 (#4758): a non-finite `bottom_z` must return `Err` immediately
/// across Peck, Deep, and Auto instead of hanging the peck loop.
#[test]
fn audit_f1_nan_bottom_refuses() {
    for cycle in [CycleChoice::Peck, CycleChoice::Deep, CycleChoice::Auto] {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let tool = drill_tool(10.0);
            let holes = [Hole {
                xy: Point2::new(0.0, 0.0),
                radius: 5.0,
                entry_z: 0.0,
                floor_z: -20.0,
                through: false,
                stepped: false,
            }];
            let mut p = axial_params(&tool, &holes, cycle);
            p.bottom_z = Some(f64::NAN);
            let _ = tx.send(drill(&p));
        });
        let res = rx
            .recv_timeout(Duration::from_millis(500))
            .unwrap_or_else(|_| panic!("{cycle:?}: drill() did not return within 500 ms (hang)"));
        assert!(res.is_err(), "{cycle:?}: non-finite bottom_z must refuse");
    }
}

#[test]
fn non_finite_drill_and_cross_params_refuse() {
    let tool = drill_tool(10.0);
    let holes = [Hole {
        xy: Point2::new(0.0, 0.0),
        radius: 5.0,
        entry_z: 0.0,
        floor_z: -20.0,
        through: false,
        stepped: false,
    }];
    for cycle in [CycleChoice::Drill, CycleChoice::Peck, CycleChoice::Deep, CycleChoice::Auto] {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut p = axial_params(&tool, &holes, cycle);
            p.bottom_z = Some(bad);
            assert!(drill(&p).is_err(), "{cycle:?} bottom_z={bad}");

            let mut p = axial_params(&tool, &holes, cycle);
            p.hop_z = Some(bad);
            assert!(drill(&p).is_err(), "{cycle:?} hop_z={bad}");

            let mut p = axial_params(&tool, &holes, cycle);
            p.peck = bad;
            assert!(drill(&p).is_err(), "{cycle:?} peck={bad}");
        }
    }

    let xholes = [CrossHole {
        origin: Point3::new(15.0, 0.0, 0.0),
        dir: Point3::new(-1.0, 0.0, 0.0),
        radius: 2.0,
        entry_d: 0.0,
        floor_d: -10.0,
        through: false,
    }];
    for cycle in [CycleChoice::Drill, CycleChoice::Peck, CycleChoice::Deep, CycleChoice::Auto] {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut p = cross_params(&tool, &xholes, 15.0, 1.0);
            p.cycle = cycle;
            p.bottom_d = Some(bad);
            assert!(cross_drill(&p).is_err(), "cross {cycle:?} bottom_d={bad}");

            let mut p = cross_params(&tool, &xholes, 15.0, 1.0);
            p.cycle = cycle;
            p.hop_d = Some(bad);
            assert!(cross_drill(&p).is_err(), "cross {cycle:?} hop_d={bad}");

            let mut p = cross_params(&tool, &xholes, 15.0, 1.0);
            p.cycle = cycle;
            p.peck = bad;
            assert!(cross_drill(&p).is_err(), "cross {cycle:?} peck={bad}");
        }
    }
}

/// F5 (#4758): `cross_drill` must refuse an entry rapid that stops
/// inside `stock_r` rather than emitting an unproven rapid as `Ok`.
#[test]
fn audit_f5_entry_rapid_inside_stock_refused() {
    let tool = drill_tool(4.0);
    let holes = [CrossHole {
        origin: Point3::new(15.0, 0.0, 0.0),
        dir: Point3::new(-1.0, 0.0, 0.0),
        radius: 2.0,
        entry_d: 0.0,
        floor_d: -10.0,
        through: false,
    }];
    let p = cross_params(&tool, &holes, 25.0, 1.0);
    let err = cross_drill(&p).expect_err("entry rapid at x=16 inside stock_r=25 must refuse");
    assert!(matches!(err, GenError::At { .. }), "expected located refusal, got {err:?}");

    // An off-centre hole whose drill rim clips stock_r on entry also refuses.
    let off = [CrossHole {
        origin: Point3::new(12.0, 9.0, 0.0),
        dir: Point3::new(-1.0, 0.0, 0.0),
        radius: 2.0,
        entry_d: 0.0,
        floor_d: -5.0,
        through: false,
    }];
    assert!(
        cross_drill(&cross_params(&tool, &off, 15.0, 1.0)).is_err(),
        "off-centre drill rim inside stock_r must refuse"
    );

    // An outward-pointing hole whose entry rapid crosses the spindle also refuses.
    let outward = [CrossHole {
        origin: Point3::new(15.0, 0.0, 0.0),
        dir: Point3::new(1.0, 0.0, 0.0),
        radius: 2.0,
        entry_d: 0.0,
        floor_d: -5.0,
        through: false,
    }];
    assert!(
        cross_drill(&cross_params(&tool, &outward, 15.0, 35.0)).is_err(),
        "entry rapid crossing the spindle must refuse"
    );
}
