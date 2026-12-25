//! #6555 (S2): pins of the level read - laziness, the lowered top, and
//! a named reason (the raw top) for each case that cannot be proven.

use super::*;
use crate::geo2d::{Loop, Point2};
use crate::stock_sim::Dexel;
use std::cell::Cell;
use std::rc::Rc;

const TOL: f64 = 1e-6;

/// A program ahead that counts its cuts of the left grid; `nan` puts a
/// cell with no verdict at (3, 3); `fail` refuses the cut.
struct Ahead {
    cuts: Rc<Cell<usize>>,
    z: f64,
    nan: bool,
    fail: bool,
}

impl Ahead {
    fn new(z: f64) -> Self {
        Self { cuts: Rc::new(Cell::new(0)), z, nan: false, fail: false }
    }
}

impl ProgramAhead for Ahead {
    fn left(&self) -> Result<Dexel, String> {
        self.cuts.set(self.cuts.get() + 1);
        if self.fail {
            return Err("a posed op ahead".into());
        }
        let mut g = Dexel::block(0.0, 0.0, 10.0, 10.0, self.z, 0.5).map_err(|e| e.to_string())?;
        if self.nan {
            let k = g.col(Point2::new(3.0, 3.0)).ok_or("no cell")?;
            g.set(k, f64::NAN);
        }
        Ok(g)
    }

    fn sure(&self) -> Result<Dexel, String> {
        Err("not read by the level law".into())
    }
}

fn square(x0: f64, x1: f64) -> Region {
    let pts = vec![Point2::new(x0, x0), Point2::new(x1, x0), Point2::new(x1, x1), Point2::new(x0, x1)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}


#[test]
fn the_level_read_cuts_nothing_while_no_stock_stands_over_the_top() {
    let region = square(2.0, 4.0);
    let a = Ahead::new(4.0);
    let n = a.cuts.clone();
    let mut s = StockAtStart::new(Some(a));
    assert_eq!(s.level_top(None, || Some(9.0), &region, TOL, None), LevelTop::Clear);
    assert_eq!(s.level_top(Some(f64::NAN), || Some(9.0), &region, TOL, None), LevelTop::Clear);
    assert_eq!(s.level_top(Some(9.0), || Some(9.0 + TOL / 2.0), &region, TOL, None), LevelTop::Clear);
    assert_eq!(s.level_top(Some(5.0), || None, &region, TOL, None), LevelTop::Clear);
    assert_eq!(s.level_top(Some(5.0), || Some(f64::NAN), &region, TOL, None), LevelTop::Clear);
    // A doubt does not matter while nothing stands over the Top: no note.
    assert_eq!(s.level_top(Some(9.0), || Some(9.0), &region, TOL, Some(Unproven::TiltedFrame)).note(), None);
    assert_eq!(n.get(), 0, "Top at the raw top: 0 cuts");
}

#[test]
fn a_cut_ahead_lowers_the_level_top_and_the_raw_top_caps_it() {
    let region = square(2.0, 4.0);
    let a = Ahead::new(4.0);
    let n = a.cuts.clone();
    let mut s = StockAtStart::new(Some(a));
    assert_eq!(s.level_top(Some(2.0), || Some(9.0), &region, TOL, None), LevelTop::Read(4.0));
    assert_eq!(s.level_top(Some(2.0), || Some(3.5), &region, TOL, None), LevelTop::Read(3.5));
    assert_eq!(n.get(), 1, "the grid is cut once");
    let mut none = StockAtStart::<Ahead>::new(None);
    assert_eq!(none.level_top(Some(2.0), || Some(9.0), &region, TOL, None), LevelTop::Read(9.0), "nothing ahead: the raw top");
}

#[test]
fn each_case_that_cannot_be_proven_keeps_the_raw_top_with_its_reason() {
    let region = square(2.0, 4.0);
    // A doubt known before the read: the grid is not cut.
    let a = Ahead::new(4.0);
    let n = a.cuts.clone();
    let mut s = StockAtStart::new(Some(a));
    for why in [Unproven::TiltedFrame, Unproven::MeshStockNoCover, Unproven::CarriedDistrusted, Unproven::StockUnreadable("x".into())] {
        let got = s.level_top(Some(2.0), || Some(9.0), &region, TOL, Some(why.clone()));
        assert_eq!(got, LevelTop::Raw(9.0, why));
        assert_eq!(got.top(), Some(9.0));
    }
    assert_eq!(n.get(), 0);
    // A refused cut.
    let mut s = StockAtStart::new(Some(Ahead { fail: true, ..Ahead::new(4.0) }));
    assert!(matches!(s.level_top(Some(2.0), || Some(9.0), &region, TOL, None), LevelTop::Raw(z, Unproven::StockUnreadable(_)) if z == 9.0));
    // A cell with no verdict in the region; a region clear of it reads.
    let mut s = StockAtStart::new(Some(Ahead { nan: true, ..Ahead::new(4.0) }));
    assert_eq!(s.level_top(Some(2.0), || Some(9.0), &region, TOL, None), LevelTop::Raw(9.0, Unproven::IncompleteCover));
    assert_eq!(s.level_top(Some(2.0), || Some(9.0), &square(6.0, 8.0), TOL, None), LevelTop::Read(4.0));
    // A region the grid does not reach has no verdict.
    assert_eq!(s.level_top(Some(2.0), || Some(9.0), &square(40.0, 44.0), TOL, None), LevelTop::Raw(9.0, Unproven::IncompleteCover));
}

#[test]
fn the_note_names_the_reason_and_the_raw_top() {
    let n = LevelTop::Raw(12.5, Unproven::MeshStockNoCover).note().expect("a note");
    assert!(n.starts_with(STOCK_AT_START_NOTE), "{n}");
    assert!(n.contains("mesh") && n.ends_with("Z12.500"), "{n}");
    let n = Unproven::StockUnreadable("Face 1 is posed".into()).note(3.0);
    assert!(n.contains("(Face 1 is posed)"), "{n}");
    assert_eq!(LevelTop::Read(3.0).note(), None);
    assert_eq!(LevelTop::Clear.top(), None);
}
