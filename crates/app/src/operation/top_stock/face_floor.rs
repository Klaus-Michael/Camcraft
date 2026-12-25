//! #8152: the floor that the cuts of the operations ahead surely cleared,
//! read for a staged Face whose stock grid read refused it. A finish that
//! runs on the rows of its rough has its tool's edge on the rough's edge,
//! where the rough leaves the raw stock as a wall; the grid read pads by a
//! cell and reads that wall. This read proves from the cuts themselves that
//! the stock under the finish tool stands no higher than the rough's floor.
//!
//! The proof is one of cover. A flat cutter (an end mill, or the flat of a
//! bull nose) that feeds at a height clears its disc down to that height,
//! up to its flute length. So when the disc swept by the finish lies inside
//! the discs that the cuts ahead swept at or under `z`, no stock under it
//! stands over `z`. Everything else errs to stock:
//!
//! - each cut's flat is read smaller than it is by [`SURE`] (the post's arc
//!   fit and rounding, as `rotary_ladder_carve` reads it) and by the chord
//!   of its arcs; a rapid removes nothing; a move that states a pose, or an
//!   arc in a vertical plane, is not read; a move counts at the higher of
//!   its two ends; a cut whose flute does not reach the raw top over its
//!   floor is not read;
//! - the finish is read larger than its tool by the chord of its arcs and
//!   the flattening of the swept outline, but smaller by [`FLANK`]: stock
//!   that the finish's flank alone can meet, in a ring of that width at the
//!   tool's edge, is a side cut of at most that width and no bite of the
//!   tool's end, which is what the stepdown bounds;
//! - a rapid down of the finish gets no ring: it must stop over every
//!   column the grid reads under its disc.
//!
//! Provenance: elementary geometry of a flat cutter's swept disc (the
//! Minkowski sum of `Region::sweep`); our own composition, no vendor
//! material consulted.

use super::super::{GenError, Point2, Region};
use crate::cl::{MoveKind, Toolpath};
use crate::multiaxis::PriorCut;

/// How much smaller than the real flat a cut ahead is read, mm: the chord
/// of an arc, the post's arc fit and its rounding (the carve's budget).
pub(super) const SURE: f64 = 3.0 * crate::machining2d::ARC_FIT_TOL;
/// The chord tolerance (mm) of the arcs of both paths when they are swept.
pub(super) const CHORD_TOL: f64 = 0.005;
/// How far inside the true circle `Region::sweep` flattens its round ends
/// and joins, mm (the region buffer's 5 um flats).
const OUTLINE_TOL: f64 = 0.005;
/// The ring at the edge of the finish tool that this read does not prove,
/// mm. It must exceed `SURE + 2 (CHORD_TOL + OUTLINE_TOL)`, so that a
/// finish on the very rows of its rough is proved; the rest is slack.
pub(super) const FLANK: f64 = 0.06;
/// A difference smaller than this (mm^2) is the empty set.
const EMPTY_AREA: f64 = 1e-9;
/// The most moves ahead that the read sweeps; a longer program is not read.
const MAX_RUNS: usize = 20_000;

/// The floors cleared by the cuts ahead, each height with every disc the
/// cuts swept at or under it, lowest first.
pub(in crate::operation) struct Floors {
    /// Each read move: its height, the flat it clears and its XY run,
    /// lowest first.
    runs: Vec<(f64, f64, Vec<Point2>)>,
    /// Each distinct height, with the end of its moves in `runs`.
    levels: Vec<(f64, usize)>,
}

impl Floors {
    /// The floors of `cuts` over stock whose raw top is `raw`; `None` when
    /// no cut can be read.
    pub(in crate::operation) fn of(cuts: &[PriorCut], raw: f64) -> Option<Self> {
        let mut runs: Vec<(f64, f64, Vec<Point2>)> = Vec::new();
        for c in cuts {
            let flat = c.radius - c.corner - SURE - CHORD_TOL;
            let sane = [c.radius, c.corner, c.flute_len].iter().all(|x| x.is_finite() && *x >= 0.0);
            if !(sane && flat > 0.0) || c.moves.iter().any(|m| m.axis.is_some() || m.rotary.is_some()) {
                continue;
            }
            for m in &c.moves {
                let z = m.from.z.max(m.to.z);
                let vertical_arc = m.arc.is_some_and(|a| !a.plane.is_xy());
                if m.kind == MoveKind::Rapid || vertical_arc || !z.is_finite() || z + c.flute_len - SURE < raw {
                    continue;
                }
                let run = runs_of(m);
                if run.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
                    runs.push((z, flat, run));
                }
            }
        }
        if runs.is_empty() || runs.len() > MAX_RUNS {
            return None;
        }
        runs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut levels: Vec<(f64, usize)> = Vec::new();
        for (i, (z, _, _)) in runs.iter().enumerate() {
            match levels.last_mut() {
                Some((at, end)) if *at == *z => *end = i + 1,
                _ => levels.push((*z, i + 1)),
            }
        }
        Some(Self { runs, levels })
    }

    /// The lowest floor whose cleared discs hold `region`; `None` when no
    /// floor does.
    pub(in crate::operation) fn under(&self, region: &Region) -> Result<Option<f64>, GenError> {
        if region.is_empty() {
            return Ok(None);
        }
        let holds = |i: usize| -> Result<bool, GenError> {
            let mut cleared = Region::empty();
            let mut by_flat: Vec<(f64, Vec<Vec<Point2>>)> = Vec::new();
            for (_, flat, run) in &self.runs[..self.levels[i].1] {
                match by_flat.iter_mut().find(|(f, _)| f == flat) {
                    Some((_, runs)) => runs.push(run.clone()),
                    None => by_flat.push((*flat, vec![run.clone()])),
                }
            }
            for (flat, runs) in &by_flat {
                cleared = cleared.union(&Region::sweep(runs, *flat)?)?;
            }
            Ok(region.difference(&cleared)?.area() <= EMPTY_AREA)
        };
        let n = self.levels.len();
        if n == 0 || !holds(n - 1)? {
            return Ok(None);
        }
        // The cleared discs grow with the floor: the lowest that holds.
        let (mut lo, mut hi) = (0, n - 1);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if holds(mid)? {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Ok(Some(self.levels[lo].0))
    }

    /// The stock top that the floors prove under every move of `path` that
    /// can cut, for a tool of radius `r`: the floor under the discs that
    /// its feed moves sweep (read smaller by [`FLANK`]). `None` when no
    /// floor holds them, or a rapid down of `path` does not stop over the
    /// stock that `read` (the grid) gives under its disc (`raw` where the
    /// grid has none).
    pub(in crate::operation) fn proved(
        &self,
        path: &Toolpath,
        r: f64,
        raw: Option<f64>,
        read: &mut impl FnMut(&Region) -> Option<f64>,
    ) -> Result<Option<f64>, GenError> {
        let grow = CHORD_TOL + OUTLINE_TOL;
        let mut feeds: Vec<Vec<Point2>> = Vec::new();
        for m in &path.moves {
            if m.kind == MoveKind::Rapid {
                if m.to.z < m.from.z {
                    let disc = Region::sweep(&[runs_of(m)], r + grow)?;
                    let stock = read(&disc).or(raw);
                    if stock.is_none_or(|s| s >= m.to.z) {
                        return Ok(None);
                    }
                }
                continue;
            }
            feeds.push(runs_of(m));
        }
        if feeds.is_empty() {
            return Ok(None);
        }
        let inner = r + grow - FLANK;
        if inner <= 0.0 {
            return Ok(None);
        }
        self.under(&Region::sweep(&feeds, inner)?)
    }
}

/// The XY polyline of one move, its arcs flattened to [`CHORD_TOL`].
fn runs_of(m: &crate::cl::Move) -> Vec<Point2> {
    let mut run = vec![Point2::new(m.from.x, m.from.y)];
    run.extend(m.chords(CHORD_TOL).into_iter().map(|(_, b)| b));
    run
}

#[cfg(test)]
#[path = "face_floor_tests.rs"]
mod tests;
