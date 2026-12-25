//! Pins of #7281: the plunge acquittal by the program ahead (`super`)
//! beside a wall. A feed descent whose disc is tangent to a wall that it
//! does not cut is acquitted when the earlier operation cleared the floor
//! under it; a descent that bites into the standing columns past the
//! read's limit, or into a floor that no earlier operation cleared, or
//! into a wall on a grid too coarse for the narrow read, keeps its
//! conviction. Our own fixtures: a made-up block on a 0.75 mm lattice,
//! the cell of the #7281 job, and a made-up sheet on a coarse lattice.

use super::*;
use crate::cl::Move;
use crate::geometry::Point3;
use crate::stock_sim::Dexel;

/// The tool radius of the #7281 job (a 12 mm end mill).
const R: f64 = 6.0;
/// The stepdown of the #7281 floor pass.
const STEP: f64 = 0.6;
/// The true wall face of the block fixture (a cell edge).
const FACE: f64 = 30.0;
/// Where the block fixture's standing columns end: the grid holds the
/// wall height one cell past the true face (the #7281 reading).
const STANDING: f64 = 30.75;

/// A rapid over the station `(x, 0)`, then a feed plunge Z 22 -> 10.5.
fn dive_at(x: f64) -> Toolpath {
    let mv = |kind, a: f64, b: f64| Move {
        rotary: None,
        kind,
        from: Point3::new(x, 0.0, a),
        to: Point3::new(x, 0.0, b),
        feed: if kind == MoveKind::Rapid { None } else { Some(80.0) },
        arc: None,
        axis: None,
    };
    Toolpath {
        moves: vec![mv(MoveKind::Rapid, 30.0, 22.0), mv(MoveKind::Plunge, 22.0, 10.5)],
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

/// A block, top Z 20, whose columns right of `standing` (a cell edge)
/// an earlier operation cut to Z 10.127 when `cleared`.
fn block(x0: f64, y0: f64, x1: f64, y1: f64, cell: f64, standing: f64, cleared: bool) -> Dexel {
    let mut d = match Dexel::block(x0, y0, x1, y1, 20.0, cell) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    if cleared {
        for iy in 0..d.ny {
            for ix in 0..d.nx {
                let c = d.center(ix, iy);
                if c.x > standing
                    && let Some(k) = d.col(c)
                {
                    d.lower(k, 10.127);
                }
            }
        }
    }
    d
}

/// A 120 x 80 block on a 0.75 mm lattice. The true wall face is at
/// x = `FACE`; the column right of it (x 30 .. 30.75), whose edge meets
/// the face, keeps the wall height - the reading of the #7281 job's grid
/// beside its island. With `cleared` the floor right of it is cut.
fn walled(cleared: bool) -> Dexel {
    block(-60.0, -40.0, 60.0, 40.0, 0.75, STANDING, cleared)
}

fn named() -> Vec<Warning> {
    vec![Warning::PlungeTooDeep { at: 1, mm: 9.5, limit_mm: STEP }]
}

#[test]
fn a_feed_plunge_tangent_to_a_wall_it_does_not_cut_is_acquitted() {
    // The rim stops 0.01 mm short of the true face (x = 30.01). Every
    // column whose centre lies a half-diagonal inside the rim was cleared
    // to Z 10.127; only the column the grid holds at wall height past the
    // face (x 30 .. 30.75) stands at Z 20, and it is at the rim.
    let mut w = named();
    acquit_plunge_by_prior(&dive_at(FACE + R + 0.01), &Columns::of_grid(&walled(true)), R, 1e-3, &mut w);
    assert!(w.is_empty(), "a tangent plunge over a cleared floor: {w:?}");
}

#[test]
fn a_feed_plunge_that_bites_a_millimetre_into_the_standing_columns_stays_named() {
    // The bite is stated from where the standing columns end (x = 30.75),
    // not from the true face. The read tests column centres, so on this
    // grid it can miss a rim bite of up to a half-diagonal plus half a
    // cell along the x axis (0.53 + 0.375 = 0.905 mm, less the row's
    // y offset of 0.125 mm: the 0.9 mm bite is acquitted). A 1.0 mm bite
    // stays named.
    let mut w = named();
    acquit_plunge_by_prior(&dive_at(STANDING + R - 1.0), &Columns::of_grid(&walled(true)), R, 1e-3, &mut w);
    assert_eq!(w, named(), "the disc cuts 1.0 mm of the standing columns");
}

#[test]
fn a_feed_plunge_beside_the_wall_into_uncut_stock_stays_named() {
    // The same tangent station, but no earlier operation cut the floor.
    let mut w = named();
    acquit_plunge_by_prior(&dive_at(FACE + R + 0.01), &Columns::of_grid(&walled(false)), R, 1e-3, &mut w);
    assert_eq!(w, named(), "the floor under the disc is uncut");
}

#[test]
fn on_a_coarse_sheet_grid_a_plunge_that_bites_the_wall_stays_named() {
    // A 2440 x 1220 sheet with a 6 mm tool: `auto_cell` gives the span
    // term, 2440 / 1023 = 2.385 mm, coarser than an eighth of the radius
    // (0.375 mm). The standing columns end on the cell edge x = 1192.5
    // (500 cells), and the floor right of it is cleared. A plunge whose
    // disc (r 3) bites 2.0 mm into the standing columns cuts real stock:
    // the narrow read (r - cell / sqrt 2 = 1.31 mm) does not reach the
    // standing column, the full-radius read does.
    let (r, cell) = (3.0, 2440.0 / 1023.0);
    let standing = 500.0 * cell;
    let sheet = block(0.0, -610.0, 2440.0, 610.0, cell, standing, true);
    let mut w = named();
    acquit_plunge_by_prior(&dive_at(standing + r - 2.0), &Columns::of_grid(&sheet), r, 1e-3, &mut w);
    assert_eq!(w, named(), "the disc cuts 2.0 mm of the wall on a coarse grid");
}
