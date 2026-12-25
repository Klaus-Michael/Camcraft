//! #2846: a cut past a wall that is narrower than one lattice cell holds
//! no column centre beyond the #299 slack, so the column verdict reads it
//! clean. `refine_walls` judges each clean column whose cell holds a wall
//! again on a finer lattice with the moves that cut it. The laws pinned: a
//! 0.05 mm overcut with its centres in the slack, or with no centre at
//! all, is 0 cells on the coarse lattice and a gouge after the
//! refinement, at the wall's full depth; a tool that finishes the wall
//! within tolerance stays clean; a gouge the coarse verdict already found
//! is not counted twice; an empty program refines nothing.
//! Provenance: our own tests of `stock_sim::wall_refine`; nothing from
//! vendor binaries or output.
//!
//! Gate map: covers camcraft_sim::stock_sim (deviate, wall_slack,
//! wall_refine).

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{cube, Point3, Triangle};
use camcraft_sim::stock_sim::{deviate, refine_walls, simulate, Deviation, Dexel, SimOp, DEV_TOL, WALL_REFINE_REFUSAL};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn feed(from: Point3, to: Point3) -> Move {
    Move { rotary: None, kind: MoveKind::Feed, from, to, feed: Some(500.0), arc: None, axis: None }
}

/// The stock: x/y -10..10 on 0.625 mm cells (the bore's lattice), centres
/// at -10 + 0.625 (i + 0.5): one column line stands at x 0.3125.
const CELL: f64 = 0.625;
const COL_X: f64 = 0.3125;
const FLOOR: f64 = 5.0;
const WALL_TOP: f64 = 20.0;
const R: f64 = 3.0;

/// A riser from `wall_x` to x 10 standing to z 20 on a floor at z 5.
fn part(wall_x: f64) -> Vec<Triangle> {
    let mut f = cube(p(wall_x, -10.0, 0.0), p(10.0, 10.0, WALL_TOP)).facets.to_vec();
    f.extend(cube(p(-10.0, -10.0, 0.0), p(10.0, 10.0, FLOOR)).facets.iter().copied());
    f
}

/// A flat end mill run along Y on the floor, its edge at `edge_x`: the
/// coarse verdict, and the same verdict after the refinement with the
/// count it convicted.
fn judged(edge_x: f64, facets: &[Triangle]) -> (Deviation, Deviation, usize) {
    let x = edge_x - R;
    let moves = [feed(p(x, -12.0, FLOOR), p(x, 12.0, FLOOR))];
    let ops = [SimOp { moves: &moves, radius: R, ball: false, cone: None, corner: None }];
    let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 25.0, CELL).expect("test block");
    simulate(&mut dex, &ops).expect("program runs");
    let coarse = deviate(&dex, facets, DEV_TOL).expect("verdict");
    let mut fine = coarse.clone();
    let n = refine_walls(&mut fine, &dex, facets, &ops).expect("refinement");
    (coarse, fine, n)
}

#[test]
fn an_overcut_narrower_than_a_cell_is_a_gouge_after_the_refinement() {
    // The wall 8 um short of the column line (the bore's ring centres
    // stood 7-9 um inside the wall), the tool's edge 0.05 mm past it.
    let wall = COL_X - 0.008;
    let facets = part(wall);
    let (coarse, fine, n) = judged(wall + 0.05, &facets);
    assert_eq!(coarse.gouge_cells, 0, "the coarse lattice sees no centre past the slack: {:?}", coarse.max_gouge);
    assert!(n > 0 && fine.gouge_cells == n, "the refinement convicts the wall columns: {n}, {}", fine.gouge_cells);
    assert!((fine.max_gouge - (WALL_TOP - FLOOR)).abs() < 1e-6, "charged the wall's depth: {}", fine.max_gouge);
    let at = fine.max_gouge_at.expect("located");
    assert!(at.x > wall + DEV_TOL && at.x < wall + 0.05, "located in the overcut band: {at:?}");
    assert!(fine.gouge_volume > 0.0, "{}", fine.gouge_volume);
}

#[test]
fn an_overcut_between_two_centres_is_a_gouge_after_the_refinement() {
    // The band holds no centre at all: the wall 0.1 mm past the column
    // line (the centre stands in the cut air), and 0.1 mm short of it
    // (the centre stands in the uncut solid).
    for wall in [COL_X + 0.1, COL_X - 0.1] {
        let facets = part(wall);
        let (coarse, fine, n) = judged(wall + 0.05, &facets);
        assert_eq!(coarse.gouge_cells, 0, "wall {wall}: no centre in the band: {:?}", coarse.max_gouge_at);
        assert!(n > 0 && fine.gouge_cells == n, "wall {wall}: the refinement convicts: {n}, {}", fine.gouge_cells);
        let at = fine.max_gouge_at.expect("located");
        assert!(at.x > wall + DEV_TOL && at.x < wall + 0.05, "wall {wall}: located in the band: {at:?}");
    }
}

/// A riser from `wall_x` to x 10, z 0..20, with no floor: the columns
/// beside it stand in air (a through bore's ring).
fn riser(wall_x: f64) -> Vec<Triangle> {
    cube(p(wall_x, -10.0, 0.0), p(10.0, 10.0, WALL_TOP)).facets.to_vec()
}

#[test]
fn an_overcut_in_a_cell_whose_centre_is_air_is_a_gouge_after_the_refinement() {
    // The wall 0.2 mm past the column line at x 0.3125, no floor: that
    // centre is air (unjudged), the next one (x 0.9375) is uncut solid,
    // and the whole 0.05 mm band lies in the air-centred cell.
    let wall = COL_X + 0.2;
    let facets = riser(wall);
    let (coarse, fine, n) = judged(wall + 0.05, &facets);
    assert_eq!(coarse.gouge_cells, 0, "no judged centre in the band: {:?}", coarse.max_gouge_at);
    assert!(n > 0 && fine.gouge_cells == n, "the refinement convicts the air-centred cells: {n}, {}", fine.gouge_cells);
    let at = fine.max_gouge_at.expect("located");
    assert!(at.x > wall + DEV_TOL && at.x < wall + 0.05, "located in the band: {at:?}");
    // The same wall finished at nominal stays clean.
    let (_, nominal, m) = judged(wall, &facets);
    assert_eq!((nominal.gouge_cells, m), (0, 0), "{:?}", nominal.max_gouge_at);
}

#[test]
fn a_tool_that_finishes_the_wall_within_tolerance_stays_clean() {
    // The same wall, the tool's edge 5 um past it: inside the slack.
    for (wall, edge) in [COL_X - 0.008, COL_X + 0.1, COL_X - 0.1]
        .into_iter()
        .flat_map(|w| [(w, w), (w, w + 0.005)])
    {
        let facets = part(wall);
        let (coarse, fine, n) = judged(edge, &facets);
        assert_eq!((coarse.gouge_cells, fine.gouge_cells, n), (0, 0, 0), "edge {edge}: {:?}", fine.max_gouge_at);
        assert_eq!(coarse, fine, "nothing changed");
    }
}

#[test]
fn a_gouge_the_coarse_verdict_found_is_not_counted_twice() {
    // 1 mm into the wall: the coarse verdict convicts on its own.
    let wall = COL_X - 0.008;
    let facets = part(wall);
    let (coarse, fine, _) = judged(wall + 1.0, &facets);
    assert!(coarse.gouge_cells > 0, "the coarse verdict sees a deep cut");
    // Only clean columns are read again: the wall's own column line,
    // never the convicted ones.
    assert!(fine.gouge_cells >= coarse.gouge_cells);
    assert!(fine.gouge_cells <= coarse.gouge_cells + coarse.cells_y, "{} vs {}", fine.gouge_cells, coarse.gouge_cells);
}

#[test]
fn a_program_past_the_budget_is_refused_by_name() {
    // 20 000 passes along the wall: 32 x 32 sub-cells for each of the
    // wall cells each pass reaches is past the work budget.
    let wall = COL_X - 0.008;
    let facets = part(wall);
    let x = wall + 0.05 - R;
    let one = feed(p(x, -12.0, FLOOR), p(x, 12.0, FLOOR));
    let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 25.0, CELL).expect("test block");
    let first = [one];
    simulate(&mut dex, &[SimOp { moves: &first, radius: R, ball: false, cone: None, corner: None }]).expect("runs");
    let moves = vec![one; 20_000];
    let ops = [SimOp { moves: &moves, radius: R, ball: false, cone: None, corner: None }];
    let mut d = deviate(&dex, &facets, DEV_TOL).expect("verdict");
    let err = refine_walls(&mut d, &dex, &facets, &ops).expect_err("past the budget");
    assert!(err.to_string().contains(WALL_REFINE_REFUSAL), "{err}");
}

#[test]
fn a_budget_refusal_keeps_the_coarse_gouges() {
    // #7583 review: the refusal never drops the verdict it was given. A
    // cut 0.8 mm into the wall convicts columns on the coarse lattice;
    // 20 000 such passes are past the budget, and the gouges stay.
    let wall = COL_X - 0.008;
    let facets = part(wall);
    let x = wall + 0.8 - R;
    let one = feed(p(x, -12.0, FLOOR), p(x, 12.0, FLOOR));
    let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 25.0, CELL).expect("test block");
    let first = [one];
    simulate(&mut dex, &[SimOp { moves: &first, radius: R, ball: false, cone: None, corner: None }]).expect("runs");
    let moves = vec![one; 20_000];
    let ops = [SimOp { moves: &moves, radius: R, ball: false, cone: None, corner: None }];
    let mut d = deviate(&dex, &facets, DEV_TOL).expect("verdict");
    assert!(d.gouge_cells > 0, "the coarse lattice convicts a 0.8 mm overcut");
    let before = d.clone();
    let err = refine_walls(&mut d, &dex, &facets, &ops).expect_err("past the budget");
    assert!(err.to_string().contains(WALL_REFINE_REFUSAL), "{err}");
    assert_eq!(d, before, "the refusal keeps the column verdict whole");
}

#[test]
fn an_empty_program_refines_nothing() {
    let facets = part(COL_X - 0.008);
    let dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 25.0, CELL).expect("test block");
    let mut d = deviate(&dex, &facets, DEV_TOL).expect("verdict");
    let before = d.clone();
    assert_eq!(refine_walls(&mut d, &dex, &facets, &[]).expect("refinement"), 0);
    assert_eq!(d, before);
}
