//! #6030: the NC rapid check has a program station budget, and a floor
//! that the tiles already prove clear does not scan every column.
//! Provenance: the measurements in the review of #5843; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify::nc_rapids and Dexel::rect_top.

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{Dexel, SimOp};
use camcraft_sim::tools::ToolGeom;
use camcraft_sim::verify::{Cutter, StockRapidSection, Warning, simulate_and_check_rapids};

fn flat(radius: f64) -> Cutter {
    Cutter::flat(&ToolGeom {
        radius,
        nose_radius: 0.0,
        flute_len: 25.0,
        shank_radius: radius,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 30.0,
    })
}

fn run(dex: &mut Dexel, moves: &[Move], radius: f64) -> Vec<(usize, Vec<Warning>)> {
    let op = SimOp { moves, radius, ball: false, cone: None, corner: None };
    let section = StockRapidSection { op, cutter: flat(radius), plunge: None, watch_spindle: false, continue_plunge: false };
    match simulate_and_check_rapids(dex, &[section], 0.02, 1e-6) {
        Ok(v) => v,
        Err(e) => panic!("sim: {e}"),
    }
}

/// 200 rapids of 100 mm over a floor cleared to z=10, cell 0.05 mm.
/// The review measured more than 8 minutes. This stays inside 10 seconds
/// and stays clean.
#[test]
fn many_low_rapids_over_a_cleared_floor_finish_inside_the_bound() {
    let mut dex = match Dexel::block(0.0, 0.0, 100.0, 100.0, 30.0, 0.05) {
        Ok(d) => d,
        Err(e) => panic!("block: {e}"),
    };
    dex.fill(10.0);
    let mut moves = Vec::with_capacity(200);
    for i in 0..200 {
        let y = 20.0 + (i % 60) as f64;
        moves.push(Move::new(MoveKind::Rapid, Point3::new(0.0, y, 10.0), Point3::new(100.0, y, 10.0), None));
    }
    let started = std::time::Instant::now();
    let res = run(&mut dex, &moves, 5.0);
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 10, "cleared rapids took {elapsed:?}");
    assert!(res.is_empty(), "a cleared floor is judged clean: {res:?}");
}

/// A row of stock just outside the disc, inside each station's cell
/// window, forces a column scan. Past the program budget the rapid and
/// the one after it say "not judged", never "in stock".
#[test]
fn a_spent_station_budget_names_the_rest_not_judged() {
    let mut dex = match Dexel::block(0.0, 0.0, 2100.0, 20.0, 30.0, 1.0) {
        Ok(d) => d,
        Err(e) => panic!("block: {e}"),
    };
    dex.fill(5.0);
    let wall = 12usize;
    for ix in 0..dex.nx {
        dex.set(ix + wall * dex.nx, 30.0);
    }
    let moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 10.5, 10.0), Point3::new(2000.0, 10.5, 10.0), None),
        Move::new(MoveKind::Rapid, Point3::new(0.0, 10.5, 50.0), Point3::new(10.0, 10.5, 50.0), None),
    ];
    let started = std::time::Instant::now();
    let res = run(&mut dex, &moves, 2.0);
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 10, "budget stop took {elapsed:?}");
    let warns = &res.first().expect("findings").1;
    assert!(warns.iter().any(|w| matches!(w, Warning::RapidNotJudged { at: 0 })), "{warns:?}");
    assert!(warns.iter().any(|w| matches!(w, Warning::RapidNotJudged { at: 1 })), "{warns:?}");
    assert!(
        warns.iter().all(|w| matches!(w, Warning::RapidNotJudged { .. }) && w.to_string().contains("not judged")),
        "{warns:?}"
    );
    assert!(warns.iter().all(|w| w.blocks_post()), "{warns:?}");
}
