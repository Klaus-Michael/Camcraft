//! #7471: what Rotary Guided's stepdown refuses, each by name, and the
//! reading that ties it to the kind as it was: a stepdown deeper than
//! the stock is the finishing pass itself, move for move. A steep guide
//! over flats pins the split of each held chord by its turn.
//!
//! Provenance: our own fixtures; nothing from vendor binaries.

use camcraft_motion::geometry::Triangle;
use camcraft_motion::machining2d::GenError;
use camcraft_motion::cl::MoveKind;
use camcraft_motion::multiaxis::{
    rotary_guided_ladder, rotary_guided_leave, rotary_guided_levels, AxisControl, Ladder, RotaryGuidedLinks, RotaryGuidedParams,
};

use super::parts::*;
use super::stepdown::{blank, chord_low, cuts, guide, ladder, oval, over, rho, tool, BALL_R, LEAVE, SAG};
use crate::fixture::prism;

fn run(p: &RotaryGuidedParams<'_>, facets: &[Triangle], l: &Ladder) -> Result<camcraft_motion::cl::Toolpath, GenError> {
    rotary_guided_ladder(&[guide()], facets, &stated_axis(), p, &AxisControl::default(), LEAVE, l)
}

fn refused(p: &RotaryGuidedParams<'_>, l: &Ladder) -> String {
    match run(p, &oval(), l) {
        Err(GenError::Invalid(m)) => m,
        other => panic!("a refusal by name, not {:?}", other.map(|p| p.moves.len())),
    }
}

#[test]
fn each_refusal_of_the_ladder_is_named() {
    let (t, bar) = (tool(), blank());
    let p = over(&t, &bar, 0.0);
    let no_stock = refused(&RotaryGuidedParams { stock: None, ..over(&t, &bar, 0.0) }, &ladder());
    assert!(no_stock.starts_with("Rotary Guided: a stepdown needs the setup's stock"), "{no_stock}");
    assert_eq!(refused(&RotaryGuidedParams { stock: Some(&[]), ..over(&t, &bar, 0.0) }, &ladder()), no_stock, "an empty stock is no stock");
    let mut bad = bar.clone();
    bad[0].a.x = f64::NAN;
    let m = refused(&over(&t, &bad, 0.0), &ladder());
    assert!(m.contains("the setup's stock has no finite radius about the axis"), "{m}");
    let m = refused(&p, &Ladder { stepdown: 1.0, max_passes: Some(4) });
    assert!(m.contains("needs 5 levels, but max passes is 4"), "{m}");
    for (l, why) in [
        (Ladder { stepdown: 0.0, max_passes: None }, "the stepdown must be a radial depth above 0 mm"),
        (Ladder { stepdown: f64::NAN, max_passes: None }, "the stepdown must be a radial depth above 0 mm"),
        (Ladder { stepdown: 1.0, max_passes: Some(0) }, "max passes must be 1 or more"),
    ] {
        let m = refused(&p, &l);
        assert!(m.starts_with("Rotary Guided: ") && m.contains(why), "{m}");
    }
    let m = refused(&RotaryGuidedParams { links: RotaryGuidedLinks::Spiral, ..over(&t, &bar, 0.0) }, &ladder());
    assert!(m.contains("a stepdown needs the one-way or both-ways links"), "{m}");
    let m = refused(&RotaryGuidedParams { radial_band: Some((6.0, 14.0)), ..over(&t, &bar, 0.0) }, &ladder());
    assert!(m.contains("clear the radial band, or leave the stepdown empty"), "{m}");
    let mut plunger = tool();
    plunger.center_cutting = false;
    let m = refused(&over(&plunger, &bar, 0.0), &ladder());
    assert!(m.contains("which needs a centre-cutting ball"), "{m}");
    // #7471 with #6762: a tangential lead is read against the part only,
    // never against the stock the levels above left.
    let lead = camcraft_motion::multiaxis::RotaryLead::Tangential { radius: 1.5 };
    let m = refused(&RotaryGuidedParams { pass_lead: lead, ..over(&t, &bar, 0.0) }, &ladder());
    assert!(m.contains("a tangential lead's arc runs past the span start") && m.ends_with("turn the tangential lead off, or leave the stepdown empty"), "{m}");
    // A thin bar that the passes never reach: every pass stands outside it.
    let thin = prism(64, 1.0, -1.0, 7.0);
    let m = refused(&over(&t, &thin, 0.0), &ladder());
    assert!(m.contains("the stock never reaches the passes - every pass at the 0.300 mm stock to leave lies outside the stock's 1.000 mm radius"), "{m}");
}

#[test]
fn a_stepdown_deeper_than_the_stock_is_the_finishing_pass_itself() {
    // One level: no floor, no join, nothing outside the bar to skip (the
    // oval stands inside it everywhere). With the user's cylinders above
    // the bar's reach the links are the kernel's own: the moves are the
    // stock-to-leave pass of #7409, move for move.
    let (t, bar) = (tool(), blank());
    let mut p = over(&t, &bar, 0.0);
    p.clearance = 20.0;
    let one = run(&p, &oval(), &Ladder { stepdown: 10.0, max_passes: Some(1) }).expect("one level plans");
    let finish = rotary_guided_leave(&[guide()], &oval(), &stated_axis(), &p, &AxisControl::default(), LEAVE).expect("the finishing pass plans");
    assert!(finish.moves.len() > 100, "{} moves", finish.moves.len());
    assert_eq!(one.moves, finish.moves, "a one-level ladder moves as the finishing pass");
    assert!(one.notes.iter().any(|n| n.contains("1 levels")), "{:?}", one.notes);
    assert!(one.notes.iter().any(|n| n.contains("skipped 0 air")), "{:?}", one.notes);
}

#[test]
fn a_steep_guide_over_flats_keeps_every_chord_outside_its_floor() {
    // A hexagon (apothem 7) in the bar under a 40 mm lead: each pass
    // turns about 9 degrees between stations. A held chord across a
    // flat would sag 0.03 mm under its floor; the ladder splits it by
    // its turn, so the ball stays within the chord budget everywhere.
    let hex = |th: f64| 7.0 / ((th.rem_euclid(TAU / 6.0)) - TAU / 12.0).cos();
    let facets = body(|_, th| hex(th), 0.0, 6.0, 6, 72);
    let steep = [helix(8.0, 40.0, 0.0, 6.0)];
    let (t, bar) = (tool(), blank());
    let lv = rotary_guided_levels(&steep, &facets, &stated_axis(), &over(&t, &bar, 0.0), &AxisControl::default(), LEAVE, &ladder())
        .expect("the hexagon's ladder plans");
    assert!(lv.cut.len() >= 3, "{:?}", lv.notes);
    for (floor, path) in lv.cut.iter().filter_map(|(f, p)| f.map(|f| (f, p))) {
        let feeds: Vec<_> = cuts(path).into_iter().filter(|(k, _, _)| *k == MoveKind::Feed).collect();
        let along = feeds.iter().map(|(_, a, b)| chord_low(*a, *b) - BALL_R).fold(f64::INFINITY, f64::min);
        assert!(along >= floor - SAG, "floor {floor}: a chord takes the ball to {along:.6}");
        assert!(feeds.iter().any(|(_, _, b)| rho(*b) - BALL_R <= floor + 1e-6), "floor {floor}: the level rides its floor");
    }
}
