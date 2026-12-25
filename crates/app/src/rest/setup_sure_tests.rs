//! Pins of the carried setup grid (#7236, review of #7435): it starts at a
//! bound of the stock read from the stock's shape, never at the carried
//! columns sampled at the cell centres.

use super::{Held, PriorPlan, box_on_lattice, carried_top, stock_state};
use crate::geometry::Point3;
use crate::stock_sim::{Body, CarriedStock, CarryTurn, Dexel, LatticeTurn};

const QUARTER_Z: [[f64; 3]; 3] = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
const SIDE_X: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];

/// A 6 x 3 body of 1 mm cells read at Z2, with one column at Z12: the
/// sampled tops of a stock whose real rib (between two centres) is higher.
fn low_body() -> Held {
    let mut dex = Dexel::block(0.0, 0.0, 6.0, 3.0, 10.0, 1.0).expect("block");
    for k in 0..dex.nx * dex.ny {
        dex.lower(k, 2.0);
    }
    dex.set(7, 12.0);
    Held::Carried(CarriedStock::Column(Body::on_floor(dex, 0.0)))
}

/// Review of #7435 (BLOCKER): the sampled tops read Z12 at most, the
/// stock's own bound says Z20. Every column - the edge and corner columns
/// of a turned, non-square lattice included - starts at the bound.
#[test]
fn a_carried_setup_grid_starts_every_column_at_the_stock_bound() {
    let turn = CarryTurn::from_matrix(QUARTER_Z, [5.0, -2.0, 0.0]).expect("a quarter turn");
    let out = box_on_lattice(low_body(), [&turn].into_iter(), 20.0).expect("a readable carry");
    assert_eq!((out.nx, out.ny), (3, 6), "the quarter turn swaps the lattice");
    for k in 0..out.nx * out.ny {
        assert_eq!(out.top_at(k), 20.0, "column {k} starts at the bound, not at its sampled top");
    }
    for k in [0, out.nx - 1, out.nx * (out.ny - 1), out.nx * out.ny - 1] {
        assert_eq!(out.top_at(k), 20.0, "corner column {k} too");
    }
}

#[test]
fn the_bound_is_carried_through_each_turn() {
    let bound = Some((Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 20.0, 5.0)));
    let none: [&CarryTurn; 0] = [];
    assert_eq!(carried_top(bound, none.into_iter()), Some(5.0), "no turn: the box top");
    let quarter = CarryTurn::from_matrix(QUARTER_Z, [0.0, 0.0, 3.0]).expect("a quarter turn");
    assert_eq!(carried_top(bound, [&quarter].into_iter()), Some(8.0), "a turn about Z keeps the height, plus its shift");
    let side = CarryTurn::from_matrix(SIDE_X, [0.0, 0.0, 0.0]).expect("a side turn");
    assert_eq!(carried_top(bound, [&side].into_iter()), Some(20.0), "a part stood on its side: the old Y span is the new height");
    assert_eq!(carried_top(bound, [&side, &side].into_iter()), Some(0.0), "upside down: the old floor is the new top");
}

#[test]
fn no_bound_is_no_top() {
    let id = CarryTurn::Lattice(LatticeTurn::IDENTITY);
    assert_eq!(carried_top(None, [&id].into_iter()), None);
    let nan = Some((Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 1.0, f64::NAN)));
    assert_eq!(carried_top(nan, [&id].into_iter()), None);
}

/// Review of #7435 (SHOULD-FIX, cost): no cut ahead in the consumer's
/// setup is no grid - nothing is replayed, and the warning stays.
#[test]
fn no_cut_ahead_in_the_setup_reads_no_grid() {
    let plan = PriorPlan {
        source: stock_state::Source::Batch(Box::new(low_body())),
        ahead: Vec::new(),
        carried: vec![(CarryTurn::Lattice(LatticeTurn::IDENTITY), Vec::new())],
        box_xy: None,
        entry_top: Some(20.0),
        carried_grid: None,
    };
    assert!(plan.simulate_setup_sure().is_err());
}
