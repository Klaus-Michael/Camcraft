//! #7882: manual tab positions on the 2D Contour. Each stated position (a
//! model-XY point, `PathPicks::tabs`) belongs to the closed ring of its band
//! nearest it, by the start pick's reach law (`contour_start_reach`), and
//! one tab is centred on its projection onto that ring. The tab law then
//! fits it as it fits a counted tab (`tab_bridge::grow`, `tab_clear`,
//! `tab_band`): the window is the tab width plus the tool diameter and grows
//! evenly about the position until the bridge holds at a corner or past a
//! lead, so the tab never leaves its position. A position that law cannot
//! hold is refused by name before any motion is emitted ([`check`]): off
//! every ring, over another tab, a bridge that never fits, a tab cut into
//! by another cut, two tabs that grow into one, a tab over a picked start,
//! a ring not cut under the tab top. Nothing is moved or dropped. A ring
//! cut under the tab top that the count law would tab, and that no stated
//! tab is on, is refused by name too: it would cut its part free.
//!
//! With no stated position every function here is the count law's own
//! call, so a counted contour is unchanged to the byte.
//!
//! Provenance: our own rule over the existing tab law (plane geometry: the
//! closest point on a polyline and arc length along it); the start pick's
//! reach is #1448's. No vendor material consulted.

use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::path_picks::PathPicks;

use super::contour_params::ContourParams;
use super::contour_start::nearest_on_ring;
use super::contour_start_reach::reach;
use super::contour_whole_fence::Planned;
use super::face::GenError;
use super::fillet::Legal;
use super::ring::{Ring, dist, tab_window};
use super::tab_band::{band_fits, legal_of, seated};
use super::tab_bridge::{TABS_HELD_NOTE, TabFit, Window, at_seat, fit_tabs, grow, held};

/// The door (`ContourParams::validate`, and the application's command
/// door): with stated positions the tab count is the number of positions,
/// and no start point stands beside them. `None` without positions.
#[must_use]
pub fn door(tab_count: u32, picks: &PathPicks) -> Option<String> {
    let n = picks.tabs.len();
    if n == 0 {
        return None;
    }
    if tab_count as usize != n {
        return Some(format!(
            "the tab count is {tab_count} but {n} tab position(s) are stated - with stated positions the count is the number of positions"
        ));
    }
    // A stated tab's window can cover the seam, and the tabbed levels then
    // start after a tab, not at the pick: refused until the cut splits there.
    (!picks.start.is_empty()).then(|| {
        "a start point is not taken with stated tab positions yet - clear the start point or the tab positions".to_string()
    })
}

/// The refusal of stated positions on a path this slice does not place
/// them on (`what` names it). `Ok` without positions.
pub fn not_here(p: &ContourParams, what: &str) -> Result<(), GenError> {
    if p.picks.tabs.is_empty() {
        return Ok(());
    }
    Err(GenError::Invalid(format!(
        "stated tab positions are not taken {what} yet - clear the tab positions and use the tab count"
    )))
}

/// Tab `k` (0-based) as the user reads it: its number in the stated list.
/// No coordinates: the kernel holds the position in the generation frame,
/// which a turned work offset turns away from the point the user stated.
fn name(k: usize) -> String {
    format!("tab {}", k + 1)
}

/// The stated position of tab `k` at height `z`, for a located refusal (the
/// application maps it back into the setup frame).
fn spot(p: &ContourParams, k: usize, z: f64) -> Point3 {
    let q = p.picks.tabs[k].xy;
    Point3::new(q.x, q.y, z)
}

/// Can the count law stand one tab on `ring`? A ring where it cannot is
/// held whole under the tab top by the count law too.
fn one_fits(ring: &Ring, p: &ContourParams, legal: &Legal) -> bool {
    let one = ContourParams { tab_count: 1, picks: PathPicks::default(), ..p.clone() };
    !fit_tabs(ring, &one, false, legal).keeps.is_empty()
}

/// The arc position on `ring` nearest `q`, and the distance to it.
fn project(ring: &Ring, q: Point2) -> Option<(f64, f64)> {
    let (i, f, d2) = nearest_on_ring(&ring.pts, q)?;
    Some((ring.cum[i] + dist(ring.pts[i], f), d2.sqrt()))
}

/// The stated tabs of each ring (`rings` index): `(tab index, arc position)`
/// for each tab whose nearest ring of the band, within reach, is that ring.
pub(super) fn assign(rings: &[Ring], p: &ContourParams) -> Vec<Vec<(usize, f64)>> {
    let mut at = vec![Vec::new(); rings.len()];
    for (k, t) in p.picks.tabs.iter().enumerate() {
        let best = rings
            .iter()
            .enumerate()
            .filter_map(|(i, r)| project(r, t.xy).map(|(s, d)| (i, s, d)))
            .filter(|x| x.2.is_finite())
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((i, s, _)) = best.filter(|b| b.2 <= reach(p)) {
            at[i].push((k, s));
        }
    }
    at
}

/// The fit of every ring of a band (`tab_clear`): the count law's
/// `fit_tabs`, or with stated positions each ring's own ([`fit_ring`]).
pub(super) fn fit_rings(rings: &[Ring], picked: Option<usize>, p: &ContourParams, legal: &Legal) -> Vec<TabFit> {
    if p.picks.tabs.is_empty() {
        return rings.iter().enumerate().map(|(i, r)| fit_tabs(r, p, picked == Some(i), legal)).collect();
    }
    let at = assign(rings, p);
    rings.iter().zip(at).enumerate().map(|(i, (r, a))| fit_ring(r, &a, p, picked == Some(i), legal)).collect()
}

/// The windows of one ring from its stated tabs `at`. A ring with none
/// stands whole under the tab top: [`check`] refuses it by name unless the
/// count law could not stand a tab on it either. A tab the law cannot hold
/// leaves the ring whole under the tab top, its reason in the note, and
/// [`check`] refuses it by that note.
fn fit_ring(ring: &Ring, at: &[(usize, f64)], p: &ContourParams, picked: bool, legal: &Legal) -> TabFit {
    let l = ring.len;
    if at.is_empty() {
        return held(p, "no tab position is stated on a loop where no tab fits".into());
    }
    let need = tab_window(p.tab_width, p.tool_diameter);
    if !(need > 0.0 && need.is_finite() && l > 0.0 && l.is_finite()) {
        return held(p, "the tab width or the loop is not a length".into());
    }
    let mut s = at.to_vec();
    s.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (j, &(k, a)) in s.iter().enumerate() {
        let (k2, b) = s[(j + 1) % s.len()];
        let gap = if s.len() == 1 { l } else { (b - a).rem_euclid(l) };
        if gap < need {
            let why = if s.len() == 1 {
                format!("{}: the loop is {l:.3} mm long, under the {need:.3} mm one tab takes with the tool's diameter", name(k))
            } else {
                format!(
                    "{} and {} overlap: they stand {gap:.3} mm apart along the cut, under the {need:.3} mm one tab takes with the tool's diameter",
                    name(k.min(k2)),
                    name(k.max(k2))
                )
            };
            return held(p, why);
        }
    }
    let tabs: Vec<Window> = s.iter().map(|&(_, a)| (a, need * 0.5, need * 0.5, 0.5)).collect();
    let fit = grow(ring, tabs, p, picked, legal);
    if fit.keeps.is_empty() {
        return fit;
    }
    if let Some(why) = merged(ring, &fit.keeps, &s) {
        return held(p, why);
    }
    if picked && fit.keeps.first().is_some_and(|&k| !at_seat(ring, k)) {
        // The door refuses a start point beside stated tabs; never reached.
        return held(p, "a stated tab covers the start point".into());
    }
    fit
}

/// Two stated tabs whose windows grew into one window, by name.
fn merged(ring: &Ring, keeps: &[(f64, f64)], s: &[(usize, f64)]) -> Option<String> {
    let l = ring.len;
    let m = keeps.len();
    for j in 0..m {
        let (from, to) = (keeps[j].1, keeps[(j + 1) % m].0);
        let span = (to - from).rem_euclid(l);
        let mut inside = s.iter().filter(|&&(_, a)| (a - from).rem_euclid(l) <= span);
        if let (Some(&(k1, _)), Some(&(k2, _))) = (inside.next(), inside.next()) {
            return Some(format!(
                "{} and {} grow into one tab to keep the tab width at the corners and leads between them - move them apart",
                name(k1.min(k2)),
                name(k1.max(k2))
            ));
        }
    }
    None
}

/// The by-name refusal of every stated position the planned bands cannot
/// hold. Runs before any band is emitted; `Ok` without positions.
pub(super) fn check(planned: &[Planned], p: &ContourParams) -> Result<(), GenError> {
    let n = p.picks.tabs.len();
    if n == 0 {
        return Ok(());
    }
    let mut placed = vec![false; n];
    let mut shelf = vec![false; n];
    let mut nearest = vec![f64::INFINITY; n];
    let mut bare: Option<Point2> = None;
    for pl in planned {
        let legal = legal_of(&pl.band, p);
        let (levels, fits) = band_fits(&pl.band, &pl.lad, pl.pick, p, &legal);
        let rings = seated(&pl.band.loops, pl.pick, p, &legal);
        for (k, t) in p.picks.tabs.iter().enumerate() {
            for r in &rings {
                if let Some((_, d)) = project(r, t.xy) {
                    nearest[k] = nearest[k].min(d);
                }
            }
        }
        for (li, at) in assign(&rings, p).iter().enumerate() {
            if levels.get(li).is_none_or(Vec::is_empty) {
                at.iter().for_each(|&(k, _)| shelf[k] = true);
                continue;
            }
            // The count law tabs every ring cut under the tab top: a ring
            // with no stated tab would be cut free (held whole only where
            // the count law could not stand a tab either).
            if at.is_empty() {
                if let Some(r) = rings.get(li).filter(|r| bare.is_none() && one_fits(r, p, &legal)) {
                    bare = Some(r.at(0.0));
                }
                continue;
            }
            if let Some(f) = fits.get(&li).filter(|f| f.keeps.is_empty() && !at.is_empty()) {
                let why = f.notes.first().map_or("the tab law holds the loop whole", |s| s.as_str());
                let why = why.trim_end_matches(TABS_HELD_NOTE).trim_end_matches("; ");
                return Err(GenError::Invalid(format!("{why} - no stated tab is moved or dropped; move the tab positions or change the tab width")));
            }
            at.iter().for_each(|&(k, _)| placed[k] = true);
        }
    }
    let top = p.bottom_z + p.tab_height;
    let Some(k) = (0..n).find(|&k| !placed[k]) else {
        return match bare {
            None => Ok(()),
            // No coordinates in the words: the ring is in the generation
            // frame. The location marks it, mapped back by the application.
            Some(q) => Err(GenError::invalid_at(
                format!(
                    "a loop cut under the tab top (Z {top:.3}) has no stated tab position, and the tab count would tab it: a loop cut to the bottom would come free - state a tab position on the loop at this refusal's location, or clear the tab positions and use the tab count"
                ),
                Point3::new(q.x, q.y, top),
            )),
        };
    };
    let msg = if shelf[k] {
        format!("{}: its loop is not cut under the tab top (Z {top:.3}), so no tab stands there - move it onto a loop cut to the bottom", name(k))
    } else {
        format!(
            "{} is {:.3} mm from the nearest cutter path, farther than the {:.3} mm a tab position may sit from it - place it on or beside a closed wall the contour cuts",
            name(k),
            nearest[k],
            reach(p)
        )
    };
    Err(GenError::invalid_at(msg, spot(p, k, top)))
}

#[cfg(test)]
#[path = "contour_tab_at_tests.rs"]
mod tests;
