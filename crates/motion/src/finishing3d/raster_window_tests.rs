//! #7666 step 2: the window of a raster pass (`raster_window::lines_within`) against the whole pass's lines, on
//! hand-made grounds: a line "finds ground" where its offset lies in a set of intervals, so the rim rows' bisection
//! runs as on a model. The whole pass below is `raster_pass_seamed`'s own line and rim-row code, read as is.

use std::cell::{Cell, RefCell};

use crate::geo2d::{Loop, Point2, Region};

use super::raster_window::{band, lines_within, Grid, Line, Piece};
use super::rim::rim_rows;

/// A line at `v` on the ground `g` (offset intervals): one or two pieces whose points carry `v`, or none.
fn marcher(g: &[(f64, f64)], v: f64) -> Vec<Piece> {
    g.iter()
        .filter(|(a, b)| *a <= v && v <= *b)
        .map(|(a, _)| vec![(Point2::new(*a, v), v * 0.5), (Point2::new(a + 1.0, v), v)])
        .collect()
}

/// The whole pass's lines: every grid line, then the rim rows - the code of `raster_pass_seamed` with no area.
fn whole(g: &Grid, line: &dyn Fn(f64) -> Vec<Piece>) -> Vec<Line> {
    let n_lines = g.n;
    let mut lines: Vec<Line> = (0..n_lines.max(1))
        .map(|j| {
            let v = g.vmin + g.step * j.min(n_lines - 1) as f64;
            (v, line(v), j % 2 == 1)
        })
        .collect();
    let vs: Vec<f64> = lines.iter().map(|l| l.0).collect();
    let filled: Vec<bool> = lines.iter().map(|l| !l.1.is_empty()).collect();
    let (low, high) = rim_rows(&vs, &filled, g.vmax, g.step, g.tol, &mut |v| !line(v).is_empty());
    if let Some(v) = high {
        let jl = filled.iter().rposition(|f| *f).unwrap_or(0);
        lines.insert(jl + 1, (v, line(v), (jl + 1) % 2 == 1));
    }
    if let Some(v) = low {
        let jf = filled.iter().position(|f| *f).unwrap_or(0);
        lines.insert(jf, (v, line(v), jf % 2 == 0));
    }
    lines
}

fn bits(l: &Line) -> String {
    format!("{:x} {} {:?}", l.0.to_bits(), l.2, l.1)
}

/// The law the path argument needs: the window's lines with ground are one unbroken stretch of the whole pass's
/// lines with ground, equal to the bit, from the last one below the band (else the first of all) to the first one
/// above it (else the last of all).
fn check(g: &Grid, ground: &[(f64, f64)], (a0, a1): (f64, f64), what: &str) {
    let line = |v: f64| marcher(ground, v);
    let all: Vec<String> = whole(g, &line).iter().filter(|l| !l.1.is_empty()).map(bits).collect();
    let vs: Vec<f64> = whole(g, &line).iter().filter(|l| !l.1.is_empty()).map(|l| l.0).collect();
    let win: Vec<String> = lines_within(g, (a0, a1), &line, &Cell::new(0))
        .expect("window")
        .iter()
        .filter(|l| !l.1.is_empty())
        .map(bits)
        .collect();
    if all.is_empty() {
        assert!(win.is_empty(), "{what}: ground in the window but none in the whole pass");
        return;
    }
    let need_lo = vs.iter().rposition(|v| *v < a0).unwrap_or(0);
    let need_hi = vs.iter().position(|v| *v > a1).unwrap_or(all.len() - 1);
    let start = all.iter().position(|s| Some(s) == win.first());
    let Some(s) = start else { panic!("{what}: the window's first line is no line of the whole pass") };
    assert_eq!(all.get(s..s + win.len()), Some(&win[..]), "{what}: not one stretch of the whole pass");
    let e = s + win.len() - 1;
    assert!(s <= need_lo && e >= need_hi, "{what}: lines {s}..={e} miss {need_lo}..={need_hi}");
    if !vs.iter().any(|v| *v < a0) {
        assert_eq!(s, 0, "{what}: no ground below the band, so the window starts the pass");
    }
    if !vs.iter().any(|v| *v > a1) {
        assert_eq!(e, all.len() - 1, "{what}: no ground above the band, so the window ends the pass");
    }
}

#[test]
fn the_window_is_the_whole_pass_round_the_band() {
    let mut seed = 0x7666_u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut cases = 0;
    for _ in 0..400 {
        let step = 0.5 + rnd();
        let n = 1 + (rnd() * 40.0) as i64;
        let g = Grid { vmin: -3.0 + rnd(), vmax: 0.0, step, n, tol: 0.05 };
        let g = Grid { vmax: g.vmin + step * (n - 1) as f64 + rnd() * step, ..g };
        let span = g.vmax - g.vmin;
        // Up to two intervals of ground, some ending between two lines (rim rows), some empty.
        let mut ground = Vec::new();
        for _ in 0..(rnd() * 3.0) as usize {
            let a = g.vmin - step + rnd() * (span + 2.0 * step);
            ground.push((a, a + rnd() * span));
        }
        let lo_ends: Vec<f64> = (0..n).map(|j| g.vmin + step * j as f64).collect();
        for _ in 0..12 {
            // Bands anywhere: off the grid, between two lines, on a line, wide and thin.
            let a = match (rnd() * 4.0) as usize {
                0 => lo_ends[(rnd() * n as f64) as usize % n as usize],
                1 => g.vmin - 2.0 * step + rnd() * (span + 4.0 * step),
                2 => g.vmin - 3.0 * step - rnd() * 2.0,
                _ => g.vmin + rnd() * span,
            };
            let w = if rnd() < 0.3 { rnd() * 0.3 * step } else { rnd() * span };
            check(&g, &ground, (a, a + w), &format!("grid {n} x {step:.3}, ground {ground:?}, band {a:.4}+{w:.4}"));
            cases += 1;
        }
    }
    assert_eq!(cases, 4800);
}

#[test]
fn the_window_marches_only_the_lines_round_the_band() {
    // 101 lines 1 mm apart; ground from 9.5 to 90.6 mm, so lines 10..=90 find it and each side has a rim row.
    let g = Grid { vmin: 0.0, vmax: 100.4, step: 1.0, n: 101, tol: 0.05 };
    let ground = [(9.5, 90.6)];
    let count = |band: (f64, f64)| {
        let calls = RefCell::new(0usize);
        let line = |v: f64| {
            *calls.borrow_mut() += 1;
            marcher(&ground, v)
        };
        let lines = lines_within(&g, band, &line, &Cell::new(0)).expect("window");
        (calls.into_inner(), lines.len())
    };
    // The band 40.0..49.5: lines 40..=49 and one line with ground on each side; no rim row, no probe.
    assert_eq!(count((40.0, 49.5)), (12, 12));
    // Below the ground: lines 0..=10 (the first with ground is 10), then the low rim row: 9 probes of its
    // bisection (a 1 mm gap to 1/400 of it) and its own march.
    assert_eq!(count((3.0, 3.2)), (11 + 9 + 1, 12));
    // The whole pass: all 101 lines, and both rim rows the same way.
    let calls = RefCell::new(0usize);
    let line = |v: f64| {
        *calls.borrow_mut() += 1;
        marcher(&ground, v)
    };
    assert_eq!(whole(&g, &line).len(), 103);
    assert_eq!(calls.into_inner(), 101 + 2 * (9 + 1));
}

#[test]
fn the_band_is_the_area_across_the_lines() {
    let sq = Region::new(vec![Loop::new(vec![
        Point2::new(2.0, 5.0),
        Point2::new(4.0, 5.0),
        Point2::new(4.0, 9.0),
        Point2::new(2.0, 9.0),
    ])
    .expect("loop")])
    .expect("region");
    let (a0, a1) = band(&sq, (1.0, 0.0)).expect("band");
    assert!((a0 - (5.0 - 1e-3)).abs() < 1e-12 && (a1 - (9.0 + 1e-3)).abs() < 1e-12);
    // Lines along +Y: the offset across them is -x.
    let (a0, a1) = band(&sq, (0.0, 1.0)).expect("band");
    assert!((a0 - (-4.0 - 1e-3)).abs() < 1e-12 && (a1 - (-2.0 + 1e-3)).abs() < 1e-12);
    assert_eq!(band(&Region::empty(), (1.0, 0.0)), None);
}
