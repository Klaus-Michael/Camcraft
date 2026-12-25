//! #7798: the step law of the V2 2D Adaptive and the refusals that need no
//! path. The toolpath laws are in the app
//! (`view_prefs/planner_compare_adaptive.rs`).

use super::*;
use crate::geo2d::{Loop as Ring, Point2};
use crate::links::Links;
use crate::machining2d::PocketStrategy;

fn params() -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: 0.3,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

#[test]
fn the_spiral_step_holds_the_contact_angle_of_the_load_on_the_first_turn() {
    for (d, load, helix) in [(6.0, 0.3, 1.5), (6.0, 0.1, 3.0), (8.0, 0.5, 3.0), (6.0, 0.4, 0.5)] {
        let step = spiral_step(d, load, helix);
        assert!(step > 0.0 && step <= load * d, "{step}");
        // The contact angle of a tool at `helix + step` in stock from `helix + r`.
        let (r, x) = (0.5 * d, helix + step);
        let cos = ((helix + r).powi(2) - x * x - r * r) / (2.0 * x * r);
        assert!(cos >= 1.0 - 2.0 * load - 1e-9, "D{d} load {load} helix {helix}: cos {cos}");
    }
    assert!((spiral_step(6.0, 0.3, 1.5) - 0.862).abs() < 1e-3);
}

#[test]
fn the_trochoidal_method_and_walls_that_the_spiral_does_not_plan_are_refused_by_name() {
    let circle = |x: f64, r: f64| {
        let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(x + r * a.cos(), r * a.sin())).collect();
        Ring::new(pts).expect("loop")
    };
    let refusal = |method: AdaptiveMethod, loops: Vec<Ring>| {
        let walls = Region::new(loops).expect("region");
        match adaptive_v2(&params(), method, &walls, &CornerRelief::default()) {
            Ok(path) => panic!("refused by name, got {} moves", path.moves.len()),
            Err(e) => e.to_string(),
        }
    };
    let troch = refusal(AdaptiveMethod::Trochoidal, vec![circle(0.0, 15.0)]);
    assert!(troch.contains("V2 adaptive does not plan the Trochoidal method yet"), "{troch}");
    let two = refusal(AdaptiveMethod::Spiral, vec![circle(-20.0, 15.0), circle(20.0, 15.0)]);
    assert!(two.contains("plans one pocket outline at a time"), "{two}");
    let island = refusal(AdaptiveMethod::Spiral, vec![circle(0.0, 15.0), circle(0.0, 4.0)]);
    assert!(island.contains("does not plan islands yet"), "{island}");
}

/// #7894 review: above the bound the plan is made again at a smaller step,
/// at most `STEP_TRIES` times, then refused with the last judgement; a
/// later step that holds the load is the one returned.
#[test]
fn a_load_above_the_bound_is_planned_again_smaller_then_refused() {
    let mut steps = Vec::new();
    let e = hold_load(
        1.0,
        |s| {
            steps.push(s);
            Ok(s)
        },
        |s| Err(GenError::Invalid(format!("over at {s}"))),
    )
    .expect_err("refused");
    assert_eq!(steps.len(), STEP_TRIES, "{steps:?}");
    for (k, s) in steps.iter().enumerate() {
        assert!((s - STEP_SHRINK.powi(k as i32)).abs() < 1e-12, "{steps:?}");
    }
    assert!(e.to_string().contains(&format!("over at {}", steps[STEP_TRIES - 1])), "the last judgement: {e}");
    let (planned, step) = hold_load(1.0, Ok, |s| if *s > 0.7 { Err(GenError::Invalid("over".into())) } else { Ok(()) }).expect("held");
    assert!((step - STEP_SHRINK * STEP_SHRINK).abs() < 1e-12 && planned == step, "{step}");
}

/// #7894 review: the load refusal names the load and where it is.
#[test]
fn an_overload_is_refused_with_its_load_and_place() {
    let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(15.0 * a.cos(), 15.0 * a.sin())).collect();
    let walls = Region::new(vec![Ring::new(pts).expect("loop")]).expect("region");
    let at = |x: f64| crate::geometry::Point3::new(x, 0.0, -2.0);
    let slot = crate::cl::Move { kind: crate::cl::MoveKind::Feed, from: at(-8.0), to: at(8.0), feed: Some(600.0), arc: None, axis: None, rotary: None };
    let path = Toolpath { moves: vec![slot], ..Toolpath::default() };
    let e = check_load(&params(), &walls, &path).expect_err("a full-width slot").to_string();
    assert!(e.contains("V2 adaptive is refused: the moves load the tool to") && e.contains("above the optimal load 30.0 %"), "{e}");
    assert!(e.contains(" Z-2.000,"), "the place: {e}");
}
