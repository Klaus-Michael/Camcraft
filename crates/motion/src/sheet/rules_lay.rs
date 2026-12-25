//! Lay the path rules and action points onto a sheet cut's planned
//! contours (#4583, #5052): each planned contour becomes a [`Stretch`],
//! the rules and the action points lay their intervals on it, and its
//! lit pieces are split and marked with the feed factor, the THC lock
//! and the signals that hold over them, and the corner dwells (#5053)
//! split in. Plasma, waterjet and laser use
//! it; each speaks in its own [`Voice`].
//!
//! Provenance: see `super::rules` (LinuxCNC Plasma Primer, the SheetCam
//! plasma manual, behaviour only). Moved out of `plasma::path_rules`
//! without change of behaviour. Our own code.

use crate::geo2d::Point2;
use crate::machining2d::GenError;

use super::corner::Detour;
use super::lead::Piece;
use super::nest::Contour;
use super::rules::PathRules;
use super::rules_apply::{piece_len, rule_intervals, split_dwelling, Interval, Marked, Stretch};
use super::rules_dwell::corner_dwells;
use super::Voice;

/// How far (in kerf widths) a pick may sit from the profile it lands on:
/// the 2D contour's measure (#1448), one and a half tool diameters. The
/// start/exit picks and the action points of every sheet kind use it.
pub const PICK_REACH_KERFS: f64 = 1.5;

/// What the rules need of one planned contour: where its cut starts,
/// its lit pieces, how many of them are the lead-in and the lead-out,
/// whether the small-hole rule cut it, and its ring's lap.
pub struct Planned<'a> {
    pub id: u32,
    pub pierce: Point2,
    pub lit: &'a [Piece],
    pub n_in: usize,
    pub n_out: usize,
    pub small: bool,
    pub lap: f64,
    pub contour: &'a Contour,
    /// The corner loops of the ride, from the start of the ride (#4584).
    pub detours: &'a [Detour],
}

/// How the rules are laid: the reach of an action point from its cut
/// (mm), who speaks, and whether the kind has a torch height control
/// (the summary note counts the locked pieces only then).
#[derive(Clone, Copy, Debug)]
pub struct LayHow {
    pub reach: f64,
    pub voice: Voice,
    pub thc: bool,
}

fn pieces_len(start: Point2, pieces: &[Piece]) -> Vec<f64> {
    let mut at = start;
    pieces
        .iter()
        .map(|q| {
            let l = piece_len(at, *q);
            at = q.to();
            l
        })
        .collect()
}

fn plain(lit: &[Piece]) -> Vec<Marked> {
    lit.iter().map(|q| Marked { piece: *q, feed: 1.0, thc: false, signals: Vec::new(), dwell: None }).collect()
}

/// Split and mark every planned contour's lit pieces. With no rule the
/// pieces come back as they went in, each at the plain feed.
pub fn lay(plans: &[Planned], r: &PathRules, how: LayHow, notes: &mut Vec<String>) -> Result<Vec<Vec<Marked>>, GenError> {
    if r.is_empty() {
        return Ok(plans.iter().map(|q| plain(q.lit)).collect());
    }
    let short = how.voice.short;
    let stretches: Vec<Stretch> = plans
        .iter()
        .map(|q| {
            let lens = pieces_len(q.pierce, q.lit);
            let total: f64 = lens.iter().sum();
            let r0: f64 = lens.iter().take(q.n_in).sum();
            let tail: f64 = lens.iter().rev().take(q.n_out).sum();
            Stretch {
                start: q.pierce,
                pieces: q.lit,
                ride: (r0, (total - tail).max(r0)),
                small: q.small,
                nominal: &q.contour.pts,
                closed: q.contour.role != crate::cl::ContourRole::Open,
                lap: q.lap,
                // The ride starts where the lead-in ends.
                detours: q.detours.iter().map(|d| Detour { from: d.from + r0, to: d.to + r0, extra: d.extra }).collect(),
            }
        })
        .collect();
    let mut ivs: Vec<Vec<Interval>> = Vec::with_capacity(plans.len());
    let mut corners = 0usize;
    for st in &stretches {
        let (v, hits) = rule_intervals(r, st);
        corners += hits;
        ivs.push(v);
    }
    let reach = how.reach;
    for (i, a) in r.actions.iter().enumerate() {
        let n = i + 1;
        let best = stretches
            .iter()
            .enumerate()
            .filter_map(|(k, st)| st.project(a.at, (0.0, st.total())).map(|(s, d)| (k, s, d)))
            .min_by(|x, y| x.2.total_cmp(&y.2));
        let Some((k, s, d)) = best.filter(|b| b.2 <= reach) else {
            return Err(how.voice.invalid(format!(
                "action point A{n} at ({:.3}, {:.3}) stands farther than {reach:.3} mm from every cut - move it onto a contour",
                a.at.x, a.at.y
            )));
        };
        let total = stretches[k].total();
        if s + a.length > total + 1e-9 {
            notes.push(format!(
                "{short}: action point A{n} runs past the {} off of contour C{} - it holds to the end of the cut, {:.3} mm",
                how.voice.tool,
                plans[k].id,
                total - s
            ));
        }
        notes.push(format!("{short}: action point A{n} lies on contour C{} ({d:.3} mm from the picked point)", plans[k].id));
        ivs[k].push(Interval { from: s, to: (s + a.length).min(total), feed: a.feed, thc: a.thc_lock, signal: a.signal.clone() });
    }
    // #5053: the corner rule's dwell, at each ruled corner.
    let mut out: Vec<Vec<Marked>> = Vec::with_capacity(plans.len());
    let mut asked = 0usize;
    for ((st, v), q) in stretches.iter().zip(&ivs).zip(plans) {
        let dwells = corner_dwells(r, st).map_err(|at| {
            how.voice.invalid(format!(
                "path rules: contour C{} has a corner loop at ({:.3}, {:.3}), where the corner dwell has no point to stand at - clear the dwell or the corner loops",
                q.id, at.x, at.y
            ))
        })?;
        asked += dwells.len();
        out.push(split_dwelling(st, v, &dwells));
    }
    let slowed = out.iter().flatten().filter(|m| m.feed < 1.0).count();
    if how.thc {
        let locked = out.iter().flatten().filter(|m| m.thc).count();
        notes.push(format!(
            "{short}: path rules - {corners} corner(s) found, {slowed} piece(s) slowed, the THC locked over {locked} piece(s)"
        ));
    } else {
        notes.push(format!("{short}: path rules - {corners} corner(s) found, {slowed} piece(s) slowed"));
    }
    let dwelt = out.iter().flatten().filter(|m| m.dwell.is_some()).count();
    if asked > 0 {
        notes.push(format!("{short}: path rules - the {} dwells at {dwelt} corner(s)", how.voice.tool));
    }
    if dwelt < asked {
        notes.push(format!(
            "{short}: path rules - {} corner dwell(s) fall on a pierce point, where no lit move ends - no dwell there",
            asked - dwelt
        ));
    }
    Ok(out)
}
