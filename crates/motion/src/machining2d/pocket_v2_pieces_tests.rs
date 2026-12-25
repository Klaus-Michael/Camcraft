//! #7791: several pockets in one V2 2D Pocket. Each one is cut to its walls
//! from an entry of its own, nothing between them is touched, and a pocket
//! that V2 refuses refuses the operation.
//!
//! Expected values come from the inputs: two round pockets of radius 15 with
//! their centres at X -20 and X 20, a 6 mm tool, one level at Z -2.

use super::tests::{circle, params};
use super::*;
use crate::geo2d::Loop as Ring;
use crate::quality::{QualitySpec, measure, rest_area, stock_for};

fn region(loops: Vec<Vec<Point2>>) -> Region {
    Region::new(loops.into_iter().map(|l| Ring::new(l).expect("loop")).collect()).expect("region")
}

#[test]
fn two_pockets_are_cut_with_one_entry_each_and_nothing_between_them() {
    let p = params(PocketStrategy::Waterline);
    let walls = region(vec![circle(20.0, 15.0), circle(-20.0, 15.0)]);
    let path = pocket_v2(&p, &walls, &CornerRelief::default()).expect("plans");
    for w in path.moves.windows(2) {
        assert_eq!(w[0].to, w[1].from, "the path is one chain");
    }
    // A feed under the top stays in one of the two circles of the tool centre.
    let mut sides = Vec::new();
    for m in path.moves.iter().filter(|m| m.from.z < -1e-9 || m.to.z < -1e-9) {
        for q in [m.from, m.to] {
            let (l, r) = ((q.x + 20.0).hypot(q.y), (q.x - 20.0).hypot(q.y));
            assert!(l.min(r) <= 12.0 + 1e-6, "past the walls at {q:?}");
            sides.push(l < r);
        }
    }
    sides.dedup();
    assert_eq!(sides, vec![true, false], "the left pocket, then the right one");
    let helices = path.moves.iter().filter(|m| m.arc.is_some() && m.to.z < m.from.z - 1e-9).map(|m| m.from.x > 0.0).collect::<Vec<_>>();
    assert!(helices.contains(&true) && helices.contains(&false), "an entry in each pocket");
    // The stock of the test's own: nothing stands in the pockets.
    let spec = QualitySpec::new(6.0);
    let block = region(vec![vec![Point2::new(-40.0, -20.0), Point2::new(40.0, -20.0), Point2::new(40.0, 20.0), Point2::new(-40.0, 20.0)]]);
    let mut stock = stock_for(&block, 0.0, -2.0, 6.0, &spec).expect("stock");
    measure(&path, &mut stock, &spec).expect("cut");
    let inner = walls.offset(-1.5 * spec.cell).expect("inner");
    assert_eq!(rest_area(&stock, &inner, -2.0).expect("rest"), 0.0, "stock left in a pocket");
}

#[test]
fn a_pocket_that_v2_refuses_refuses_the_operation() {
    // The second pocket is narrower than the tool.
    let walls = region(vec![circle(-20.0, 15.0), circle(20.0, 2.0)]);
    let e = pocket_v2(&params(PocketStrategy::Waterline), &walls, &CornerRelief::default()).expect_err("refused").to_string();
    assert!(e.contains("V2 pocket is refused: at Z-2.000") && e.contains("the tool does not fit"), "{e}");
}

#[test]
fn an_island_goes_to_the_pocket_that_it_stands_in() {
    let hole = |x: f64, r: f64| circle(x, r).into_iter().rev().collect::<Vec<_>>();
    // A pocket with an island, a pocket in that island, and a pocket beside them.
    let walls = region(vec![circle(40.0, 10.0), circle(0.0, 25.0), hole(0.0, 18.0), circle(0.0, 12.0), hole(0.0, 3.0)]);
    let got: Vec<(usize, f64)> = pieces::of(&walls).expect("pieces").iter().map(|r| (r.loops().len(), r.area())).collect();
    let disc = |r: f64| region(vec![circle(0.0, r)]).area();
    let want = [(2, disc(25.0) - disc(18.0)), (2, disc(12.0) - disc(3.0)), (1, disc(10.0))];
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(want) {
        assert!(g.0 == w.0 && (g.1 - w.1).abs() < 1e-6, "{got:?}");
    }
}
