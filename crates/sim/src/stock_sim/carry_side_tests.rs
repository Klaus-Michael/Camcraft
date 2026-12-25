//! The side-on carry's budget fallback: past the exact read's budgets a
//! side-on turn takes the column hull, and that hull holds everything
//! the exact read would hold - the module law's "never smaller".
//! Provenance: our own block and slot fixtures, cut through `simulate`.

use super::super::carried::CarriedStock;
use super::super::cut::SimOp;
use super::*;
use crate::cl::{Move, MoveKind};

pub(super) fn side() -> SideTurn {
    SideTurn::from_matrix(
        [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        [0.0; 3],
    )
    .expect("side turn")
}

pub(super) fn feed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move::new(
        MoveKind::Feed,
        Point3::new(a.0, a.1, a.2),
        Point3::new(b.0, b.1, b.2),
        Some(300.0),
    )
}

/// A 20 x 12 x 10 block with a slot across it, a pocket in one end and a
/// step along its y = 0 face: cut columns, and retained cuts the exact read
/// can still answer. Turned, the slot and pocket are cavities the hull
/// fills; the step opens onto a face, so the hull must show it.
fn machined() -> Body {
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, 0.5).expect("block"),
        0.0,
    ));
    let slot = [feed((-5.0, 6.0, 6.0), (25.0, 6.0, 6.0))];
    let step = [feed((-5.0, 0.0, 5.0), (25.0, 0.0, 5.0))];
    let pocket = [
        feed((3.0, 3.0, 4.0), (3.0, 9.0, 4.0)),
        feed((3.0, 9.0, 4.0), (6.0, 9.0, 4.0)),
    ];
    for moves in [&slot[..], &pocket[..], &step[..]] {
        stock
            .simulate(&[SimOp {
                moves,
                radius: 2.0,
                ball: false,
                cone: None,
                corner: None,
            }])
            .expect("cut");
    }
    stock.into_body().expect("column body")
}

/// The floor of the column holding new point (`x`, `y`).
fn floor_at(b: &Body, x: f64, y: f64) -> f64 {
    let d = &b.dex;
    let (ix, iy) = ((x - d.x0) / d.cell, (y - d.y0) / d.cell);
    assert!(
        ix >= 0.0 && iy >= 0.0 && (ix as usize) < d.nx && (iy as usize) < d.ny,
        "({x}, {y}) is off the lattice"
    );
    b.floor_at(ix as usize + iy as usize * d.nx)
}

#[test]
fn the_column_hull_carries_the_cut_not_the_uncut_block() {
    let body = machined();
    let exact = body
        .exact_side(&side())
        .expect("retained cuts")
        .expect("inside the budgets");
    let hull = body.column_side(&side()).expect("column hull");
    // The step opens onto a face: the hull shows it, the uncut block
    // (2400) would not. The turned slot and pocket are cavities it fills.
    assert!(
        hull.volume() < 2400.0 - 100.0,
        "the hull lost the step: {}",
        hull.volume()
    );
    assert!(
        hull.volume() >= exact.volume(),
        "hull {} under exact {}",
        hull.volume(),
        exact.volume()
    );
    // Clear of the pocket (old x 10.25, old z 9.75 = new y -9.75) the
    // step's face is old y 2; the hull's lands within a cell under it.
    let (e, h) = (
        floor_at(&exact, 10.25, -9.75),
        floor_at(&hull, 10.25, -9.75),
    );
    assert!((e - 2.0).abs() < 1e-6, "exact floor {e}");
    assert!(
        h <= e + 1e-9 && h >= e - 0.5 - 1e-9,
        "hull floor {h} against exact {e}"
    );
}

#[test]
fn past_the_read_budget_a_side_turn_takes_the_column_hull() {
    let body = machined();
    // The same body, its retained cuts repeated past the whole-lattice budget.
    let mut over = body.clone();
    let h = std::sync::Arc::make_mut(over.dex.history.as_mut().expect("retained cuts"));
    let cuts = h.cuts.clone();
    // The turned lattice is 40 x 20 columns, and each cut reaches at most
    // 640 of them through its tiles: 60,000 cuts pass the 10 million pairs.
    while h.cuts.len() <= 60_000 {
        h.cuts.extend(cuts.iter().cloned());
    }
    assert_eq!(
        over.exact_side(&side())
            .expect("retained cuts")
            .err()
            .as_deref(),
        Some(READ_BUDGET)
    );
    let carried = over
        .carry_side(&side())
        .expect("the column hull, not a refusal");
    let hull = body.column_side(&side()).expect("column hull");
    assert_eq!(carried.dex.nx, hull.dex.nx);
    assert_eq!(carried.dex.ny, hull.dex.ny);
    assert!(
        (carried.volume() - hull.volume()).abs() < 1e-9,
        "{} against {}",
        carried.volume(),
        hull.volume()
    );
}

#[test]
fn past_the_read_budget_a_turned_body_cuts_its_columns() {
    // Turned exactly, then one program whose sweeps pass the whole-lattice
    // budget (each skim reaches 640 of the 40 x 20 columns through its
    // tiles: 40,000 of them pass 10 million pairs): the columns take the
    // cut instead of the read refusing the program.
    let turned = machined()
        .exact_side(&side())
        .expect("retained cuts")
        .expect("inside the budgets");
    // What the fallback cuts: the columns the read wrote, which fill the
    // turned slot and pocket (cavities) as the turn's hull does.
    let mut columns = turned.clone();
    std::sync::Arc::make_mut(columns.dex.history.as_mut().expect("retained cuts")).active = false;
    let before = columns.volume();
    let mut stock = CarriedStock::Column(turned);
    // A 4 wide skim 1 deep across the turned top (new z 12).
    let moves = vec![feed((-5.0, -5.0, 11.0), (25.0, -5.0, 11.0)); 40_000];
    stock
        .simulate(&[SimOp {
            moves: &moves,
            radius: 2.0,
            ball: false,
            cone: None,
            corner: None,
        }])
        .expect("the columns take the cut");
    let after = stock.into_body().expect("column body");
    assert!(
        !after.dex.history.as_ref().is_some_and(|h| h.active),
        "the history is still read exactly"
    );
    assert!(
        after.volume() < before - 60.0,
        "the skim is lost: {before} -> {}",
        after.volume()
    );
    // Under the skim's middle the top is down from 12 to 11.
    let d = &after.dex;
    let k = ((10.25 - d.x0) / d.cell) as usize + ((-5.25 - d.y0) / d.cell) as usize * d.nx;
    assert!((d.top_at(k) - 11.0).abs() < 1e-6, "top under the skim {}", d.top_at(k));
}

/// The turn back from `side`: the old y onto the tool axis again.
fn back() -> SideTurn {
    SideTurn::from_matrix(
        [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]],
        [0.0; 3],
    )
    .expect("turn back")
}

fn cut_with(stock: &mut CarriedStock, moves: &[Move], radius: f64, ball: bool, cone: Option<f64>) {
    stock
        .simulate(&[SimOp {
            moves,
            radius,
            ball,
            cone,
            corner: None,
        }])
        .expect("cut");
}

#[test]
fn the_broad_phase_reads_what_every_cut_reads() {
    // Every reach rule on the machined block: straight moves, an XY arc,
    // an XZ arc, a ball and a cone. Turned side-on, each column the read
    // wrote (each column testing only its tile's cuts) is the column read
    // against every cut.
    let mut stock = CarriedStock::Column(machined());
    let xy = feed((16.0, 4.0, 7.0), (12.0, 8.0, 7.0)).with_arc(crate::geo2d::Point2::new(16.0, 8.0), false);
    // A quarter of a vertical circle, down from z 9 to z 7 (a vertical
    // arc never passes a z extreme inside its sweep).
    let xz = feed((14.0, 2.0, 9.0), (16.0, 2.0, 7.0)).with_arc_in(
        crate::geo2d::Point2::new(16.0, 9.0),
        false,
        crate::cl::ArcPlane::Xz,
    );
    cut_with(&mut stock, &[xy, xz], 1.0, false, None);
    cut_with(&mut stock, &[feed((15.0, 10.0, 8.0), (19.0, 10.0, 6.0))], 1.5, true, None);
    cut_with(&mut stock, &[feed((2.0, 10.0, 10.5), (2.0, 10.0, 7.0))], 1.0, false, Some(0.6));
    let body = stock.into_body().expect("column body");
    let exact = body
        .exact_side(&side())
        .expect("retained cuts")
        .expect("inside the budgets");
    let h = exact.dex.history.as_ref().expect("retained cuts");
    let d = &exact.dex;
    let mut culled = 0;
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let (x, y) = (d.x0 + (ix as f64 + 0.5) * d.cell, d.y0 + (iy as f64 + 0.5) * d.cell);
            culled += h
                .cuts
                .iter()
                .filter(|c| {
                    let b = c.reach();
                    x < b[0] || x > b[1] || y < b[2] || y > b[3]
                })
                .count();
            let all = h.spans_among(x, y, None).expect("every cut");
            let k = ix + iy * d.nx;
            match (all.first(), all.last()) {
                (Some(f), Some(t)) => {
                    assert_eq!(exact.floor_at(k), f.0, "floor at ({x}, {y})");
                    assert_eq!(d.top_at(k), t.1, "top at ({x}, {y})");
                }
                _ => assert!(exact.empty_at(k), "({x}, {y}) is air against every cut"),
            }
        }
    }
    assert!(culled > 0, "no cut was ever skipped: the broad phase was not tested");
}

#[test]
fn past_the_read_budget_the_hull_keeps_the_cuts_for_the_turn_back() {
    // A 20 x 12 x 10 block on a 0.1 lattice: 800 passes along X beside
    // one edge, 2 to 3.9 high, then a 2 mm drill at (10, 6) to z 3.
    // Turned side-on, each pass reaches up the new lattice through 70 to
    // 90 of its 100 rows, across all 200 columns: past ten million
    // pairs, so the turn takes the column hull, which fills the hole (it
    // runs across the new tool axis). The hull keeps the cuts, unread, and
    // a cut made in its own setup joins them. Turned back, each pass
    // reaches only the rows beside its edge: the read is exact, the hole
    // is open to its floor and the side hole is a cavity again.
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, 0.1).expect("block"),
        0.0,
    ));
    let passes: Vec<Move> = (0..800)
        .map(|i| {
            let z = 2.0 + f64::from(i % 20) * 0.1;
            feed((-5.0, 1.0, z), (25.0, 1.0, z))
        })
        .collect();
    cut_with(&mut stock, &passes, 1.0, false, None);
    let drill = Move::new(
        MoveKind::Plunge,
        Point3::new(10.0, 6.0, 12.0),
        Point3::new(10.0, 6.0, 3.0),
        Some(100.0),
    );
    cut_with(&mut stock, &[drill], 1.0, false, None);
    let body = stock.into_body().expect("column body");
    assert_eq!(
        body.exact_side(&side())
            .expect("retained cuts")
            .err()
            .as_deref(),
        Some(READ_BUDGET)
    );
    let hull = body.carry_side(&side()).expect("the column hull");
    let kept = hull.dex.history.as_ref().expect("the hull keeps the cuts");
    assert!(!kept.active, "the hull's cuts wait for the next turn");
    assert_eq!(kept.cuts.len(), body.dex.history.as_ref().expect("retained cuts").cuts.len());
    // A 2 mm drill into the face the turn put up, at the old (15, z 5),
    // 4 deep: the columns take it and so do the kept cuts.
    let mut stock = CarriedStock::Column(hull);
    let side_drill = Move::new(
        MoveKind::Plunge,
        Point3::new(15.0, -5.0, 14.0),
        Point3::new(15.0, -5.0, 8.0),
        Some(100.0),
    );
    cut_with(&mut stock, &[side_drill], 1.0, false, None);
    let back = stock
        .into_body()
        .expect("column body")
        .carry_side(&back())
        .expect("turned back");
    assert!(back.dex.history.as_ref().is_some_and(|h| h.active), "read exactly");
    let d = &back.dex;
    let k = ((10.05 - d.x0) / d.cell) as usize + ((6.05 - d.y0) / d.cell) as usize * d.nx;
    assert!((d.top_at(k) - 3.0).abs() < 1e-6, "top in the hole {}", d.top_at(k));
    // The side hole crosses the column at (15, 10) from z 4 to z 6.
    let k = ((15.05 - d.x0) / d.cell) as usize + ((10.05 - d.y0) / d.cell) as usize * d.nx;
    let spans = back.material_spans_at(k).expect("exact spans");
    assert!(
        spans.len() == 2 && (spans[0].1 - 4.0).abs() < 0.01 && (spans[1].0 - 6.0).abs() < 0.01,
        "the side hole at (15, 10): {spans:?}"
    );
}

#[test]
fn a_hole_across_the_turn_comes_back_past_the_old_budget() {
    // A 20 x 12 x 10 block on a 0.1 lattice: 600 face passes over its top,
    // then a 2 mm drill at (10, 6) to z 3. Turned side-on, the read has
    // 200 x 100 columns: every column against every cut is over ten
    // million, and the column hull filled the hole, which runs across the
    // new tool axis. Each column reading only its tile's cuts, the read
    // stays exact and the cuts ride on: turned back, the hole is open to
    // its floor.
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(0.0, 0.0, 20.0, 12.0, 10.0, 0.1).expect("block"),
        0.0,
    ));
    let passes: Vec<Move> = (0..600)
        .map(|i| {
            let y = f64::from(i % 60) * 0.2;
            feed((-5.0, y, 9.9), (25.0, y, 9.9))
        })
        .collect();
    cut_with(&mut stock, &passes, 1.0, false, None);
    let drill = Move::new(
        MoveKind::Plunge,
        Point3::new(10.0, 6.0, 12.0),
        Point3::new(10.0, 6.0, 3.0),
        Some(100.0),
    );
    cut_with(&mut stock, &[drill], 1.0, false, None);
    let body = stock.into_body().expect("column body");
    let cuts = body.dex.history.as_ref().expect("retained cuts").cuts.len();
    let turned = body
        .exact_side(&side())
        .expect("retained cuts")
        .expect("inside the budget");
    assert!(
        turned.dex.nx * turned.dex.ny * (cuts + 1) > 10_000_000,
        "{} x {} columns and {cuts} cuts were inside the old budget",
        turned.dex.nx,
        turned.dex.ny
    );
    let back = turned.carry_side(&back()).expect("turned back");
    let d = &back.dex;
    let k = ((10.05 - d.x0) / d.cell) as usize + ((6.05 - d.y0) / d.cell) as usize * d.nx;
    assert!((d.top_at(k) - 3.0).abs() < 1e-6, "the hole stands at {}", d.top_at(k));
}
