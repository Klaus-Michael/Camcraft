//! #7882: the operation door of the contour's stated tab positions.

use super::*;
use crate::geo2d::Point2;
use crate::path_picks::PathPick;

fn tabs(at: &[(f64, f64)]) -> PathPicks {
    PathPicks { start: Vec::new(), exit: Vec::new(), tabs: at.iter().map(|&(x, y)| PathPick::xy(Point2::new(x, y))).collect() }
}

fn contour() -> OpParams {
    crate::operation::seed_params(crate::operation::OpType::Contour.ordinal())
}

#[test]
fn a_contour_takes_as_many_positions_as_its_tab_count() {
    let mut p = contour();
    if let OpParams::Contour { tab_count, .. } = &mut p {
        *tab_count = 2;
    }
    assert_eq!(refusal(&p, &tabs(&[(1.0, 0.0), (5.0, 0.0)])), None);
    let why = refusal(&p, &tabs(&[(1.0, 0.0)])).expect("refused");
    assert!(why.contains("the tab count is 2 but 1 tab position(s) are stated"), "{why}");
    assert_eq!(refusal(&p, &tabs(&[])), None);
}

#[test]
fn another_kind_refuses_a_tab_position_by_its_name() {
    let p = crate::operation::seed_params(crate::operation::OpType::Pocket.ordinal());
    let why = refusal(&p, &tabs(&[(1.0, 0.0)])).expect("refused");
    assert!(why.contains("a tab position is taken by the 2D Contour only"), "{why}");
}
