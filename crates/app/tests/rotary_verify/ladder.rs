//! The wrap ladder of a rotary rough, read by its levels (#3794): the
//! first level one stepdown under the stock radius, each next one a
//! stepdown lower, down to the last level, and the laps at each station.
//! Provenance: our own fixtures (the rotary_verify suite's turned bar).

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use camcraft_app::cl::{Move, MoveKind};

use super::{cyl, dang};

/// The wrap ladder over a standing bar of `bar_r` (stepdown 0.5, leave 0.5),
/// down to its last level at `last_r`.
pub fn ladder_peels(moves: &[Move], bar_r: f64, last_r: f64, cap: usize, tag: &str) {
    // (tip radius, station -> azimuth swept there), in cut order.
    let mut levels: Vec<(f64, BTreeMap<i64, f64>)> = Vec::new();
    for m in moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let ((z0, r0, a0), (z1, r1, a1)) = (cyl(m.from, false), cyl(m.to, false));
        if (r0 - r1).abs() > 1e-4 || (z0 - z1).abs() > 1e-6 {
            continue; // an entry, or a step along the bar
        }
        if levels.last().is_none_or(|l| (l.0 - r1).abs() > 0.01) {
            levels.push((r1, BTreeMap::new()));
        }
        let Some((_, laps)) = levels.last_mut() else { continue };
        *laps.entry((z1 * 1e3).round() as i64).or_default() += dang(a1, a0).abs();
    }
    for (r, laps) in &levels {
        let most = laps.values().fold(0.0f64, |a, &b| a.max(b)) / TAU;
        let least = laps.values().fold(f64::INFINITY, |a, &b| a.min(b)) / TAU;
        eprintln!("ROTARY OFFSET | {tag} | r{r:.3} | {} stations | {least:.3}..{most:.3} laps", laps.len());
        // M13.8: one lap clears a level over the part (r6 and its 0.5 leave).
        // A level that meets the part keeps the seam copy: two laps at most.
        let want = if *r > 6.5 + 1e-6 { 1.0 } else { 2.0 };
        assert!(most > 0.99 && most < want + 0.03, "{tag}: r{r:.3} sweeps a station {most:.3} times, not {want}");
        // Each station of a level is swept one full lap at least: no uncut arc.
        assert!(least > 0.99, "{tag}: r{r:.3} sweeps a station only {least:.3} times");
    }
    // The tip of an air level is on the skin or over it. #5009: one is left.
    let air = levels.iter().take_while(|l| l.0 > bar_r - 1e-3).count();
    assert!(air <= 1, "{tag}: {air} levels cut only air");
    let mut above = bar_r;
    assert!(levels.len() > air, "{tag}: no level cuts the bar");
    for (r, _) in &levels[air..] {
        assert!((above - r - 0.5).abs() < 1e-3, "{tag}: r{r:.3} is not one stepdown under r{above:.3}");
        above = *r;
    }
    assert!((above - last_r).abs() < 1e-3, "{tag}: the ladder ends at r{above:.3}, not r{last_r:.3}");
    assert!(moves.len() < cap, "{tag}: {} moves, over the bound of {cap}", moves.len());
}
