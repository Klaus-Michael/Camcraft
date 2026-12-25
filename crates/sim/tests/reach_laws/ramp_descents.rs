//! Issue #5447, review of PR #5626: a steep descent that is written as
//! many short feeds is one descent to law (d5). Each feed here drops less
//! than the gouge tolerance (0.01), so no feed convicts on its own start:
//! the law must read the stock from the start of the descent, and the
//! program ahead's acquittal must read it from the same start.
//!
//! Provenance: our own fixtures, from the same maximum ramping angle
//! (ISO 13399's RMPX) as `ramp_limit.rs`; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (ramp_limit, rest, prior).

use std::f64::consts::TAU;

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::stock_sim::Dexel;
use camcraft_sim::verify::{Mode, Warning};

use super::ramp_limit::{block, judge, judge_on, mill, mv, pocketed, ramps};

type P = (f64, f64, f64);

/// The feeds through `points`, in order.
fn feeds(points: &[P]) -> Vec<Move> {
    points.windows(2).map(|w| mv(MoveKind::Feed, w[0], w[1])).collect()
}

/// The ramp from the stock top, `drop` down over 20 along X, as `n` feeds.
fn split_ramp(drop: f64, n: u32) -> Vec<Move> {
    let at = |k: u32| {
        let t = f64::from(k) / f64::from(n);
        (20.0 * t, 0.0, -drop * t)
    };
    feeds(&(0..=n).map(at).collect::<Vec<_>>())
}

/// `steps` stairs along X from the stock top: `rise` straight down, then
/// `tread` level.
fn stairs(steps: u32, rise: f64, tread: f64) -> Vec<Move> {
    let mut p = vec![(0.0, 0.0, 0.0)];
    for k in 0..steps {
        let (x, z) = (f64::from(k) * tread, -f64::from(k + 1) * rise);
        p.extend([(x, 0.0, z), (x + tread, 0.0, z)]);
    }
    feeds(&p)
}

/// The deepest bite the ramp law names, mm: 0 when it names none.
fn deepest(w: &[Warning]) -> f64 {
    ramps(w).iter().map(|r| r.3).fold(0.0, f64::max)
}

#[test]
fn a_ramp_cut_into_short_feeds_reads_the_depth_of_the_one_ramp() {
    // 5 down over 20 is 14.04 deg. 501 and 1000 feeds drop under 0.01 each.
    for n in [1, 100, 501, 1000] {
        let w = judge(split_ramp(5.0, n), Some(5.0));
        assert!((deepest(&w) - 5.0).abs() < 1e-9, "{n} feeds: {}", deepest(&w));
        let last = ramps(&w).last().map(|r| r.0);
        assert_eq!(last, Some(n as usize - 1), "{n} feeds: the last one is the deepest");
    }
}

#[test]
fn a_ramp_within_the_limit_stays_clean_in_short_feeds() {
    // 1.7 down over 20 is 4.86 deg.
    for n in [1, 1000] {
        let w = judge(split_ramp(1.7, n), Some(5.0));
        assert!(w.is_empty(), "{n} feeds: {w:?}");
    }
}

#[test]
fn a_ring_of_chords_steeper_than_the_limit_is_named() {
    // One lap of R3 at 3 deg as 120 chords: 0.988 down, 0.008 a chord.
    let (r, n) = (3.0, 120_u32);
    let drop = TAU * r * 3.0_f64.to_radians().tan();
    let ring = |limit| {
        let at = |k: u32| {
            let t = f64::from(k) / f64::from(n);
            (r * (TAU * t).cos(), r * (TAU * t).sin(), -drop * t)
        };
        judge(feeds(&(0..=n).map(at).collect::<Vec<_>>()), Some(limit))
    };
    // The end of the lap stands over the cut of its start, a little
    // less deep than the whole drop.
    let deep = deepest(&ring(1.0));
    assert!(deep > 0.95 && deep <= drop + 1e-9, "{deep}");
    assert!(ramps(&ring(3.1)).is_empty(), "within the limit");
}

#[test]
fn a_staircase_of_rounded_coordinates_is_judged_at_its_own_slope() {
    // Each drop is a plunge of 0.005, under the tolerance, and the level
    // treads take the stock ahead of it. 0.02 treads make 14 deg, 0.1
    // treads make 2.9 deg.
    let w = judge(stairs(400, 0.005, 0.02), Some(5.0));
    assert!((deepest(&w) - 2.0).abs() < 1e-9, "{}", deepest(&w));
    let w = judge(stairs(400, 0.005, 0.1), Some(5.0));
    assert!(ramps(&w).is_empty(), "{:?}", ramps(&w).first());
}

#[test]
fn a_level_pass_between_two_ramps_starts_a_new_descent() {
    // The first ramp ends at Z -1 and a level pass follows. The second
    // ramp goes 2 down: what stands above Z -1 ahead of it is side cut.
    let w = judge(
        feeds(&[(-20.0, 0.0, 0.0), (-16.0, 0.0, -1.0), (0.0, 0.0, -1.0), (8.0, 0.0, -3.0)]),
        Some(5.0),
    );
    let found: Vec<(usize, f64)> = ramps(&w).iter().map(|r| (r.0, r.3)).collect();
    assert_eq!(found, vec![(0, 1.0), (2, 2.0)], "{w:?}");
}

#[test]
fn the_program_ahead_acquits_short_feeds_only_where_it_cleared_the_stock() {
    let judged = |floor: f64| {
        judge_on(split_ramp(5.0, 1000), &mill(0.0), &block(), Mode::Area, Some(5.0), Some(&pocketed(floor)))
    };
    let w = judged(-6.0);
    assert!(w.is_empty(), "cleared below the whole ramp: {:?}", w.first());
    // The pocket left the floor at Z -2: the last 3 mm take stock, as
    // they do on the one ramp.
    let w = judged(-2.0);
    assert!((deepest(&w) - 3.0).abs() < 1e-9, "{}", deepest(&w));
}

/// The stock the prior op left: its pocket floor at `floor`, and one
/// strip of the raw stock top (Z 0) standing at the columns whose
/// centre is near X -4.875, behind an entry at X 0.
fn ridged(floor: f64) -> Dexel {
    let mut d = match Dexel::block(-40.0, -40.0, 40.0, 40.0, 0.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let c = d.center(ix, iy);
            if !(c.x > -5.0 && c.x < -4.75) && let Some(k) = d.col(c) {
                d.lower(k, floor);
            }
        }
    }
    d
}

#[test]
fn the_program_ahead_acquits_a_ramp_that_starts_below_a_prior_ridge() {
    // The prior op cut its pocket to Z -4 and left one strip of the raw
    // stock top at Z 0 behind the entry. This ramp starts at Z -3,
    // below that ridge: the re-read caps its bite at the descent's
    // start, as the law caps its own, so the strip reads as the side
    // cut above the start and the bite stays at 0. The finding goes.
    // Without the cap the strip would stand above the cutter at the
    // first station (Z 0 over Z -3) and count as stock to take, and
    // the finding would stay named.
    let ramp = mv(MoveKind::Feed, (0.0, 0.0, -3.0), (0.5, 0.0, -3.1));
    // 0.1 down over 0.5 is 11.31 deg, past the 5 deg limit: on this op's
    // own rest, the raw stock, the law names it at its 0.1 mm bite.
    let found = judge(vec![ramp], Some(5.0));
    let r = ramps(&found);
    assert_eq!(r.len(), 1, "{found:?}");
    assert!((r[0].3 - 0.1).abs() < 1e-9, "{}", r[0].3);
    let w = judge_on(vec![ramp], &mill(0.0), &block(), Mode::Area, Some(5.0), Some(&ridged(-4.0)));
    assert!(ramps(&w).is_empty(), "{w:?}");
}
