//! A face mill's plunge over a well the program ahead cut: not into
//! solid while its disc stands over the well, or off a lattice that
//! holds the whole stock; with its rim over the well's wall, with no
//! stock known, or off a lattice that may not hold it all, refused.

use std::cell::Cell;

use super::super::feed::subtract_upright;
use super::super::level_ctx::{LevelCtx, plunge_from_top};
use super::super::params::{Entry3D, Pocket3DParams};
use crate::approach::CENTER_CUT_REFUSAL;
use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::machining2d::PocketStrategy;
use crate::stock_sim::{Backend, Columns, Stock};

/// A 40 x 40 block 20 tall with a well cut to Z2 over x, y 10..30, and
/// a slot cut to Z2 out through its -X side over y 13..27.
fn well() -> Stock {
    let mut st = Stock::block(Backend::Column, 0.0, 0.0, 40.0, 40.0, 20.0, 0.5).expect("block");
    let paths: [&[(f64, f64)]; 3] = [
        &[(15.0, 15.0), (25.0, 15.0), (25.0, 25.0), (15.0, 25.0), (15.0, 15.0), (25.0, 20.0)],
        &[(-3.0, 18.0), (10.0, 18.0)],
        &[(-3.0, 22.0), (10.0, 22.0)],
    ];
    for pts in paths {
        let feeds: Vec<Move> = pts
            .windows(2)
            .map(|w| Move::new(MoveKind::Feed, Point3::new(w[0].0, w[0].1, 2.0), Point3::new(w[1].0, w[1].1, 2.0), Some(500.0)))
            .collect();
        subtract_upright(&mut st, &feeds, 5.0, 0.0).expect("cut");
    }
    st
}

fn refused(rest: Option<&Columns>, whole: bool, at: Point2) -> bool {
    let mut p = Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 10.0,
        stepover: 5.0,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        top_z: 20.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 0.5,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        links: crate::links::Links::ROUGH3D,
    };
    p.links.approach.center_cutting = false;
    p.validate().expect("valid params");
    let cen = Region::new(vec![
        crate::geo2d::Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(40.0, 0.0),
            Point2::new(40.0, 40.0),
            Point2::new(0.0, 40.0),
        ])
        .expect("loop"),
    ])
    .expect("region");
    let lvl = LevelCtx {
        cen: &cen,
        passes: &[],
        z: 5.0,
        hop_z: 25.0,
        p: &p,
        field: None,
        rest,
        rest_whole: whole,
        now: None,
        tz: 25.0,
        kept: false,
        settle: Cell::new(0.0),
        arcs: None,
        feed_scales: &[],
        active_feed_scale: Cell::new(1.0),
    };
    let mut b = PathBuilder::new(Point3::new(at.x, at.y, 25.0));
    plunge_from_top(&mut b, &lvl, at, 300.0);
    b.notes().iter().any(|n| n.starts_with(CENTER_CUT_REFUSAL))
}

#[test]
fn a_rest_plunge_over_a_cleared_well_is_not_into_solid() {
    let st = well();
    let cols = st.columns().expect("columns");
    // The core over the well's middle stands over columns cut to Z2.
    assert!(!refused(Some(&cols), false, Point2::new(20.0, 20.0)), "refused over the cleared well");
    // Riding the well's wall (y 30): the disc grazes the block standing to Z20.
    assert!(!refused(Some(&cols), false, Point2::new(20.0, 25.0)), "refused riding the wall");
    // A millimetre over it the rim is in the block: a face mill's inserts
    // may not plunge into metal, though its uncut core stands clear.
    assert!(refused(Some(&cols), true, Point2::new(20.0, 26.0)), "plunged its rim into the block");
    // With no stock known the law is as it was: the level's top, solid.
    assert!(refused(None, true, Point2::new(20.0, 20.0)), "no stock, yet not refused");
    // In the slot every column on the lattice is cut and the core hangs
    // off the lattice: air where the lattice holds the whole stock, not
    // proved where it may hold only the footprint.
    assert!(refused(Some(&cols), false, Point2::new(2.0, 20.0)), "plunged off a footprint lattice");
    assert!(!refused(Some(&cols), true, Point2::new(2.0, 20.0)), "refused off the whole stock's lattice");
    assert!(!refused(Some(&cols), true, Point2::new(-10.0, 20.0)), "refused wholly off the whole stock's lattice");
}

