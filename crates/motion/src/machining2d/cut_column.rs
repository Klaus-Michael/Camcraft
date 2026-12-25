//! #7116: a pass start in material that the asked entry cannot reach clear
//! of prior cuts is entered down a column that this level already cut - an
//! axial feed through air onto the level's floor - then in at depth along
//! a certified chord, before any plunge into material. Provenance: the
//! side entry at depth from a cleared area of public machining handbooks;
//! the clearance laws are this crate's (`plunge_law`, the level's
//! certified area, the crossing law). No vendor material consulted.

use crate::cl::{MoveKind, PathBuilder, lattice};
use crate::entry::chord_hits_plan;
use crate::geo2d::Point2;
use crate::plunge_law;

use super::descent::{Descent, Lvl};
use super::descent_dive::moves_clear;
use super::levels::Motion;

/// The tail of the note that names this stand-in entry.
pub(super) const CUT_COLUMN_TAIL: &str = "and in at depth instead";

/// Sample pitch along a cut at depth, as a fraction of the tool radius.
const PITCH: f64 = 0.25;
/// At most this many candidates get the full (trial-push) proof.
const TRIALS: usize = 24;
/// Height slack: a cut on the plane `z` is at depth.
const Z_EPS: f64 = 1e-6;

/// The descent onto the pass start `e` of level `z` down a cut column:
/// the nearest point `q` on a cut of this level at depth where the whole
/// tool disc is already cut (`plunge_law::disc_cleared`, so the axial feed
/// cuts only air), whose chord to `e` stays in the level's certified area
/// (the island and the walls are outside it), misses the level's planned
/// passes and, with the descent, crosses no prior cut. Named with `site`.
/// `None`: no such column - the caller's last resort stands.
pub(super) fn entry(b: &PathBuilder, l: &Lvl, e: Point2, z: f64, plane: f64, m: &Motion, site: &str) -> Option<Descent> {
    let r = m.tool_r();
    if !(r.is_finite() && r > 0.0 && z.is_finite()) {
        return None;
    }
    let step = (r * PITCH).max(1e-3);
    let mut cands: Vec<(f64, Point2)> = Vec::new();
    for mv in b.moves().iter().filter(|mv| mv.kind == MoveKind::Feed) {
        for (a, c) in mv.segments3(0.01) {
            if (a.z - z).abs() > Z_EPS || (c.z - z).abs() > Z_EPS {
                continue;
            }
            let len = (c.x - a.x).hypot(c.y - a.y);
            // Finite by the guard above; a NaN length gives one sample.
            let n = (len / step).ceil().clamp(1.0, 4096.0) as u32;
            for k in 0..=n {
                let t = f64::from(k) / f64::from(n);
                let q = Point2::new(lattice(a.x + (c.x - a.x) * t), lattice(a.y + (c.y - a.y) * t));
                let d = (q.x - e.x).hypot(q.y - e.y);
                if d > 1e-6 && d.is_finite() && l.cen.chord_ok(q, e) && !chord_hits_plan(q, e, l.passes) {
                    cands.push((d, q));
                }
            }
        }
    }
    cands.sort_by(|x, y| x.0.total_cmp(&y.0));
    let q = cands
        .into_iter()
        .map(|(_, q)| q)
        .filter(|&q| plunge_law::disc_cleared(b.moves(), q, z, r))
        .take(TRIALS)
        .find(|&q| moves_clear(b, &Descent::Plunge(q), l, z, plane, m))?;
    Some(Descent::Named(
        Box::new(Descent::Plunge(q)),
        format!("entry: {site} - down the cut column at ({:.3}, {:.3}) {CUT_COLUMN_TAIL}", q.x, q.y),
    ))
}

#[cfg(test)]
#[path = "cut_column_tests.rs"]
mod tests;
