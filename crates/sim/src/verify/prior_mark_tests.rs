//! Pins of the mark acquittal by the program ahead (`super`, #7112): a
//! mark into a faced top is measured from that top, and a mark past it,
//! or beside a part of the top that was never faced, still stands. Our
//! own fixtures: made-up blocks on a small lattice.

use super::*;
use crate::cl::MoveKind;
use crate::geometry::Point3;
use crate::stock_sim::Dexel;

/// A 40 x 40 block, top Z 25, faced to Z 24 where `x < faced_to_x`.
fn faced(faced_to_x: f64) -> Dexel {
    let mut d = match Dexel::block(-20.0, -20.0, 20.0, 20.0, 25.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let c = d.center(ix, iy);
            if c.x < faced_to_x
                && let Some(k) = d.col(c)
            {
                d.lower(k, 24.0);
            }
        }
    }
    d
}

/// One feed stroke at `z` from `(x0, 0)` to `(x1, 0)`.
fn stroke(x0: f64, x1: f64, z: f64) -> Toolpath {
    Toolpath {
        moves: vec![Move {
            rotary: None,
            kind: MoveKind::Feed,
            from: Point3::new(x0, 0.0, z),
            to: Point3::new(x1, 0.0, z),
            feed: Some(300.0),
            arc: None,
            axis: None,
        }],
        cycles: Vec::new(),
        notes: Vec::new(),
        comps: Vec::new(),
        threads: Vec::new(),
        probes: Vec::new(),
        breaks: Vec::new(),
        plasma: None,
        skipped: 0,
        lost: Vec::new(),
    }
}

fn judged(path: &Toolpath, grid: &Dexel, budget: f64) -> Vec<Warning> {
    let mut w = vec![Warning::Gouge { at: 0 }];
    acquit_marks_by_prior(path, &Columns::of_grid(grid), 1.0, budget, 0.01, &mut w);
    w
}

#[test]
fn a_mark_of_its_budget_into_a_faced_top_is_acquitted() {
    // 0.25 under the faced top Z 24; 1.25 under the raw top Z 25.
    assert!(judged(&stroke(-10.0, 5.0, 23.75), &faced(20.0), 0.25).is_empty());
}

#[test]
fn a_mark_past_its_budget_under_the_faced_top_still_stands() {
    assert_eq!(judged(&stroke(-10.0, 5.0, 23.5), &faced(20.0), 0.25), vec![Warning::Gouge { at: 0 }]);
}

#[test]
fn a_mark_that_reaches_the_unfaced_top_still_stands() {
    // The stroke ends 0.5 short of the unfaced half: the disc meets Z 25.
    assert_eq!(judged(&stroke(-10.0, -0.5, 23.75), &faced(0.0), 0.25), vec![Warning::Gouge { at: 0 }]);
    // Clear of it by more than the radius and a cell, it is acquitted.
    assert!(judged(&stroke(-10.0, -1.5, 23.75), &faced(0.0), 0.25).is_empty());
}

#[test]
fn other_convictions_and_unreadable_inputs_stand() {
    let grid = faced(20.0);
    let path = stroke(-10.0, 5.0, 23.75);
    let mut w = vec![Warning::RapidInStock { at: 0 }, Warning::Gouge { at: 3 }];
    acquit_marks_by_prior(&path, &Columns::of_grid(&grid), 1.0, 0.25, 0.01, &mut w);
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }, Warning::Gouge { at: 3 }], "a foreign law or a missing move");
    for (r, budget) in [(f64::NAN, 0.25), (0.0, 0.25), (1.0, f64::INFINITY), (1.0, -0.1)] {
        let mut w = vec![Warning::Gouge { at: 0 }];
        acquit_marks_by_prior(&path, &Columns::of_grid(&grid), r, budget, 0.01, &mut w);
        assert_eq!(w, vec![Warning::Gouge { at: 0 }], "radius {r}, budget {budget}");
    }
    let mut posed = path.clone();
    posed.moves[0].axis = Some([0.0, 0.6, 0.8]);
    assert_eq!(judged(&posed, &grid, 0.25), vec![Warning::Gouge { at: 0 }]);
}
