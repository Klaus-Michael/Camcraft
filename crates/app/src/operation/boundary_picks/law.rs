//! Pins of the boundary-pick law: run grouping and the shape summary.
//!
//! Provenance: our own design notes, moved out of `boundary_picks.rs`.

use super::*;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

#[test]
fn runs_join_end_to_end_in_either_direction() {
    let a = vec![p(0.0, 0.0), p(10.0, 0.0)];
    let b = vec![p(10.0, 10.0), p(10.0, 0.0)];
    let c = vec![p(0.0, 10.0), p(0.0, 0.0)];
    let mut one = group_runs(vec![a, b, c]);
    assert_eq!(one.len(), 1, "one chain");
    let j = one.pop().expect("one chain");
    assert_eq!(j.len(), 4);
    assert_eq!(qkey(&j[0]), qkey(&p(0.0, 10.0)));
    assert_eq!(qkey(&j[3]), qkey(&p(10.0, 10.0)));
    let far = vec![p(50.0, 50.0), p(60.0, 50.0)];
    assert_eq!(group_runs(vec![vec![p(0.0, 0.0), p(1.0, 0.0)], far]).len(), 2, "two separate runs");
    assert!(group_runs(Vec::new()).is_empty());
}

#[test]
fn the_summary_names_the_shape() {
    assert_eq!(PickShape::Open { picks: 3, chain: Vec::new() }.summary(), "3 edges, open chain");
    assert_eq!(PickShape::Chains { picks: 2, chains: vec![Vec::new(), Vec::new()] }.summary(), "2 edges, 2 open chains");
    assert_eq!(PickShape::Closed { picks: 1, faces: 1, rings: 1 }.summary(), "1 face loop, closed");
    assert_eq!(PickShape::Closed { picks: 4, faces: 0, rings: 1 }.summary(), "4 edges, closed");
}
