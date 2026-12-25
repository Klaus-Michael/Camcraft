//! The trochoidal slot's step law (#8137, split from `trochoid_slot` by #8446): the cusp refusal
//! read on the measuring stock, and the default limit that cuts a long step short.
//! Provenance: moved unchanged from `trochoid_slot.rs`; the shared helpers are imported from there.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (trochoid_slot, trochoid_loops),
//! camcraft_motion::quality.

use super::trochoid_slot::{channel, line, params, plan, D, W};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{plan_trochoidal_slot, TrochoidParams};
use camcraft_motion::quality::{measure, rest_area, stock_for, QualitySpec};

/// #8137: the loops' own walls, read on the measuring stock: the issue's
/// slot (10 mm tool, 16 mm wide) with the engagement limit raised.
#[test]
fn trochoid_refuses_a_step_that_leaves_full_height_cusps_on_the_walls() {
    let at = |step: f64, limit: f64| {
        let p = TrochoidParams { step, max_engagement: limit, bottom_z: -3.0, ..params() };
        plan_trochoidal_slot(&line(), &p)
    };
    // Steps 8 and 10 leave cusps over the permitted height on the far
    // wall; steps 16 and 25 leave wall points no tool round reaches at
    // all, and the refusal names the full-height material there. The
    // named step belongs to the cusp law (span 40: the boundary is
    // 40/7, so the text reads "at most 5.714 mm").
    for (step, full) in [(8.0, false), (10.0, false), (16.0, true), (25.0, true)] {
        let why = match at(step, 180.0) {
            Err(e) => e.to_string(),
            Ok(pl) => panic!("{step}: planned at {}", pl.step),
        };
        assert!(why.contains(&format!("forward step {step:.3} mm leaves bands the tool cannot reach (the cusp law holds at steps of at most 5.")), "{why}");
        if full {
            assert!(why.contains("full-height material would stand"), "{why}");
        } else {
            assert!(why.contains("over the 0.670 mm permitted"), "{why}");
        }
    }
    // One tool radius: legal, and its cusps are named. The stock reads no
    // cusp higher than the permitted one, and it reads that they stand.
    let Ok(pl) = at(5.0, 180.0) else { panic!("one tool radius is legal") };
    assert!(pl.path.notes.iter().any(|n| n.contains("leave cusps up to")), "{:?}", pl.path.notes);
    let spec = QualitySpec::new(D);
    let Ok(mut dex) = stock_for(&channel(W), 0.0, -3.0, D, &spec) else { panic!("stock") };
    let Ok(_) = measure(&pl.path, &mut dex, &spec) else { panic!("measure") };
    let mid = |half: f64| {
        let pts = [(12.0, -half), (32.0, -half), (32.0, half), (12.0, half)].map(|(x, y)| Point2::new(x, y)).to_vec();
        let Ok(l) = Loop::new(pts) else { panic!("loop") };
        let Ok(r) = Region::new(vec![l]) else { panic!("region") };
        r
    };
    let rest = |half: f64| rest_area(&dex, &mid(half), -3.0).unwrap_or(f64::NAN);
    assert!(rest(0.5 * W - 0.6 - spec.cell) < 1e-9, "no cusp over the permitted height");
    assert!(rest(0.5 * W) > 1.0, "the reading sees the cusps that are named");
}

/// #8137: a step that the default limit cuts short is no refusal, and the
/// default step leaves no cusp worth a note.
#[test]
fn trochoid_default_limit_still_takes_a_long_step() {
    let Ok(pl) = plan_trochoidal_slot(&line(), &TrochoidParams { step: 12.0, bottom_z: -3.0, ..params() }) else { panic!("cut short, not refused") };
    assert!(pl.step < 2.5, "{}", pl.step);
    let pl = plan(&params());
    assert!((pl.step - 1.0).abs() < 1e-12 && !pl.path.notes.iter().any(|n| n.contains("cusps")), "{:?}", pl.path.notes);
}
