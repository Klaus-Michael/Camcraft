//! The pre-#3588 law (c)/(c3) band reach, kept verbatim as a test-only reference for the equivalence pins of the indexed `band_reach` - our own code, moved from `reach.rs` (#3588).

use super::laws::{boundary_samples, dist2_seg};
use super::reach::ReachStats;
use super::reach_points::{reach_cut, reach_points, reach_step};
use super::rest::Rest;
use super::types::{Mode, VerifyContext, Warning};

use super::upright::is_upright;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};

/// The old law (c) and (c3), line for line as `reach.rs` held it before
/// #3588: every move against the pooled samples of every plane. Only
/// two counters are added (`stats`); no verdict line is changed.
pub(super) fn band_reach_reference(
    path: &Toolpath,
    cx: &VerifyContext,
    rest: &Rest,
    chord_tol: f64,
    warns: &mut Vec<Warning>,
) -> ReachStats {
    let mut stats = ReachStats::default();
    let r = cx.tool.radius;
    // The kerf slack and the band growth on a coarse model (#904).
    let (kerf_tol, grow) = (cx.tightened(cx.gouge_tol), cx.band_growth());
    // Deepest plane the path cuts at (drives the island law of the
    // reach samples and the part label below).
    let z_deepest = path
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .map(|m| m.from.z.min(m.to.z))
        .fold(f64::INFINITY, f64::min);

    // The band stack, law (c) and its fixture twin (c2) both read -
    // [ (bottom offset above the cut, radius, length) ] for shank, then
    // what stands above it: the holder cylinder, or a modelled body's
    // own bands (#835) - the very stack (c2) sweeps and the simulation
    // draws, never the cylinder enclosing it. Each group convicts a
    // move once, the worst offender over its bands, so a body's many
    // bands report as the one holder they stand for.
    // #852: a necked tool's shank is its drawn neck's bands, never
    // wider than the stated cylinder; no neck reads that cylinder.
    let judged = super::Cutter::judged(cx.tool, cx.cutter);
    let shank = judged.shank_bands();
    let holder = judged.holder_bands();
    let groups: [&[(f64, f64, f64)]; 2] = [&shank, &holder];
    let bands: Vec<(f64, f64, f64)> = groups.concat();

    // #1444: an undercut path's bands answer to the undercut law.
    if cx.mode == Mode::Undercut {
        return stats;
    }
    if !matches!(cx.mode, Mode::Engrave | Mode::Carve | Mode::Radial | Mode::Rotary) {
        // Both boundaries matter: the region's loops carry the part
        // islands (holes in the region), the stock's carry its outer
        // walls wherever they stand beyond the region. A model-driven
        // path's islands are not holes in its silhouette region - they
        // are computed per plane - so their walls join the sample set
        // at every plane the ladder cuts at (M2.1a). The part flag
        // follows the law that keeps them out of the cut: a column
        // inside the deepest section is material the ladder swore
        // never to chase below, stair left by a shallower pass
        // notwithstanding - reported part, worst case.
        let mut samples = boundary_samples(cx.region);
        if let Some(s) = cx.stock {
            samples.extend(boundary_samples(s));
        }
        if let Some(f) = cx.model {
            let mut zs: Vec<(u64, usize)> = rest.cut().iter().map(|c| (c.2.to_bits(), c.3)).collect();
            zs.sort_unstable();
            zs.dedup_by_key(|p| p.0);
            for (k, at) in zs {
                stats.slices += 1;
                if let Some(s) = rest.islands_at(f, f64::from_bits(k), at) {
                    samples.extend(boundary_samples(&s));
                }
            }
        }
        let deepest_island: Option<Option<Region>> = z_deepest
            .is_finite()
            .then(|| cx.model.map(|f| rest.islands_at(f, z_deepest, 0)))
            .flatten();
        let part_at = |q: Point2| -> bool {
            !cx.region.contains(q)
                || deepest_island
                    .as_ref()
                    .and_then(|o| o.as_ref())
                    .is_some_and(|s| s.contains(q))
        };
        let in_stock = |q: Point2| -> bool { rest.in_stock(q) };
        // Pose (M5.1 stage A): a leaning band is enclosed, exactly as
        // in [`super::bands_vs_fixtures`], in a vertical column that is
        // never smaller - shifted to the band's mid-height point on the
        // leaning axis, widened by its half-length's horizontal spread,
        // its bottom standing at the lower of the two axis-plane ends
        // minus the rim's exact dip, RÂ·sin Î¸ ([`super::tilt_band`],
        // #1303: the band's true lowest point, so the reading meets
        // the upright one as the tilt goes to nothing - it was the
        // whole radius, a cliff just above the upright tolerance).
        // The annulus's inner edge stays about
        // the TIP: the flute's kerf excuses that radius wherever the
        // tip cuts, tilt or no tilt. Over-report a graze, never hide a
        // gouge. The prismatic branch is the law's own history: same
        // h0, same r2, point p unshifted.
        // Moves law (c) convicted, for law (c3) below: a mid-turn
        // sweep of the same band on the same move is the same event
        // reported twice, and (c)'s verdict stands - when (c) already
        // named the part (`shanked_part`, the worst there is). A move
        // (c) convicted for stock only still has its sweep asked: a
        // swing through the PART is a worse event than the stock (c)
        // saw, and is never hidden behind it (#835 review); a stock-
        // only sweep on such a move is the same event and is dropped.
        let mut shanked: Vec<usize> = Vec::new();
        let mut shanked_part: Vec<usize> = Vec::new();
        // #4696: a straight move is read along its length, not at its end.
        let step = reach_step(r, &bands, chord_tol);
        for (i, m) in path.moves.iter().enumerate() {
            if m.kind == MoveKind::Rapid {
                continue;
            }
            let pts = reach_points(m, chord_tol, step);
            let lean = m.axis.filter(|a| !is_upright(a));
            // Law (c)'s own last report for THIS move: the de-duplication
            // below never merges with a warning an earlier law pushed.
            let mut reported: Option<bool> = None;
            for group in groups {
                let mut convicted: Option<bool> = None;
                for &(above, band_r, band_len) in group {
                    if convicted == Some(true) {
                        break; // the worst offender is already named
                    }
                    // A band within the cutter's radius stands in the
                    // flutes' own kerf - upright only. Leaning, it stands
                    // off the tip's column like any other band and is
                    // judged, the tip-centred kerf below excusing just
                    // the flutes' cut (#903: a plain or necked shank).
                    if band_len <= 0.0 || band_r <= 0.0 || (lean.is_none() && band_r <= r) {
                        continue;
                    }
                    let (offx, offy, r_band, lo, dip) = match lean {
                        None => (0.0, 0.0, band_r, above, 0.0),
                        Some(a) => {
                            let col = super::tilt_band::lean(&a, above, band_r, band_len);
                            (col.off.0, col.off.1, col.r, col.lo, col.dip)
                        }
                    };
                    // The band's bottom where the tip stands at `z` (#4696:
                    // each point of a straight move has its own).
                    let bottom = |z: f64| z + lo - dip;
                    // Z-window skip (M2.5 E): the law convicts only where
                    // `h0 < surface(q)`, and no column's surface stands
                    // above the stock top (`surface` ends in that `min`,
                    // and a cleared column cannot exceed the stock it was
                    // cut from). A band whose bottom stands at or above
                    // the ceiling has nothing to meet in any column -
                    // this is the same predicate read one step earlier,
                    // not an approximation: the old loop asked every
                    // sample's annulus to learn the answer it could see
                    // in the band's own numbers. A continuous-Z path (a
                    // flow line) multiplies that blind ask by its plane
                    // count; on a level ladder the test rarely fires.
                    // #4696: read at each point, below.
                    // #904: on a model coarser than promised the band
                    // reaches the excess further and the flutes' kerf
                    // excuses that much less - a convex wall may stand
                    // that far outside the facets these samples sit on.
                    let r2 = (r_band + grow + 1e-9) * (r_band + grow + 1e-9);
                    let kerf2 = (r + kerf_tol) * (r + kerf_tol);
                    let mut hit = None;
                    'worst: {
                        for &(p, z) in &pts {
                            let (upto, partial) = reach_cut(m, i, p, z);
                            let h0 = bottom(z);
                            if h0 >= cx.stock_top_z {
                                continue; // the Z-window skip
                            }
                            // The band's disc stands at `pc`; the kerf the
                            // flutes cleared stands at the TIP `p` (#903):
                            // on a leaning move they part, and the disc
                            // under the band is steel's, not the cut's.
                            let pc = Point2::new(p.x + offx, p.y + offy);
                            let tip = Point2::new(p.x, p.y);
                            for q in &samples {
                                stats.sample_tests += 1;
                                if dist2_seg(*q, pc, pc) > r2 || dist2_seg(*q, tip, tip) <= kerf2 {
                                    continue; // outside this band's annulus
                                }
                                if !in_stock(*q) {
                                    continue;
                                }
                                if h0 < rest.less_partial(*q, rest.surface_before(*q, upto), partial.as_ref().map(|c| &c[..])) {
                                    hit = Some(part_at(*q));
                                    if hit == Some(true) {
                                        break 'worst; // report the worst offender
                                    }
                                }
                            }
                        }
                    }
                    // The overhang backstop (M13.7 B): stock hidden under a
                    // ledge stands outside every plane section, so no sample
                    // above sees it - asked only where the section law found
                    // nothing, it can add a conviction, never remove one.
                    if hit.is_none()
                        && pts.iter().any(|&(p, z)| {
                            let (upto, partial) = reach_cut(m, i, p, z);
                            let (pc, h0) = (Point2::new(p.x + offx, p.y + offy), bottom(z));
                            h0 < cx.stock_top_z
                                && rest.hidden_in_annulus(pc, p, r + kerf_tol, r_band + grow, h0, (upto, partial.as_ref().map(|c| &c[..])))
                        })
                    {
                        hit = Some(false);
                    }
                    if let Some(part) = hit {
                        convicted = Some(convicted.unwrap_or(false) || part);
                    }
                }
                if let Some(part) = convicted {
                    shanked.push(i);
                    if part {
                        shanked_part.push(i);
                    }
                    // One move, one report per verdict (#938): a leaning
                    // shank and holder both in the part are one event.
                    if reported != Some(part) {
                        reported = Some(part);
                        warns.push(Warning::ShankHit { at: i, part, point: None, short_mm: 0.0 });
                    }
                }
            }
        }

        // (c3) The mid-turn sweep (M5.1 stage G): the reachable set
        // between a move's commanded poses, on the grid and column
        // laws of [`super::sweep`]. It runs exactly where its twin (c)
        // runs - the same domain, the turn-aware reading - and the
        // price stays honest because every posed kind verifies as
        // Envelope: law (f) measures the BALL, rotation-invariant and
        // pose-blind, and the POSE question of those programs is the
        // band stack's, (c) and (c3) together. The sweep's per-move
        // sample-union filter keeps the grid from costing twenty times
        // on far-field samples. Engrave never poses. Paths no posed
        // generator ever touched hold every pose at home and convict
        // nothing, exactly as before this law existed.
        if !matches!(cx.mode, Mode::Engrave | Mode::Carve) {
            let columns = super::hidden_span::Columns::new(None);
            let sweeps = super::sweep::mid_turn_sweeps(
                path,
                &bands,
                r,
                (kerf_tol, grow),
                chord_tol,
                &shanked_part,
                &samples,
                &in_stock,
                &|q: Point2| rest.surface_steps(q),
                &part_at,
                &|bx, h, probes, heights, upto| rest.hidden_in_cover(bx, h, probes, heights, upto, &columns),
            );
            warns.extend(
                sweeps
                    .into_iter()
                    .filter(|w| !matches!(w, Warning::SweepHit { at, part: false } if shanked.contains(at))),
            );
        }
    }
    stats
}
