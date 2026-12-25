//! The centre-cutting law on the rotary pass lead (#7479 slice A), on a
//! hand-built posed program over a solid read as everything under Z 10:
//! a lead that plunges into it gives the guard's own path back with a
//! note; a led path the law finds clean is kept as it is.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

const UP: [f64; 3] = [0.0, 0.0, 1.0];

fn mv(kind: MoveKind, from: (f64, f64), to: (f64, f64)) -> Move {
    let p = |(x, z): (f64, f64)| Point3::new(x, 0.0, z);
    Move { axis: Some(UP), ..Move::new(kind, p(from), p(to), Some(500.0)) }
}

/// A cut over the solid's top, reached from above by a rapid.
fn bare() -> Toolpath {
    Toolpath::new(vec![mv(MoveKind::Rapid, (0.0, 30.0), (0.0, 12.0)), mv(MoveKind::Feed, (0.0, 12.0), (10.0, 12.0))])
}

#[test]
fn a_lead_that_plunges_into_solid_keeps_the_guarded_path_with_a_note() {
    let solid = Solid { top: 10.0, footprint: None };
    let mut led = bare();
    led.moves.insert(1, mv(MoveKind::Plunge, (0.0, 12.0), (0.0, 8.0)));
    led.moves[2].from = Point3::new(0.0, 0.0, 8.0);
    let got = centre_cut_kept(led, bare(), (3.0, true), &solid, "Rotary Parallel");
    assert_eq!(got.moves, bare().moves, "the guard's own path, untouched");
    assert!(
        got.notes.iter().any(|n| n.starts_with("Rotary Parallel: no tangential lead is written - the tool is not centre-cutting")),
        "{:?}",
        got.notes
    );
}

#[test]
fn a_led_path_the_law_finds_clean_is_kept() {
    let solid = Solid { top: 10.0, footprint: None };
    let mut led = bare();
    led.notes.push("led".into());
    let got = centre_cut_kept(led.clone(), bare(), (3.0, true), &solid, "Rotary Parallel");
    assert_eq!(got, led);
}
