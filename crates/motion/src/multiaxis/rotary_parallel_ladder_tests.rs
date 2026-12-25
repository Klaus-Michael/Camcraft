//! The level loop of Rotary Parallel's stepdown (#7472): a level that
//! cuts nothing is dropped and named, and the others keep their order,
//! their floors and the floor of the level above. On Rotary Parallel a
//! level meets no stock only where the plan's lowest station and its
//! lowest chord straddle a floor (one chord budget wide), so the loop is
//! pinned here, on levels cut by a stand-in.
//!
//! Provenance: our own fixtures.

use super::*;

fn feed() -> Vec<Move> {
    vec![Move::new(MoveKind::Feed, Point3::ZERO, Point3::new(1.0, 0.0, 0.0), Some(100.0))]
}

#[test]
fn a_level_that_meets_no_stock_is_dropped_and_named() {
    let floors = [Some(7.0), Some(6.0), None];
    let mut notes = Vec::new();
    let mut seen = Vec::new();
    let cut = ladder_levels(&floors, 0.25, &mut notes, &mut |floor, above| {
        seen.push((floor, above));
        Ok((if floor == Some(6.0) { Vec::new() } else { feed() }, 3))
    })
    .expect("the loop cuts");
    assert_eq!(seen, [(Some(7.0), None), (Some(6.0), Some(7.0)), (None, Some(6.0))], "each level reads the floor above");
    let kept: Vec<Option<f64>> = cut.iter().map(|(f, _)| *f).collect();
    assert_eq!(kept, [Some(7.0), None], "the empty level is not in the program");
    assert_eq!(
        notes,
        [
            "Rotary Parallel: level 1 of 3 (outside 7.000 mm) skipped 3 air moves (outside the stock, or the level above's own)",
            "Rotary Parallel: level 2 of 3 (outside 6.000 mm) meets no stock - dropped",
            "Rotary Parallel: level 3 of 3 (the part at 0.250 mm) skipped 3 air moves (outside the stock, or the level above's own)",
        ]
    );
}

#[test]
fn a_level_refused_refuses_the_ladder() {
    let mut notes = Vec::new();
    let e = ladder_levels(&[Some(1.0), None], 0.0, &mut notes, &mut |f, _| match f {
        Some(_) => Err(GenError::Invalid("Rotary Parallel: held".into())),
        None => Ok((feed(), 0)),
    })
    .expect_err("a refused level");
    assert!(e.to_string().ends_with("Rotary Parallel: held"), "{e}");
}
