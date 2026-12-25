//! #7434: control compensation at a negative wall stock keeps acute
//! corners sharp - the mitre is not squared off below 60 degrees, so a
//! corner the control cuts at 0 mm it still cuts on the undersize wall.
//! Provenance: planar geometry (the mitre of two offset edges).

use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::links::Compensation;
use camcraft_motion::machining2d::{contour, Lead, Side};

use super::{lp, params};

/// `region` cut on `side` at 0 and at -0.2: both generate, and at -0.2 a
/// programmed point stands on the mitre tip `tip`.
fn keeps_the_mitre(region: &Region, side: Side, tip: Point2) {
    let mut p = params(side, Lead::Perpendicular { length: 8.0 }, true, Compensation::Control);
    contour(region, &p).expect("the corner is cut at 0");
    p.stock_to_leave = -0.2;
    let t = contour(region, &p).unwrap_or_else(|e| panic!("the corner is cut at -0.2 too: {e}"));
    assert!(!t.comps.is_empty());
    for c in &t.comps {
        let near = c.programmed.iter().any(|m| (m.to.x - tip.x).hypot(m.to.y - tip.y) <= 0.011);
        assert!(near, "the mitre tip {tip:?} is programmed: {:?}", c.programmed.iter().map(|m| (m.to.x, m.to.y)).collect::<Vec<_>>());
    }
}

#[test]
fn a_30_degree_hole_apex_stays_sharp_on_the_undersize_wall() {
    // Apex (20, 74.641): 30 degrees. The hole opens 0.2, so the apex moves
    // 0.2 / sin 15 deg = 0.773 out along its bisector.
    let h = 20.0 / (15f64).to_radians().tan();
    let tri = Region::new(vec![lp(&[(0.0, 0.0), (40.0, 0.0), (20.0, h)])]).unwrap();
    keeps_the_mitre(&tri, Side::Inside, Point2::new(20.0, h + 0.2 / (15f64).to_radians().sin()));
}

#[test]
fn a_40_degree_v_notch_stays_sharp_on_the_undersize_boss() {
    // The notch bottom (30, 29) is 40 degrees (half 20). The boss shrinks
    // 0.2, so the bottom moves 0.2 / sin 20 deg = 0.585 into the boss.
    let half = (4.0f64).atan2(11.0);
    let notch = Region::new(vec![lp(&[(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (34.0, 40.0), (30.0, 29.0), (26.0, 40.0), (0.0, 40.0)])]).unwrap();
    keeps_the_mitre(&notch, Side::Outside, Point2::new(30.0, 29.0 - 0.2 / half.sin()));
}
