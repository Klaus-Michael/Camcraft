//! #8889: each fitted arc has its own check against a "Do not touch" item.
//! Provenance: the input of a review of #8845; plane geometry.

use super::*;
use crate::geo2d::Loop;

/// Two R10 quarter turns in 10 degree chords, with a straight between them.
/// The item stands from r 9.98 to r 11 in the middle of a chord of the first
/// turn: the chord (r 9.96 there) is clear of it, and the arc is not.
#[test]
fn only_the_arc_that_touches_the_item_becomes_its_points() {
    let on = |cy: f64, r: f64, deg: f64| Point2::new(r * deg.to_radians().cos(), cy + r * deg.to_radians().sin());
    let turn = |cy: f64, from: f64| (0..=9).map(move |k| on(cy, 10.0, from + 10.0 * f64::from(k)));
    let poly: Vec<Point2> = turn(0.0, -90.0).chain(turn(20.0, 0.0)).collect();
    let item = Region::new(vec![Loop::new([(9.98, -45.5), (11.0, -45.5), (11.0, -44.5), (9.98, -44.5)].map(|(r, a)| on(0.0, r, a)).to_vec()).unwrap()]).unwrap();
    let walk = fit_arcs_sided(&poly, 0.1, None);
    assert_eq!(walk.iter().filter(|s| matches!(s, Seg::Arc { .. })).count(), 2, "both turns fit: {walk:?}");
    assert!(!segs_clear_of(poly[0], &walk, &item), "the first arc touches the item");

    let out = clear_arcs(&poly, walk, &item).expect("each end is a point of the cut");
    assert!(segs_clear_of(poly[0], &out, &item), "{out:?}");
    let [Seg::Line(points), Seg::Arc { to, .. }] = out.as_slice() else { panic!("points, then one arc: {out:?}") };
    let same = |a: &Point2, b: &Point2| a.x == b.x && a.y == b.y;
    assert!(points.len() == 10 && points.iter().zip(&poly[1..]).all(|(a, b)| same(a, b)), "the first turn and the straight: {points:?}");
    assert!(same(to, &poly[19]), "the second turn: {to:?}");
}
